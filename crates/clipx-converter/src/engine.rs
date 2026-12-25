use crate::formats::{ConversionConfig, MediaCategory, OutputFormat};
use crate::probe::{
    FfmpegCapabilities, SourceMediaInfo, detect_capabilities, extract_thumbnail, probe_media,
};
use anyhow::Result;
use clipx_core::{AccelMode, Availability, Settings, filename};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::Notify,
    task::JoinSet,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConverterState {
    Pending,
    Queued,
    Converting,
    Completed,
    Failed,
    Cancelled,
}

impl ConverterState {
    pub fn is_startable(self) -> bool {
        matches!(self, Self::Pending | Self::Failed | Self::Cancelled)
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Converting)
    }
}

#[derive(Clone, Debug)]
pub struct ConverterJob {
    pub id: i64,
    pub source: SourceMediaInfo,
    pub config: ConversionConfig,
    pub state: ConverterState,
    pub availability: Availability,
    pub progress: f32,
    pub speed: Option<String>,
    pub elapsed_secs: u64,
    pub eta_secs: Option<u64>,
    pub output_path: Option<PathBuf>,
    pub error: Option<String>,
    pub used_encoder: Option<String>,
    pub fell_back_to_software: bool,
}

#[derive(Debug)]
pub enum ConverterRequest {
    AddFiles(Vec<PathBuf>, ConversionConfig),
    RemoveJob(i64),
    SetAvailability(i64, Availability),
    StartAll(ConversionConfig),
    StartBatch(Vec<(i64, ConversionConfig)>),
    StartOne(i64, ConversionConfig),
    Cancel(i64),
    CancelAll,
    Retry(i64),
    ClearCompleted,
    UpdateSettings(Box<Settings>),
    RefreshCapabilities,
    Quit,
}

#[derive(Clone, Debug)]
pub enum ConverterEvent {
    Capabilities(Box<FfmpegCapabilities>),
    JobUpdated(Box<ConverterJob>),
    ThumbnailReady {
        id: i64,
        path: PathBuf,
    },
    Progress {
        id: i64,
        fraction: f32,
        speed: Option<String>,
        elapsed_secs: u64,
        eta_secs: Option<u64>,
    },
    JobRemoved(i64),
    Notice {
        is_warning: bool,
        message: String,
    },
    Error(String),
    Log {
        job_id: i64,
        title: String,
        pid: Option<u32>,
        line: String,
        is_stderr: bool,
        replace_last: bool,
    },
}

#[derive(Clone)]
pub struct ConverterClient {
    pub tx: async_channel::Sender<ConverterRequest>,
    pub rx: async_channel::Receiver<ConverterEvent>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgressUpdate {
    pub out_time_secs: Option<f64>,
    pub speed: Option<String>,
    pub speed_factor: Option<f64>,
    pub ended: bool,
}

/// Parses a single key=value line from FFmpeg `-progress pipe:1`.
pub fn parse_ffmpeg_progress_line(line: &str, acc: &mut ProgressUpdate) -> bool {
    let Some((key, val)) = line.trim().split_once('=') else {
        return false;
    };
    let val = val.trim();
    match key.trim() {
        "out_time_us" | "out_time_ms" => {
            if let Ok(us) = val.parse::<i64>()
                && us >= 0
            {
                // Note: FFmpeg reports out_time_ms in microseconds despite the name.
                acc.out_time_secs = Some(us as f64 / 1_000_000.0);
            }
            false
        }
        "speed" => {
            if val != "N/A" && !val.is_empty() {
                acc.speed = Some(val.to_string());
                if let Some(num) = val
                    .strip_suffix('x')
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    && num > 0.0
                {
                    acc.speed_factor = Some(num);
                }
            }
            false
        }
        "progress" => {
            if val == "end" {
                acc.ended = true;
            }
            true
        }
        _ => false,
    }
}

fn software_video_encoder(family: &str, fmt: OutputFormat) -> &'static str {
    match fmt {
        OutputFormat::Gif => "gif",
        OutputFormat::Webp => "libwebp",
        _ => match family {
            "hevc" => "libx265",
            "vp9" => "libvpx-vp9",
            "av1" => "libaom-av1",
            "mpeg4" => "mpeg4",
            _ => "libx264",
        },
    }
}

fn resolve_audio_encoder(
    choice: &str,
    fmt: OutputFormat,
    caps: &FfmpegCapabilities,
) -> &'static str {
    match fmt {
        OutputFormat::Mp3 => "libmp3lame",
        OutputFormat::Wav => "pcm_s16le",
        OutputFormat::Flac => "flac",
        OutputFormat::Aac => "aac",
        OutputFormat::Opus => "libopus",
        OutputFormat::Ogg => {
            if choice == "opus" && caps.has_encoder("libopus") {
                "libopus"
            } else {
                "libvorbis"
            }
        }
        OutputFormat::Gif | OutputFormat::Webp => "",
        _ => match choice {
            "mp3" => "libmp3lame",
            "opus" => "libopus",
            "vorbis" => "libvorbis",
            "flac" => "flac",
            "pcm_s16le" => "pcm_s16le",
            "aac" => "aac",
            _ => match fmt {
                OutputFormat::Webm => "libopus",
                OutputFormat::Avi => "libmp3lame",
                _ => "aac",
            },
        },
    }
}

/// Validates and selects a unique output path inside `output_dir` without ever
/// overwriting an existing file or overwriting the source file.
pub fn resolve_output_path(source: &Path, output_dir: &Path, fmt: OutputFormat) -> PathBuf {
    let raw_stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let safe_stem = {
        let f = filename(&raw_stem);
        if f.is_empty() { "output".into() } else { f }
    };
    let ext = fmt.ext();
    let mut candidate = output_dir.join(format!("{safe_stem}.{ext}"));
    let mut n = 2usize;
    while candidate.exists() || candidate == source {
        candidate = output_dir.join(format!("{safe_stem} ({n}).{ext}"));
        n += 1;
    }
    candidate
}

pub fn build_temp_path(output_dir: &Path, job_id: i64, attempt: u32, fmt: OutputFormat) -> PathBuf {
    output_dir.join(format!(".clipx-tmp-{job_id}-{attempt}.{}", fmt.ext()))
}

/// Builds a pure argv list for FFmpeg (zero shell interpolation).
/// Returns `(args, chosen_video_encoder_name, used_hardware)`.
pub fn build_ffmpeg_args(
    source: &SourceMediaInfo,
    temp_output: &Path,
    config: &ConversionConfig,
    caps: &FfmpegCapabilities,
    force_software: bool,
) -> (Vec<String>, Option<String>, bool) {
    let fmt = config.output_format;
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-y".into(),
    ];

    let can_remux = config.remux_only
        && fmt.supports_remux()
        && !config.extract_audio
        && config.resolution == "original"
        && config.fps == "original"
        && (!source.has_video || fmt.is_video_codec_remux_compatible(&source.video_codec))
        && (!source.has_audio || fmt.is_audio_codec_remux_compatible(&source.audio_codec));

    let chosen_family = match config.video_codec.as_str() {
        "auto" | "" => match fmt {
            OutputFormat::Webm => "vp9",
            OutputFormat::Avi => "mpeg4",
            OutputFormat::Gif => "gif",
            OutputFormat::Webp => "libwebp",
            _ => "h264",
        },
        other => other,
    };

    let hw_enc = if !force_software
        && !can_remux
        && fmt.supports_video()
        && matches!(fmt.category(), MediaCategory::Video)
        && matches!(config.accel_mode, AccelMode::Auto | AccelMode::Hardware)
    {
        caps.best_hw_encoder(chosen_family)
    } else {
        None
    };

    let is_vaapi = hw_enc.is_some_and(|e| e.ffmpeg_name.ends_with("_vaapi"));
    if is_vaapi {
        args.push("-vaapi_device".into());
        args.push("/dev/dri/renderD128".into());
    }

    args.push("-i".into());
    args.push(source.path.to_string_lossy().to_string());

    if config.preserve_metadata && fmt.supports_metadata() {
        args.push("-map_metadata".into());
        args.push("0".into());
    } else if !config.preserve_metadata {
        args.push("-map_metadata".into());
        args.push("-1".into());
    }

    if can_remux {
        args.push("-c".into());
        args.push("copy".into());
        if !config.preserve_subtitles || !fmt.supports_subtitles() {
            args.push("-sn".into());
        }
        if matches!(fmt, OutputFormat::Mp4 | OutputFormat::Mov) {
            args.push("-movflags".into());
            args.push("+faststart".into());
        }
        args.push(temp_output.to_string_lossy().to_string());
        return (args, Some("copy".into()), false);
    }

    let mut chosen_venc: Option<String> = None;
    let mut used_hw = false;

    match fmt.category() {
        MediaCategory::Audio => {
            args.push("-vn".into());
            args.push("-sn".into());
            let aenc = resolve_audio_encoder(&config.audio_codec, fmt, caps);
            if !aenc.is_empty() {
                args.push("-c:a".into());
                args.push(aenc.into());
            }
            if config.audio_bitrate != "original"
                && !config.audio_bitrate.is_empty()
                && !matches!(fmt, OutputFormat::Wav | OutputFormat::Flac)
            {
                args.push("-b:a".into());
                args.push(config.audio_bitrate.clone());
            }
        }
        MediaCategory::AnimatedImage => {
            args.push("-an".into());
            args.push("-sn".into());
            let mut vf_parts = Vec::new();
            if config.fps != "original"
                && let Ok(fps) = config.fps.parse::<u32>()
                && (1..=60).contains(&fps)
            {
                vf_parts.push(format!("fps={fps}"));
            }
            if config.resolution != "original"
                && let Ok(h) = config.resolution.parse::<u32>()
                && (120..=2160).contains(&h)
            {
                vf_parts.push(format!("scale=-2:{h}:flags=lanczos"));
            }
            if fmt == OutputFormat::Gif {
                let chain = if vf_parts.is_empty() {
                    "split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse".to_string()
                } else {
                    format!(
                        "{},split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse",
                        vf_parts.join(",")
                    )
                };
                args.push("-vf".into());
                args.push(chain);
                args.push("-loop".into());
                args.push("0".into());
                chosen_venc = Some("gif".into());
            } else {
                if !vf_parts.is_empty() {
                    args.push("-vf".into());
                    args.push(vf_parts.join(","));
                }
                args.push("-c:v".into());
                args.push("libwebp".into());
                args.push("-loop".into());
                args.push("0".into());
                if let Some(q) = config.quality_crf {
                    args.push("-quality".into());
                    args.push(q.clamp(1, 100).to_string());
                }
                chosen_venc = Some("libwebp".into());
            }
        }
        MediaCategory::Video => {
            if config.extract_audio || !source.has_video {
                args.push("-vn".into());
            } else {
                let mut vf_parts = Vec::new();
                if config.resolution != "original"
                    && let Ok(h) = config.resolution.parse::<u32>()
                    && (120..=4320).contains(&h)
                {
                    vf_parts.push(format!("scale=-2:{h}"));
                }
                if is_vaapi {
                    vf_parts.push("format=nv12".into());
                    vf_parts.push("hwupload".into());
                }
                if !vf_parts.is_empty() {
                    args.push("-vf".into());
                    args.push(vf_parts.join(","));
                }
                if config.fps != "original"
                    && let Ok(fps) = config.fps.parse::<u32>()
                    && (1..=240).contains(&fps)
                {
                    args.push("-r".into());
                    args.push(fps.to_string());
                }
                let venc = if let Some(hw) = hw_enc {
                    used_hw = true;
                    hw.ffmpeg_name.clone()
                } else {
                    let sw = software_video_encoder(chosen_family, fmt);
                    if !caps.encoders.is_empty() && !caps.has_encoder(sw) {
                        if sw == "libx264" && caps.has_encoder("libopenh264") {
                            "libopenh264".into()
                        } else if sw == "libaom-av1" && caps.has_encoder("libsvtav1") {
                            "libsvtav1".into()
                        } else if fmt != OutputFormat::Webm {
                            "mpeg4".into()
                        } else {
                            sw.into()
                        }
                    } else {
                        sw.into()
                    }
                };
                args.push("-c:v".into());
                args.push(venc.clone());

                if config.video_bitrate != "original" && !config.video_bitrate.is_empty() {
                    args.push("-b:v".into());
                    args.push(config.video_bitrate.clone());
                } else if let Some(crf) = config.quality_crf {
                    let q = crf.clamp(0, 51).to_string();
                    if venc.ends_with("_nvenc") {
                        args.push("-cq".into());
                        args.push(q);
                    } else if venc.ends_with("_qsv") {
                        args.push("-global_quality".into());
                        args.push(q);
                    } else if venc.ends_with("_vaapi") {
                        args.push("-qp".into());
                        args.push(q);
                    } else if venc.ends_with("_amf") {
                        args.push("-qp_i".into());
                        args.push(q.clone());
                        args.push("-qp_p".into());
                        args.push(q);
                    } else if venc == "libvpx-vp9" || venc == "libaom-av1" {
                        args.push("-crf".into());
                        args.push(q);
                        args.push("-b:v".into());
                        args.push("0".into());
                    } else if venc == "libx264" || venc == "libx265" {
                        args.push("-crf".into());
                        args.push(q);
                    }
                }
                if !is_vaapi
                    && fmt == OutputFormat::Mp4
                    && matches!(venc.as_str(), "libx264" | "libopenh264")
                {
                    args.push("-pix_fmt".into());
                    args.push("yuv420p".into());
                }
                chosen_venc = Some(venc);
            }

            if source.has_audio {
                let aenc = resolve_audio_encoder(&config.audio_codec, fmt, caps);
                if !aenc.is_empty() {
                    args.push("-c:a".into());
                    args.push(aenc.into());
                }
                if config.audio_bitrate != "original"
                    && !config.audio_bitrate.is_empty()
                    && !matches!(aenc, "flac" | "pcm_s16le")
                {
                    args.push("-b:a".into());
                    args.push(config.audio_bitrate.clone());
                }
            } else {
                args.push("-an".into());
            }

            if config.preserve_subtitles && source.has_subtitles && fmt.supports_subtitles() {
                if matches!(fmt, OutputFormat::Mp4 | OutputFormat::Mov) {
                    args.push("-c:s".into());
                    args.push("mov_text".into());
                } else {
                    args.push("-c:s".into());
                    args.push("copy".into());
                }
            } else {
                args.push("-sn".into());
            }

            if matches!(fmt, OutputFormat::Mp4 | OutputFormat::Mov) {
                args.push("-movflags".into());
                args.push("+faststart".into());
            }
        }
    }

    args.push(temp_output.to_string_lossy().to_string());
    (args, chosen_venc, used_hw)
}

fn default_output_dir(settings: &Settings, config_dir: &Path) -> PathBuf {
    if !config_dir.as_os_str().is_empty() {
        config_dir.to_path_buf()
    } else if !settings.converter.output_dir.as_os_str().is_empty() {
        settings.converter.output_dir.clone()
    } else {
        clipx_platform::default_converted_dir()
    }
}

struct WorkerState {
    settings: Settings,
    caps: FfmpegCapabilities,
    jobs: Vec<ConverterJob>,
    running: HashMap<i64, Arc<Notify>>,
    next_id: i64,
    tx: async_channel::Sender<ConverterEvent>,
    thumb_dir: PathBuf,
}

impl WorkerState {
    fn emit_job(&self, id: i64) {
        if let Some(job) = self.jobs.iter().find(|j| j.id == id) {
            let _ = self
                .tx
                .try_send(ConverterEvent::JobUpdated(Box::new(job.clone())));
        }
    }

    fn max_concurrent(&self) -> usize {
        self.settings.converter.max_concurrent.clamp(1, 8)
    }

    fn enqueue(
        &mut self,
        mut configs: HashMap<i64, ConversionConfig>,
        allow_completed: bool,
        join_set: &mut JoinSet<JobOutcome>,
    ) {
        for job in &mut self.jobs {
            if job.availability != Availability::Available {
                continue;
            }
            if !(job.state.is_startable()
                || allow_completed && job.state == ConverterState::Completed)
            {
                continue;
            }
            let Some(mut cfg) = configs.remove(&job.id) else {
                continue;
            };
            cfg.output_dir = default_output_dir(&self.settings, &cfg.output_dir);
            if !job.source.has_video && cfg.output_format.category() != MediaCategory::Audio {
                cfg.sanitize_for_format(OutputFormat::Mp3);
            }
            job.config = cfg;
            job.state = ConverterState::Queued;
            job.error = None;
            job.progress = 0.0;
            job.output_path = None;
            let _ = self
                .tx
                .try_send(ConverterEvent::JobUpdated(Box::new(job.clone())));
        }
        self.start_ready_jobs(join_set);
    }

    fn start_ready_jobs(&mut self, join_set: &mut JoinSet<JobOutcome>) {
        let cap = self.max_concurrent();
        while self.running.len() < cap {
            let Some(next_idx) = self
                .jobs
                .iter()
                .position(|j| j.state == ConverterState::Queued)
            else {
                break;
            };
            let job = &mut self.jobs[next_idx];
            if job.config.output_dir.as_os_str().is_empty() {
                job.config.output_dir = default_output_dir(&self.settings, Path::new(""));
            }
            let job_id = job.id;
            let source = job.source.clone();
            let config = job.config.clone();
            let bin_dir = self.settings.binaries.clone();
            let ffmpeg_override = self.settings.ffmpeg_path.clone();
            let caps = self.caps.clone();
            let ev_tx = self.tx.clone();
            let cancel = Arc::new(Notify::new());
            let cancel_task = cancel.clone();

            job.state = ConverterState::Converting;
            job.progress = 0.0;
            job.speed = None;
            job.elapsed_secs = 0;
            job.eta_secs = None;
            job.error = None;
            job.fell_back_to_software = false;
            self.running.insert(job_id, cancel);
            self.emit_job(job_id);

            join_set.spawn(async move {
                run_single_conversion(
                    job_id,
                    source,
                    config,
                    bin_dir,
                    ffmpeg_override,
                    caps,
                    ev_tx,
                    cancel_task,
                )
                .await
            });
        }
    }
}

type JobOutcome = (i64, Result<PathBuf, String>, bool, Option<String>);

#[allow(clippy::too_many_arguments)]
async fn run_single_conversion(
    job_id: i64,
    source: SourceMediaInfo,
    config: ConversionConfig,
    bin_dir: PathBuf,
    ffmpeg_override: PathBuf,
    caps: FfmpegCapabilities,
    ev_tx: async_channel::Sender<ConverterEvent>,
    cancel: Arc<Notify>,
) -> JobOutcome {
    let out_dir = config.output_dir.clone();
    if let Err(e) = tokio::fs::create_dir_all(&out_dir).await {
        return (
            job_id,
            Err(format!("Cannot create destination folder: {e}")),
            false,
            None,
        );
    }

    let mut force_software = config.accel_mode == AccelMode::Software;
    let mut fell_back = false;

    for attempt in 1..=2u32 {
        let temp_path = build_temp_path(&out_dir, job_id, attempt, config.output_format);
        let _ = tokio::fs::remove_file(&temp_path).await;
        let (args, chosen_enc, used_hw) =
            build_ffmpeg_args(&source, &temp_path, &config, &caps, force_software);

        let mut cmd = clipx_platform::command_with_override(&bin_dir, &ffmpeg_override, "ffmpeg");
        cmd.args(&args);
        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tokio::fs::remove_file(&temp_path).await;
                return (
                    job_id,
                    Err(format!("Failed to start FFmpeg: {e}")),
                    fell_back,
                    chosen_enc,
                );
            }
        };
        let pid = child.id();
        let mut proc_guard = clipx_platform::Process(child);
        let stdout = proc_guard.0.stdout.take();
        let stderr = proc_guard.0.stderr.take();
        let title = source.file_name.clone();
        let duration = source.duration_secs;
        let started = Instant::now();

        let _ = ev_tx.try_send(ConverterEvent::Log {
            job_id,
            title: title.clone(),
            pid,
            line: format!("ffmpeg {}", args.join(" ")),
            is_stderr: false,
            replace_last: false,
        });

        let ev_out = ev_tx.clone();
        let title_out = title.clone();
        let out_task = tokio::spawn(async move {
            let Some(stdout) = stdout else {
                return;
            };
            let mut lines = BufReader::new(stdout).lines();
            let mut acc = ProgressUpdate::default();
            while let Ok(Some(line)) = lines.next_line().await {
                if parse_ffmpeg_progress_line(&line, &mut acc) {
                    let frac = if acc.ended {
                        1.0
                    } else if duration > 0.0 {
                        (acc.out_time_secs.unwrap_or(0.0) / duration).clamp(0.0, 0.999) as f32
                    } else {
                        0.0
                    };
                    let elapsed = started.elapsed().as_secs();
                    let eta = if !acc.ended && duration > 0.0 {
                        let rem = (duration - acc.out_time_secs.unwrap_or(0.0)).max(0.0);
                        acc.speed_factor.map(|sf| (rem / sf).round() as u64)
                    } else {
                        None
                    };
                    let _ = ev_out.try_send(ConverterEvent::Progress {
                        id: job_id,
                        fraction: frac,
                        speed: acc.speed.clone(),
                        elapsed_secs: elapsed,
                        eta_secs: eta,
                    });
                    let _ = ev_out.try_send(ConverterEvent::Log {
                        job_id,
                        title: title_out.clone(),
                        pid,
                        line: format!(
                            "progress={:.1}% speed={}",
                            frac * 100.0,
                            acc.speed.as_deref().unwrap_or("—")
                        ),
                        is_stderr: false,
                        replace_last: true,
                    });
                    acc = ProgressUpdate::default();
                }
            }
        });

        let ev_err = ev_tx.clone();
        let title_err = title.clone();
        let err_tail = Arc::new(tokio::sync::Mutex::new(Vec::<String>::new()));
        let err_tail_clone = err_tail.clone();
        let err_task = tokio::spawn(async move {
            let Some(stderr) = stderr else {
                return;
            };
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                {
                    let mut buf = err_tail_clone.lock().await;
                    if buf.len() >= 12 {
                        buf.remove(0);
                    }
                    buf.push(trimmed.to_string());
                }
                let _ = ev_err.try_send(ConverterEvent::Log {
                    job_id,
                    title: title_err.clone(),
                    pid,
                    line: trimmed.to_string(),
                    is_stderr: true,
                    replace_last: trimmed.starts_with("frame="),
                });
            }
        });

        let status = tokio::select! {
            _ = cancel.notified() => {
                drop(proc_guard);
                let _ = out_task.await;
                let _ = err_task.await;
                let _ = tokio::fs::remove_file(&temp_path).await;
                return (job_id, Err("__CANCELLED__".into()), fell_back, chosen_enc);
            }
            res = proc_guard.0.wait() => res,
        };
        let _ = out_task.await;
        let _ = err_task.await;

        match status {
            Ok(s) if s.success() => {
                let final_path = resolve_output_path(&source.path, &out_dir, config.output_format);
                if let Err(e) = tokio::fs::rename(&temp_path, &final_path).await {
                    let _ = tokio::fs::remove_file(&temp_path).await;
                    return (
                        job_id,
                        Err(format!("Failed to finalize output file: {e}")),
                        fell_back,
                        chosen_enc,
                    );
                }
                return (job_id, Ok(final_path), fell_back, chosen_enc);
            }
            Ok(s) => {
                let _ = tokio::fs::remove_file(&temp_path).await;
                if used_hw && attempt == 1 && config.accel_mode == AccelMode::Auto {
                    force_software = true;
                    fell_back = true;
                    let _ = ev_tx.try_send(ConverterEvent::Notice {
                        is_warning: true,
                        message: format!(
                            "Hardware encoder ({}) failed for {}; falling back to software encoding.",
                            chosen_enc.as_deref().unwrap_or("hw"),
                            source.file_name
                        ),
                    });
                    continue;
                }
                let detail = err_tail.lock().await.join(" | ");
                let msg = if detail.is_empty() {
                    format!("FFmpeg exited with status {s}")
                } else {
                    detail
                };
                return (job_id, Err(msg), fell_back, chosen_enc);
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&temp_path).await;
                return (
                    job_id,
                    Err(format!("FFmpeg wait error: {e}")),
                    fell_back,
                    chosen_enc,
                );
            }
        }
    }

    (job_id, Err("Conversion failed".into()), fell_back, None)
}

/// Starts the asynchronous converter worker on the supplied Tokio runtime.
pub fn start(
    rt: &tokio::runtime::Runtime,
    settings: Settings,
    data_dir: PathBuf,
) -> ConverterClient {
    let (req_tx, req_rx) = async_channel::unbounded::<ConverterRequest>();
    let (ev_tx, ev_rx) = async_channel::unbounded::<ConverterEvent>();
    let thumb_dir = data_dir.join("converter-thumbs");

    rt.spawn(async move {
        let caps = detect_capabilities(&settings.binaries, &settings.ffmpeg_path).await;
        let _ = ev_tx.try_send(ConverterEvent::Capabilities(Box::new(caps.clone())));

        let mut state = WorkerState {
            settings,
            caps,
            jobs: Vec::new(),
            running: HashMap::new(),
            next_id: 0,
            tx: ev_tx.clone(),
            thumb_dir,
        };
        let mut join_set: JoinSet<JobOutcome> = JoinSet::new();
        let (thumb_tx, thumb_rx) = async_channel::unbounded::<(i64, PathBuf)>();
        let thumb_sem = Arc::new(tokio::sync::Semaphore::new(3));

        loop {
            tokio::select! {
                Ok((id, thumb_path)) = thumb_rx.recv() => {
                    if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                        job.source.thumbnail_path = Some(thumb_path.clone());
                        let _ = ev_tx.try_send(ConverterEvent::ThumbnailReady {
                            id,
                            path: thumb_path,
                        });
                    }
                }
                res = req_rx.recv() => {
                    let Ok(req) = res else {
                        break;
                    };
                    match req {
                        ConverterRequest::Quit => {
                            for cancel in state.running.values() {
                                cancel.notify_waiters();
                            }
                            while join_set.join_next().await.is_some() {}
                            break;
                        }
                        ConverterRequest::UpdateSettings(s) => {
                            state.settings = *s;
                            state.start_ready_jobs(&mut join_set);
                        }
                        ConverterRequest::RefreshCapabilities => {
                            let caps = detect_capabilities(&state.settings.binaries, &state.settings.ffmpeg_path).await;
                            state.caps = caps.clone();
                            let _ = ev_tx.try_send(ConverterEvent::Capabilities(Box::new(caps)));
                        }
                        ConverterRequest::AddFiles(paths, mut base_cfg) => {
                            let existing_paths: HashSet<PathBuf> = state
                                .jobs
                                .iter()
                                .filter(|j| j.state.is_active())
                                .map(|j| j.source.path.clone())
                                .collect();
                            if base_cfg.output_dir.as_os_str().is_empty() {
                                base_cfg.output_dir = default_output_dir(&state.settings, Path::new(""));
                            }
                            for path in paths {
                                if existing_paths.contains(&path) {
                                    continue;
                                }
                                match probe_media(&state.settings.binaries, &state.settings.ffprobe_path, &path).await {
                                    Ok(info) => {
                                        let needs_thumb = info.has_video || info.has_attached_pic;
                                        state.next_id += 1;
                                        let id = state.next_id;
                                        let mut cfg = base_cfg.clone();
                                        if !info.has_video && cfg.output_format.category() != MediaCategory::Audio {
                                            cfg.sanitize_for_format(OutputFormat::Mp3);
                                        }
                                        let thumb_info = info.clone();
                                        let job = ConverterJob {
                                            id,
                                            source: info,
                                            config: cfg,
                                            state: ConverterState::Pending,
                                            availability: Availability::Available,
                                            progress: 0.0,
                                            speed: None,
                                            elapsed_secs: 0,
                                            eta_secs: None,
                                            output_path: None,
                                            error: None,
                                            used_encoder: None,
                                            fell_back_to_software: false,
                                        };
                                        state.jobs.push(job);
                                        state.emit_job(id);
                                        if needs_thumb {
                                            let bin_dir = state.settings.binaries.clone();
                                            let ffmpeg_override = state.settings.ffmpeg_path.clone();
                                            let thumb_dir = state.thumb_dir.clone();
                                            let thumb_tx = thumb_tx.clone();
                                            let sem = thumb_sem.clone();
                                            tokio::spawn(async move {
                                                let Ok(_permit) = sem.acquire().await else {
                                                    return;
                                                };
                                                if let Some(p) = extract_thumbnail(
                                                    &bin_dir,
                                                    &ffmpeg_override,
                                                    &thumb_info,
                                                    &thumb_dir,
                                                )
                                                .await
                                                {
                                                    let _ = thumb_tx.send((id, p)).await;
                                                }
                                            });
                                        }
                                    }
                                    Err(e) => {
                                        let _ = ev_tx.try_send(ConverterEvent::Error(format!(
                                            "{}: {e}",
                                            path.display()
                                        )));
                                    }
                                }
                            }
                        }
                        ConverterRequest::RemoveJob(id) => {
                            if let Some(cancel) = state.running.remove(&id) {
                                cancel.notify_waiters();
                            }
                            state.jobs.retain(|j| j.id != id);
                            let _ = ev_tx.try_send(ConverterEvent::JobRemoved(id));
                        }
                        ConverterRequest::SetAvailability(id, availability) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                                job.availability = availability;
                                if availability != Availability::Available {
                                    if let Some(cancel) = state.running.get(&id) {
                                        cancel.notify_waiters();
                                    } else if job.state == ConverterState::Queued {
                                        job.state = ConverterState::Cancelled;
                                    }
                                }
                                state.emit_job(id);
                            }
                        }
                        ConverterRequest::StartAll(cfg) => {
                            let batch = state.jobs.iter().map(|job| (job.id, cfg.clone())).collect();
                            state.enqueue(batch, false, &mut join_set);
                        }
                        ConverterRequest::StartOne(id, cfg) => {
                            state.enqueue(HashMap::from([(id, cfg)]), true, &mut join_set);
                        }
                        ConverterRequest::StartBatch(batch) => {
                            state.enqueue(batch.into_iter().collect(), false, &mut join_set);
                        }
                        ConverterRequest::Cancel(id) => {
                            if let Some(cancel) = state.running.get(&id) {
                                cancel.notify_waiters();
                            } else if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id)
                                && matches!(job.state, ConverterState::Pending | ConverterState::Queued)
                            {
                                job.state = ConverterState::Cancelled;
                                state.emit_job(id);
                            }
                        }
                        ConverterRequest::CancelAll => {
                            for cancel in state.running.values() {
                                cancel.notify_waiters();
                            }
                            let ids: Vec<i64> = state
                                .jobs
                                .iter_mut()
                                .filter(|j| j.state == ConverterState::Queued)
                                .map(|j| {
                                    j.state = ConverterState::Cancelled;
                                    j.id
                                })
                                .collect();
                            for id in ids {
                                state.emit_job(id);
                            }
                        }
                        ConverterRequest::Retry(id) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id)
                                && job.availability == Availability::Available
                                && matches!(job.state, ConverterState::Failed | ConverterState::Cancelled)
                            {
                                job.state = ConverterState::Queued;
                                job.error = None;
                                job.progress = 0.0;
                            }
                            state.emit_job(id);
                            state.start_ready_jobs(&mut join_set);
                        }
                        ConverterRequest::ClearCompleted => {
                            let removed: Vec<i64> = state
                                .jobs
                                .iter()
                                .filter(|j| matches!(j.state, ConverterState::Completed | ConverterState::Cancelled))
                                .map(|j| j.id)
                                .collect();
                            state.jobs.retain(|j| !removed.contains(&j.id));
                            for id in removed {
                                let _ = ev_tx.try_send(ConverterEvent::JobRemoved(id));
                            }
                        }
                    }
                }
                Some(joined) = join_set.join_next(), if !join_set.is_empty() => {
                    if let Ok((id, res, fell_back, used_enc)) = joined {
                        state.running.remove(&id);
                        if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                            job.fell_back_to_software = fell_back;
                            job.used_encoder = used_enc;
                            match res {
                                Ok(path) => {
                                    job.state = ConverterState::Completed;
                                    job.progress = 1.0;
                                    job.eta_secs = Some(0);
                                    job.output_path = Some(path);
                                    job.error = None;
                                }
                                Err(msg) if msg == "__CANCELLED__" => {
                                    job.state = ConverterState::Cancelled;
                                    job.error = None;
                                }
                                Err(msg) => {
                                    job.state = ConverterState::Failed;
                                    job.error = Some(msg);
                                }
                            }
                        }
                        state.emit_job(id);
                        state.start_ready_jobs(&mut join_set);
                    }
                }
            }
        }
    });

    ConverterClient {
        tx: req_tx,
        rx: ev_rx,
    }
}
