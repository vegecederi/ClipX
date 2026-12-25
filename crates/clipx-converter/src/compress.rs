use crate::engine::{ProgressUpdate, parse_ffmpeg_progress_line};
use crate::probe::{
    FfmpegCapabilities, SourceMediaInfo, detect_capabilities, extract_thumbnail, probe_media,
};
use clipx_core::{AccelMode, Availability, Settings};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    sync::{Mutex, Notify, Semaphore},
    task::JoinSet,
};

pub const COMPRESS_VIDEO_CODECS: &[&str] = &["auto", "h264", "hevc", "av1", "vp9"];
pub const COMPRESS_VIDEO_BITRATES: &[&str] = &["original", "8M", "4M", "2M", "1M", "500k"];
pub const COMPRESS_PRESETS: &[&str] = &[
    "ultrafast",
    "veryfast",
    "faster",
    "fast",
    "medium",
    "slow",
    "slower",
];
pub const COMPRESS_VIDEO_AUDIO_CODECS: &[&str] = &["copy", "auto", "aac", "opus", "mp3"];
pub const COMPRESS_AUDIO_CODECS: &[&str] = &["auto", "mp3", "aac", "opus", "vorbis", "flac"];
pub const COMPRESS_AUDIO_BITRATES: &[&str] = &[
    "original", "320k", "256k", "192k", "128k", "96k", "64k", "48k",
];
pub const COMPRESS_SAMPLE_RATES: &[u32] = &[48000, 44100, 32000, 22050];
pub const COMPRESS_IMAGE_FORMATS: &[&str] = &["same", "webp", "jpg", "png"];
pub const COMPRESS_IMAGE_RESOLUTIONS: &[&str] =
    &["original", "2560", "1920", "1280", "1024", "800", "640"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompressKind {
    Video,
    Audio,
    Image,
}

impl CompressKind {
    pub fn from_source(source: &SourceMediaInfo) -> Self {
        let ext = source.ext.to_ascii_lowercase();
        if matches!(
            ext.as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif" | "avif"
        ) || (source.has_video && source.duration_secs <= 0.0 && !source.has_audio)
        {
            Self::Image
        } else if source.has_video {
            Self::Video
        } else {
            Self::Audio
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CompressionMode {
    Quality,
    #[default]
    Balanced,
    MaxCompression,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompressionConfig {
    pub mode: CompressionMode,
    pub output_dir: PathBuf,
    // Video options
    pub video_codec: String,
    pub video_crf: Option<u32>,
    pub video_bitrate: String,
    pub target_size_mb: Option<f32>,
    pub resolution: String,
    pub fps: String,
    pub encoder_preset: String,
    pub keep_aspect: bool,
    pub accel_mode: AccelMode,
    // Audio options
    pub audio_codec: String,
    pub audio_bitrate: String,
    pub audio_vbr: bool,
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
    // Image options
    pub image_format: String,
    pub image_quality: u32,
    pub lossless: bool,
    pub preserve_transparency: bool,
    // Common
    pub preserve_metadata: bool,
}

impl Default for CompressionConfig {
    fn default() -> Self {
        Self {
            mode: CompressionMode::Balanced,
            output_dir: PathBuf::new(),
            video_codec: "auto".into(),
            video_crf: Some(26),
            video_bitrate: "original".into(),
            target_size_mb: None,
            resolution: "original".into(),
            fps: "original".into(),
            encoder_preset: "medium".into(),
            keep_aspect: true,
            accel_mode: AccelMode::Auto,
            audio_codec: "copy".into(),
            audio_bitrate: "128k".into(),
            audio_vbr: true,
            sample_rate: None,
            channels: None,
            image_format: "same".into(),
            image_quality: 78,
            lossless: false,
            preserve_transparency: true,
            preserve_metadata: true,
        }
    }
}

impl CompressionConfig {
    /// Applies sensible, codec-appropriate preset values for the selected mode and media kind.
    pub fn apply_mode(
        &mut self,
        mode: CompressionMode,
        kind: CompressKind,
        source: &SourceMediaInfo,
    ) {
        self.mode = mode;
        if mode == CompressionMode::Custom {
            return;
        }
        match kind {
            CompressKind::Video => {
                self.video_bitrate = "original".into();
                self.target_size_mb = None;
                self.keep_aspect = true;
                match mode {
                    CompressionMode::Quality => {
                        self.video_crf = Some(20);
                        self.encoder_preset = "slow".into();
                        self.audio_codec = "copy".into();
                        self.audio_bitrate = "192k".into();
                        self.resolution = "original".into();
                        self.fps = "original".into();
                    }
                    CompressionMode::Balanced => {
                        self.video_crf = Some(26);
                        self.encoder_preset = "medium".into();
                        self.audio_codec = "aac".into();
                        self.audio_bitrate = "128k".into();
                        self.resolution = "original".into();
                        self.fps = "original".into();
                    }
                    CompressionMode::MaxCompression => {
                        self.video_crf = Some(32);
                        self.encoder_preset = "faster".into();
                        self.audio_codec = "opus".into();
                        self.audio_bitrate = "96k".into();
                        self.resolution = if source.height > 720 {
                            "720".into()
                        } else {
                            "original".into()
                        };
                        self.fps = if source.fps.is_some_and(|f| f > 30.5) {
                            "30".into()
                        } else {
                            "original".into()
                        };
                    }
                    CompressionMode::Custom => {}
                }
            }
            CompressKind::Audio => {
                self.video_crf = None;
                self.target_size_mb = None;
                match mode {
                    CompressionMode::Quality => {
                        self.audio_codec = "auto".into();
                        self.audio_bitrate = "192k".into();
                        self.audio_vbr = true;
                        self.sample_rate = None;
                        self.channels = None;
                    }
                    CompressionMode::Balanced => {
                        self.audio_codec = "auto".into();
                        self.audio_bitrate = "128k".into();
                        self.audio_vbr = true;
                        self.sample_rate = None;
                        self.channels = None;
                    }
                    CompressionMode::MaxCompression => {
                        self.audio_codec = "opus".into();
                        self.audio_bitrate = "64k".into();
                        self.audio_vbr = true;
                        self.sample_rate = Some(32000);
                        self.channels = Some(1);
                    }
                    CompressionMode::Custom => {}
                }
            }
            CompressKind::Image => {
                self.preserve_transparency = source.has_alpha;
                self.image_format = "same".into();
                match mode {
                    CompressionMode::Quality => {
                        self.image_quality = 90;
                        self.lossless = source.has_alpha;
                        self.resolution = "original".into();
                    }
                    CompressionMode::Balanced => {
                        self.image_quality = 78;
                        self.lossless = false;
                        self.resolution = "original".into();
                    }
                    CompressionMode::MaxCompression => {
                        self.image_quality = 55;
                        self.lossless = false;
                        self.resolution = if source.width > 1280 || source.height > 1280 {
                            "1280".into()
                        } else {
                            "original".into()
                        };
                    }
                    CompressionMode::Custom => {}
                }
            }
        }
    }

    pub fn for_source(
        source: &SourceMediaInfo,
        accel_mode: AccelMode,
        output_dir: PathBuf,
    ) -> Self {
        let kind = CompressKind::from_source(source);
        let mut cfg = Self {
            output_dir,
            accel_mode,
            ..Default::default()
        };
        cfg.apply_mode(CompressionMode::Balanced, kind, source);
        cfg
    }

    pub fn resolved_output_ext(&self, source: &SourceMediaInfo, kind: CompressKind) -> String {
        match kind {
            CompressKind::Image => {
                let fmt = self.image_format.to_ascii_lowercase();
                if fmt == "same" || fmt.is_empty() {
                    let s = source.ext.to_ascii_lowercase();
                    if matches!(s.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif") {
                        s
                    } else if source.has_alpha {
                        "png".into()
                    } else {
                        "jpg".into()
                    }
                } else {
                    fmt
                }
            }
            CompressKind::Audio => match self.audio_codec.as_str() {
                "mp3" => "mp3".into(),
                "aac" => "m4a".into(),
                "opus" => "opus".into(),
                "vorbis" => "ogg".into(),
                "flac" => "flac".into(),
                _ => {
                    let s = source.ext.to_ascii_lowercase();
                    if matches!(s.as_str(), "mp3" | "m4a" | "ogg" | "opus" | "flac") {
                        s
                    } else {
                        "mp3".into()
                    }
                }
            },
            CompressKind::Video => {
                if self.video_codec == "vp9" {
                    "webm".into()
                } else {
                    let s = source.ext.to_ascii_lowercase();
                    if matches!(s.as_str(), "mp4" | "mkv" | "webm" | "mov") {
                        s
                    } else {
                        "mp4".into()
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SizeEstimate {
    Estimated { bytes: u64, is_target: bool },
    Unavailable,
}

fn parse_bitrate_bps(raw: &str) -> Option<u64> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s == "original" || s == "auto" {
        return None;
    }
    if let Some(m) = s.strip_suffix('m') {
        m.parse::<f64>().ok().map(|v| (v * 1_000_000.0) as u64)
    } else if let Some(k) = s.strip_suffix('k') {
        k.parse::<f64>().ok().map(|v| (v * 1_000.0) as u64)
    } else {
        s.parse::<u64>().ok()
    }
}

/// Estimates final size only when there is a solid bitrate/target-size basis.
/// Never fabricates guarantees for CRF or image-quality modes.
pub fn estimate_compressed_size(
    source: &SourceMediaInfo,
    config: &CompressionConfig,
) -> SizeEstimate {
    let kind = CompressKind::from_source(source);
    if kind == CompressKind::Image || source.duration_secs <= 0.0 {
        return SizeEstimate::Unavailable;
    }
    if let Some(mb) = config.target_size_mb
        && mb > 0.05
    {
        return SizeEstimate::Estimated {
            bytes: (mb as f64 * 1_024.0 * 1_024.0) as u64,
            is_target: true,
        };
    }
    match kind {
        CompressKind::Video => {
            let Some(vbps) = parse_bitrate_bps(&config.video_bitrate) else {
                return SizeEstimate::Unavailable;
            };
            let abps = if source.has_audio {
                parse_bitrate_bps(&config.audio_bitrate).unwrap_or(128_000)
            } else {
                0
            };
            let total_bytes = ((vbps + abps) as f64 * source.duration_secs / 8.0) * 1.02;
            SizeEstimate::Estimated {
                bytes: total_bytes as u64,
                is_target: false,
            }
        }
        CompressKind::Audio => {
            if config.audio_codec == "flac" || config.audio_vbr {
                return SizeEstimate::Unavailable;
            }
            let Some(abps) = parse_bitrate_bps(&config.audio_bitrate) else {
                return SizeEstimate::Unavailable;
            };
            let total_bytes = (abps as f64 * source.duration_secs / 8.0) * 1.02;
            SizeEstimate::Estimated {
                bytes: total_bytes as u64,
                is_target: false,
            }
        }
        CompressKind::Image => SizeEstimate::Unavailable,
    }
}

/// Computes actual reduction ratio and bytes saved. Negative saved means output grew.
pub fn reduction_stats(original_bytes: u64, final_bytes: u64) -> (f32, i64) {
    if original_bytes == 0 {
        return (0.0, 0);
    }
    let saved = original_bytes as i64 - final_bytes as i64;
    let pct = (saved as f64 / original_bytes as f64 * 100.0) as f32;
    (pct, saved)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompressorState {
    Pending,
    Queued,
    Compressing,
    Completed,
    Failed,
    Cancelled,
}

impl CompressorState {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Compressing)
    }
}

#[derive(Clone, Debug)]
pub struct CompressorJob {
    pub id: i64,
    pub kind: CompressKind,
    pub source: SourceMediaInfo,
    pub config: CompressionConfig,
    pub state: CompressorState,
    pub availability: Availability,
    pub progress: f32,
    pub speed: Option<String>,
    pub elapsed_secs: u64,
    pub eta_secs: Option<u64>,
    pub output_path: Option<PathBuf>,
    pub final_size_bytes: Option<u64>,
    pub error: Option<String>,
    pub used_encoder: Option<String>,
    pub fell_back_to_software: bool,
}

#[derive(Debug)]
pub enum CompressorRequest {
    AddFiles(Vec<PathBuf>, PathBuf),
    RemoveJob(i64),
    SetAvailability(i64, Availability),
    UpdateConfig(i64, Box<CompressionConfig>),
    ApplyConfigToCompatible(CompressKind, Box<CompressionConfig>),
    StartOne(i64, Box<CompressionConfig>),
    StartAll,
    Cancel(i64),
    CancelAll,
    Retry(i64),
    ClearCompleted,
    UpdateSettings(Box<Settings>),
    Quit,
}

#[derive(Clone, Debug)]
pub enum CompressorEvent {
    Capabilities(Box<FfmpegCapabilities>),
    JobUpdated(Box<CompressorJob>),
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
pub struct CompressorClient {
    pub tx: async_channel::Sender<CompressorRequest>,
    pub rx: async_channel::Receiver<CompressorEvent>,
}

fn sanitize_filename_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "compressed".into()
    } else {
        trimmed.into()
    }
}

pub fn resolve_compressed_output_path(source: &Path, output_dir: &Path, ext: &str) -> PathBuf {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "media".into());
    let safe_stem = sanitize_filename_stem(&stem);
    let safe_ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let mut candidate = output_dir.join(format!("{safe_stem}-compressed.{safe_ext}"));
    let mut n = 2usize;
    while candidate.exists() || candidate == source {
        candidate = output_dir.join(format!("{safe_stem}-compressed ({n}).{safe_ext}"));
        n += 1;
    }
    candidate
}

pub fn build_compress_temp_path(
    output_dir: &Path,
    job_id: i64,
    attempt: u32,
    ext: &str,
) -> PathBuf {
    let safe_ext = ext.trim_start_matches('.').to_ascii_lowercase();
    output_dir.join(format!(".clipx-cmp-{job_id}-{attempt}.{safe_ext}"))
}

fn pick_sw_video_encoder(family: &str, caps: &FfmpegCapabilities) -> &'static str {
    let want = match family {
        "hevc" => "libx265",
        "av1" => {
            if caps.has_encoder("libsvtav1") {
                return "libsvtav1";
            }
            "libaom-av1"
        }
        "vp9" => "libvpx-vp9",
        _ => "libx264",
    };
    if caps.encoders.is_empty() || caps.has_encoder(want) {
        return want;
    }
    if want == "libx264" && caps.has_encoder("libopenh264") {
        return "libopenh264";
    }
    if want == "libx265" {
        if caps.has_encoder("libx264") {
            return "libx264";
        }
        if caps.has_encoder("libopenh264") {
            return "libopenh264";
        }
    }
    "mpeg4"
}

fn pick_audio_encoder(codec: &str, ext: &str, caps: &FfmpegCapabilities) -> &'static str {
    let want = match codec {
        "copy" => return "copy",
        "mp3" => "libmp3lame",
        "aac" => "aac",
        "opus" => "libopus",
        "vorbis" => "libvorbis",
        "flac" => "flac",
        _ => match ext {
            "mp3" => "libmp3lame",
            "m4a" | "mp4" | "mov" => "aac",
            "opus" | "webm" => "libopus",
            "ogg" => "libvorbis",
            "flac" => "flac",
            _ => "aac",
        },
    };
    if caps.encoders.is_empty() || caps.has_encoder(want) {
        want
    } else if want == "libvorbis" && caps.has_encoder("libopus") {
        "libopus"
    } else if caps.has_encoder("aac") {
        "aac"
    } else {
        want
    }
}

/// Builds pure argv list for FFmpeg compression (zero shell interpolation).
/// Returns `(args, chosen_encoder, used_hw)`.
pub fn build_compress_args(
    source: &SourceMediaInfo,
    temp_output: &Path,
    config: &CompressionConfig,
    caps: &FfmpegCapabilities,
    force_software: bool,
) -> (Vec<String>, Option<String>, bool) {
    let kind = CompressKind::from_source(source);
    let out_ext = config.resolved_output_ext(source, kind);
    let mut args = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-y".into(),
    ];

    let chosen_family = match config.video_codec.as_str() {
        "auto" | "" => {
            if out_ext == "webm" {
                "vp9"
            } else {
                "h264"
            }
        }
        other => other,
    };

    let hw_enc = if kind == CompressKind::Video
        && !force_software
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

    if config.preserve_metadata && out_ext != "gif" {
        args.push("-map_metadata".into());
        args.push("0".into());
    } else if !config.preserve_metadata {
        args.push("-map_metadata".into());
        args.push("-1".into());
    }

    match kind {
        CompressKind::Video => {
            let mut vf_parts = Vec::new();
            if config.resolution != "original"
                && let Ok(h) = config.resolution.parse::<u32>()
                && (120..=4320).contains(&h)
            {
                if config.keep_aspect {
                    vf_parts.push(format!("scale=-2:{h}"));
                } else {
                    vf_parts.push(format!("scale=trunc(iw/2)*2:{h}"));
                }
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
                && (1..=120).contains(&fps)
            {
                args.push("-r".into());
                args.push(fps.to_string());
            }

            let (venc, used_hw) = if let Some(hw) = hw_enc {
                (hw.ffmpeg_name.clone(), true)
            } else {
                (
                    pick_sw_video_encoder(chosen_family, caps).to_string(),
                    false,
                )
            };
            args.push("-c:v".into());
            args.push(venc.clone());

            if matches!(venc.as_str(), "libx264" | "libx265") && !config.encoder_preset.is_empty() {
                args.push("-preset".into());
                args.push(config.encoder_preset.clone());
            } else if venc == "libsvtav1" {
                let p = match config.encoder_preset.as_str() {
                    "ultrafast" => "10",
                    "veryfast" => "9",
                    "faster" => "8",
                    "fast" => "7",
                    "medium" => "6",
                    "slow" => "4",
                    "slower" => "3",
                    _ => "6",
                };
                args.push("-preset".into());
                args.push(p.into());
            }

            let target_vbps = config.target_size_mb.and_then(|mb| {
                if mb > 0.05 && source.duration_secs > 0.1 {
                    let abps = if source.has_audio {
                        parse_bitrate_bps(&config.audio_bitrate).unwrap_or(128_000)
                    } else {
                        0
                    };
                    let total_bps = (mb as f64 * 1_024.0 * 1_024.0 * 8.0) / source.duration_secs;
                    let vbps = (total_bps - abps as f64).max(100_000.0);
                    Some((vbps / 1_000.0).round() as u64)
                } else {
                    None
                }
            });

            if let Some(kbps) = target_vbps {
                args.push("-b:v".into());
                args.push(format!("{kbps}k"));
            } else if config.video_bitrate != "original" && !config.video_bitrate.is_empty() {
                args.push("-b:v".into());
                args.push(config.video_bitrate.clone());
            } else if let Some(crf) = config.video_crf {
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
                } else if matches!(venc.as_str(), "libx264" | "libx265" | "libsvtav1") {
                    args.push("-crf".into());
                    args.push(q);
                }
            }

            if !is_vaapi
                && matches!(out_ext.as_str(), "mp4" | "mov")
                && matches!(venc.as_str(), "libx264" | "libopenh264")
            {
                args.push("-pix_fmt".into());
                args.push("yuv420p".into());
            }

            if source.has_audio {
                let aenc = pick_audio_encoder(&config.audio_codec, &out_ext, caps);
                args.push("-c:a".into());
                args.push(aenc.into());
                if aenc != "copy"
                    && aenc != "flac"
                    && config.audio_bitrate != "original"
                    && !config.audio_bitrate.is_empty()
                {
                    args.push("-b:a".into());
                    args.push(config.audio_bitrate.clone());
                }
            } else {
                args.push("-an".into());
            }

            if matches!(out_ext.as_str(), "mp4" | "mov") {
                args.push("-movflags".into());
                args.push("+faststart".into());
            }

            args.push(temp_output.to_string_lossy().to_string());
            (args, Some(venc), used_hw)
        }
        CompressKind::Audio => {
            args.push("-vn".into());
            let aenc = pick_audio_encoder(&config.audio_codec, &out_ext, caps);
            args.push("-c:a".into());
            args.push(aenc.into());
            if aenc == "libmp3lame" && config.audio_vbr {
                let q = match config.audio_bitrate.as_str() {
                    "320k" => "0",
                    "256k" => "1",
                    "192k" => "2",
                    "128k" => "5",
                    "96k" => "6",
                    "64k" => "8",
                    "48k" => "9",
                    _ => "4",
                };
                args.push("-q:a".into());
                args.push(q.into());
            } else if aenc == "libvorbis" && config.audio_vbr {
                let q = match config.audio_bitrate.as_str() {
                    "320k" => "9",
                    "256k" => "8",
                    "192k" => "6",
                    "128k" => "4",
                    "96k" => "3",
                    "64k" => "1",
                    _ => "4",
                };
                args.push("-q:a".into());
                args.push(q.into());
            } else if aenc == "libopus" {
                args.push("-vbr".into());
                args.push(if config.audio_vbr { "on" } else { "off" }.into());
                if config.audio_bitrate != "original" && !config.audio_bitrate.is_empty() {
                    args.push("-b:a".into());
                    args.push(config.audio_bitrate.clone());
                }
            } else if aenc != "flac"
                && aenc != "copy"
                && config.audio_bitrate != "original"
                && !config.audio_bitrate.is_empty()
            {
                args.push("-b:a".into());
                args.push(config.audio_bitrate.clone());
            }

            if let Some(sr) = config.sample_rate {
                args.push("-ar".into());
                args.push(sr.to_string());
            }
            if let Some(ch) = config.channels {
                args.push("-ac".into());
                args.push(ch.clamp(1, 2).to_string());
            }
            args.push(temp_output.to_string_lossy().to_string());
            (args, Some(aenc.into()), false)
        }
        CompressKind::Image => {
            if config.resolution != "original"
                && let Ok(max_dim) = config.resolution.parse::<u32>()
                && (64..=8192).contains(&max_dim)
            {
                let filter = if config.keep_aspect {
                    format!(
                        "scale='min({max_dim},iw)':'min({max_dim},ih)':force_original_aspect_ratio=decrease"
                    )
                } else {
                    format!("scale={max_dim}:{max_dim}")
                };
                args.push("-vf".into());
                args.push(filter);
            }
            args.push("-frames:v".into());
            args.push("1".into());
            args.push("-update".into());
            args.push("1".into());
            let q = config.image_quality.clamp(1, 100);
            let enc_name = match out_ext.as_str() {
                "jpg" | "jpeg" => {
                    // FFmpeg MJPEG q:v is 2 (best) .. 31 (smallest).
                    let qv = (31.0 - (q as f32 / 100.0) * 29.0).round().clamp(2.0, 31.0) as u32;
                    args.push("-q:v".into());
                    args.push(qv.to_string());
                    "mjpeg"
                }
                "webp" => {
                    args.push("-c:v".into());
                    args.push("libwebp".into());
                    if config.lossless {
                        args.push("-lossless".into());
                        args.push("1".into());
                    } else {
                        args.push("-quality".into());
                        args.push(q.to_string());
                    }
                    "libwebp"
                }
                "png" => {
                    let level = ((100 - q) as f32 / 11.0).round().clamp(0.0, 9.0) as u32;
                    args.push("-compression_level".into());
                    args.push(level.to_string());
                    "png"
                }
                _ => "copy",
            };
            args.push(temp_output.to_string_lossy().to_string());
            (args, Some(enc_name.into()), false)
        }
    }
}

struct WorkerState {
    settings: Settings,
    caps: FfmpegCapabilities,
    jobs: Vec<CompressorJob>,
    running: HashMap<i64, Arc<Notify>>,
    next_id: i64,
    tx: async_channel::Sender<CompressorEvent>,
    thumb_dir: PathBuf,
}

impl WorkerState {
    fn emit_job(&self, id: i64) {
        if let Some(job) = self.jobs.iter().find(|j| j.id == id) {
            let _ = self
                .tx
                .try_send(CompressorEvent::JobUpdated(Box::new(job.clone())));
        }
    }

    fn max_concurrent(&self) -> usize {
        self.settings.converter.max_concurrent.clamp(1, 8)
    }

    fn start_ready_jobs(&mut self, join_set: &mut JoinSet<CompressOutcome>) {
        let cap = self.max_concurrent();
        while self.running.len() < cap {
            let Some(idx) = self
                .jobs
                .iter()
                .position(|j| j.state == CompressorState::Queued)
            else {
                break;
            };
            let job = &mut self.jobs[idx];
            if job.config.output_dir.as_os_str().is_empty() {
                job.config.output_dir = clipx_platform::default_compressed_dir();
            }
            let job_id = job.id;
            let source = job.source.clone();
            let config = job.config.clone();
            let bin_dir = self.settings.binaries.clone();
            let ffmpeg_override = self.settings.ffmpeg_path.clone();
            let caps = self.caps.clone();
            let tx = self.tx.clone();
            let cancel = Arc::new(Notify::new());
            self.running.insert(job_id, cancel.clone());
            job.state = CompressorState::Compressing;
            job.error = None;
            job.progress = 0.0;
            job.speed = None;
            job.eta_secs = None;
            job.elapsed_secs = 0;
            job.fell_back_to_software = false;
            self.emit_job(job_id);
            join_set.spawn(run_single_compression(
                job_id,
                source,
                config,
                bin_dir,
                ffmpeg_override,
                caps,
                tx,
                cancel,
            ));
        }
    }
}

type CompressOutcome = (i64, Result<(PathBuf, u64), String>, bool, Option<String>);

#[allow(clippy::too_many_arguments)]
async fn run_single_compression(
    job_id: i64,
    source: SourceMediaInfo,
    config: CompressionConfig,
    bin_dir: PathBuf,
    ffmpeg_override: PathBuf,
    caps: FfmpegCapabilities,
    ev_tx: async_channel::Sender<CompressorEvent>,
    cancel: Arc<Notify>,
) -> CompressOutcome {
    let kind = CompressKind::from_source(&source);
    let out_ext = config.resolved_output_ext(&source, kind);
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
        let temp_path = build_compress_temp_path(&out_dir, job_id, attempt, &out_ext);
        let _ = tokio::fs::remove_file(&temp_path).await;
        let (args, chosen_enc, used_hw) =
            build_compress_args(&source, &temp_path, &config, &caps, force_software);

        let mut cmd = clipx_platform::command_with_override(&bin_dir, &ffmpeg_override, "ffmpeg");
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                return (
                    job_id,
                    Err(format!("Failed to start FFmpeg: {e}")),
                    fell_back,
                    chosen_enc,
                );
            }
        };
        let pid = child.id();
        let term_id = 1_000_000 + job_id.max(1);
        let _ = ev_tx.try_send(CompressorEvent::Log {
            job_id: term_id,
            title: format!("Compress · {}", source.file_name),
            pid,
            line: format!("ffmpeg {}", args.join(" ")),
            is_stderr: false,
            replace_last: false,
        });

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let started = Instant::now();
        let duration_secs = source.duration_secs;
        let tx_out = ev_tx.clone();
        let out_title = format!("Compress · {}", source.file_name);
        let stdout_task = tokio::spawn(async move {
            let Some(out) = stdout else {
                return;
            };
            let mut lines = BufReader::new(out).lines();
            let mut acc = ProgressUpdate::default();
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            while let Ok(Some(line)) = lines.next_line().await {
                if parse_ffmpeg_progress_line(&line, &mut acc)
                    && last_emit.elapsed() >= Duration::from_millis(120)
                {
                    let elapsed = started.elapsed().as_secs();
                    let frac = if duration_secs > 0.0
                        && let Some(cur) = acc.out_time_secs
                    {
                        (cur / duration_secs).clamp(0.0, 0.99) as f32
                    } else if acc.ended {
                        1.0
                    } else {
                        0.0
                    };
                    let eta = if duration_secs > 0.0
                        && let (Some(cur), Some(spd)) = (acc.out_time_secs, acc.speed_factor)
                        && spd > 0.05
                    {
                        let rem = (duration_secs - cur).max(0.0) / spd;
                        Some(rem.round() as u64)
                    } else {
                        None
                    };
                    let _ = tx_out.try_send(CompressorEvent::Progress {
                        id: job_id,
                        fraction: frac,
                        speed: acc.speed.clone(),
                        elapsed_secs: elapsed,
                        eta_secs: eta,
                    });
                    last_emit = Instant::now();
                }
            }
            let _ = out_title;
        });

        let err_tail = Arc::new(Mutex::new(Vec::<String>::new()));
        let err_tail_c = err_tail.clone();
        let tx_err = ev_tx.clone();
        let err_title = format!("Compress · {}", source.file_name);
        let stderr_task = tokio::spawn(async move {
            let Some(err) = stderr else {
                return;
            };
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let t = line.trim().to_string();
                if t.is_empty() {
                    continue;
                }
                let _ = tx_err.try_send(CompressorEvent::Log {
                    job_id: term_id,
                    title: err_title.clone(),
                    pid,
                    line: t.clone(),
                    is_stderr: true,
                    replace_last: false,
                });
                let mut tail = err_tail_c.lock().await;
                tail.push(t);
                if tail.len() > 6 {
                    tail.remove(0);
                }
            }
        });

        let status = tokio::select! {
            _ = cancel.notified() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                let _ = tokio::fs::remove_file(&temp_path).await;
                let _ = stdout_task.await;
                let _ = stderr_task.await;
                return (job_id, Err("__CANCELLED__".into()), fell_back, chosen_enc);
            }
            st = child.wait() => st,
        };
        let _ = stdout_task.await;
        let _ = stderr_task.await;

        match status {
            Ok(s) if s.success() => {
                let final_path = resolve_compressed_output_path(&source.path, &out_dir, &out_ext);
                if let Err(e) = tokio::fs::rename(&temp_path, &final_path).await {
                    if let Err(ce) = tokio::fs::copy(&temp_path, &final_path).await {
                        let _ = tokio::fs::remove_file(&temp_path).await;
                        return (
                            job_id,
                            Err(format!("Failed to save output: {e} / {ce}")),
                            fell_back,
                            chosen_enc,
                        );
                    }
                    let _ = tokio::fs::remove_file(&temp_path).await;
                }
                let final_size = tokio::fs::metadata(&final_path)
                    .await
                    .map(|m| m.len())
                    .unwrap_or(0);
                return (job_id, Ok((final_path, final_size)), fell_back, chosen_enc);
            }
            Ok(s) => {
                let _ = tokio::fs::remove_file(&temp_path).await;
                if used_hw && attempt == 1 && !force_software {
                    force_software = true;
                    fell_back = true;
                    let _ = ev_tx.try_send(CompressorEvent::Notice {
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

    (job_id, Err("Compression failed".into()), fell_back, None)
}

/// Starts the asynchronous compressor worker on the supplied Tokio runtime.
pub fn start_compressor(
    rt: &tokio::runtime::Runtime,
    settings: Settings,
    data_dir: PathBuf,
) -> CompressorClient {
    let (req_tx, req_rx) = async_channel::unbounded::<CompressorRequest>();
    let (ev_tx, ev_rx) = async_channel::unbounded::<CompressorEvent>();
    let thumb_dir = data_dir.join("compressor-thumbs");

    rt.spawn(async move {
        let caps = detect_capabilities(&settings.binaries, &settings.ffmpeg_path).await;
        let _ = ev_tx.try_send(CompressorEvent::Capabilities(Box::new(caps.clone())));

        let mut state = WorkerState {
            settings,
            caps,
            jobs: Vec::new(),
            running: HashMap::new(),
            next_id: 0,
            tx: ev_tx.clone(),
            thumb_dir,
        };
        let mut join_set: JoinSet<CompressOutcome> = JoinSet::new();
        let (thumb_tx, thumb_rx) = async_channel::unbounded::<(i64, PathBuf)>();
        let thumb_sem = Arc::new(Semaphore::new(3));

        loop {
            tokio::select! {
                Ok((id, thumb_path)) = thumb_rx.recv() => {
                    if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                        job.source.thumbnail_path = Some(thumb_path.clone());
                        let _ = ev_tx.try_send(CompressorEvent::ThumbnailReady {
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
                        CompressorRequest::Quit => {
                            for cancel in state.running.values() {
                                cancel.notify_waiters();
                            }
                            while join_set.join_next().await.is_some() {}
                            break;
                        }
                        CompressorRequest::UpdateSettings(s) => {
                            state.settings = *s;
                            state.start_ready_jobs(&mut join_set);
                        }
                        CompressorRequest::AddFiles(paths, default_out) => {
                            let existing: HashSet<PathBuf> = state
                                .jobs
                                .iter()
                                .filter(|j| j.state.is_active())
                                .map(|j| j.source.path.clone())
                                .collect();
                            let out_dir = if default_out.as_os_str().is_empty() {
                                clipx_platform::default_compressed_dir()
                            } else {
                                default_out
                            };
                            for path in paths {
                                if existing.contains(&path) {
                                    continue;
                                }
                                match probe_media(&state.settings.binaries, &state.settings.ffprobe_path, &path).await {
                                    Ok(mut info) => {
                                        let kind = CompressKind::from_source(&info);
                                        let needs_thumb = if kind == CompressKind::Image {
                                            info.thumbnail_path = Some(path.clone());
                                            false
                                        } else {
                                            info.has_video || info.has_attached_pic
                                        };
                                        state.next_id += 1;
                                        let id = state.next_id;
                                        let cfg = CompressionConfig::for_source(
                                            &info,
                                            state.settings.converter.accel_mode,
                                            out_dir.clone(),
                                        );
                                        let thumb_info = info.clone();
                                        state.jobs.push(CompressorJob {
                                            id,
                                            kind,
                                            source: info,
                                            config: cfg,
                                            state: CompressorState::Pending,
                                            availability: Availability::Available,
                                            progress: 0.0,
                                            speed: None,
                                            elapsed_secs: 0,
                                            eta_secs: None,
                                            output_path: None,
                                            final_size_bytes: None,
                                            error: None,
                                            used_encoder: None,
                                            fell_back_to_software: false,
                                        });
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
                                        let _ = ev_tx.try_send(CompressorEvent::Error(format!(
                                            "{}: {e}",
                                            path.display()
                                        )));
                                    }
                                }
                            }
                        }
                        CompressorRequest::RemoveJob(id) => {
                            if let Some(cancel) = state.running.remove(&id) {
                                cancel.notify_waiters();
                            }
                            state.jobs.retain(|j| j.id != id);
                            let _ = ev_tx.try_send(CompressorEvent::JobRemoved(id));
                        }
                        CompressorRequest::SetAvailability(id, availability) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                                job.availability = availability;
                                if availability != Availability::Available {
                                    if let Some(cancel) = state.running.get(&id) {
                                        cancel.notify_waiters();
                                    } else if job.state == CompressorState::Queued {
                                        job.state = CompressorState::Cancelled;
                                    }
                                }
                                state.emit_job(id);
                            }
                        }
                        CompressorRequest::UpdateConfig(id, cfg) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id && !j.state.is_active()) {
                                job.config = *cfg;
                            }
                        }
                        CompressorRequest::ApplyConfigToCompatible(kind, cfg) => {
                            let ids: Vec<i64> = state
                                .jobs
                                .iter_mut()
                                .filter(|j| j.kind == kind && !j.state.is_active())
                                .map(|j| {
                                    j.config = (*cfg).clone();
                                    j.id
                                })
                                .collect();
                            for id in ids {
                                state.emit_job(id);
                            }
                        }
                        CompressorRequest::StartOne(id, cfg) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id && j.availability == Availability::Available && !j.state.is_active()) {
                                job.config = *cfg;
                                job.state = CompressorState::Queued;
                                job.error = None;
                                job.progress = 0.0;
                                job.output_path = None;
                                job.final_size_bytes = None;
                                state.emit_job(id);
                            }
                            state.start_ready_jobs(&mut join_set);
                        }
                        CompressorRequest::StartAll => {
                            let ids: Vec<i64> = state
                                .jobs
                                .iter_mut()
                                .filter(|j| j.availability == Availability::Available && matches!(j.state, CompressorState::Pending | CompressorState::Failed | CompressorState::Cancelled))
                                .map(|j| {
                                    j.state = CompressorState::Queued;
                                    j.error = None;
                                    j.progress = 0.0;
                                    j.output_path = None;
                                    j.final_size_bytes = None;
                                    j.id
                                })
                                .collect();
                            for id in ids {
                                state.emit_job(id);
                            }
                            state.start_ready_jobs(&mut join_set);
                        }
                        CompressorRequest::Cancel(id) => {
                            if let Some(cancel) = state.running.get(&id) {
                                cancel.notify_waiters();
                            } else if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id)
                                && matches!(job.state, CompressorState::Pending | CompressorState::Queued)
                            {
                                job.state = CompressorState::Cancelled;
                                state.emit_job(id);
                            }
                        }
                        CompressorRequest::CancelAll => {
                            for cancel in state.running.values() {
                                cancel.notify_waiters();
                            }
                            let ids: Vec<i64> = state
                                .jobs
                                .iter_mut()
                                .filter(|j| j.state == CompressorState::Queued)
                                .map(|j| {
                                    j.state = CompressorState::Cancelled;
                                    j.id
                                })
                                .collect();
                            for id in ids {
                                state.emit_job(id);
                            }
                        }
                        CompressorRequest::Retry(id) => {
                            if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id)
                                && job.availability == Availability::Available
                                && matches!(job.state, CompressorState::Failed | CompressorState::Cancelled)
                            {
                                job.state = CompressorState::Queued;
                                job.error = None;
                                job.progress = 0.0;
                                job.output_path = None;
                                job.final_size_bytes = None;
                                state.emit_job(id);
                            }
                            state.start_ready_jobs(&mut join_set);
                        }
                        CompressorRequest::ClearCompleted => {
                            let ids: Vec<i64> = state
                                .jobs
                                .iter()
                                .filter(|j| matches!(j.state, CompressorState::Completed | CompressorState::Cancelled))
                                .map(|j| j.id)
                                .collect();
                            state.jobs.retain(|j| !ids.contains(&j.id));
                            for id in ids {
                                let _ = ev_tx.try_send(CompressorEvent::JobRemoved(id));
                            }
                        }
                    }
                }
                Some(joined) = join_set.join_next(), if !join_set.is_empty() => {
                    if let Ok((id, result, fell_back, enc)) = joined {
                        state.running.remove(&id);
                        if let Some(job) = state.jobs.iter_mut().find(|j| j.id == id) {
                            job.fell_back_to_software = fell_back;
                            job.used_encoder = enc;
                            match result {
                                Ok((out_path, final_size)) => {
                                    job.state = CompressorState::Completed;
                                    job.progress = 1.0;
                                    job.output_path = Some(out_path);
                                    job.final_size_bytes = Some(final_size);
                                    job.error = None;
                                }
                                Err(msg) if msg == "__CANCELLED__" => {
                                    job.state = CompressorState::Cancelled;
                                    job.error = None;
                                }
                                Err(msg) => {
                                    job.state = CompressorState::Failed;
                                    job.error = Some(msg);
                                }
                            }
                            state.emit_job(id);
                        }
                        state.start_ready_jobs(&mut join_set);
                    }
                }
            }
        }
    });

    CompressorClient {
        tx: req_tx,
        rx: ev_rx,
    }
}
