//! Trimmed export. The source is never written to: output goes to a temporary file that
//! is renamed to a name not yet taken.

use crate::{Event, Tools};
use clipx_media::{FfmpegCapabilities, ProgressUpdate, SourceMediaInfo};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrimMethod {
    /// Re-encodes so the cut lands on the requested instants.
    #[default]
    Accurate,
    /// Copies streams; the start moves to a keyframe.
    Lossless,
}

#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub tools: Tools,
    pub info: SourceMediaInfo,
    pub start: f64,
    pub end: f64,
    pub method: TrimMethod,
    pub output_dir: PathBuf,
    /// File name without extension; empty picks `<source> (trim)`.
    pub name: String,
}

/// First free `<name>.<ext>` in the output folder that is not the source itself.
pub fn output_path(request: &ExportRequest) -> PathBuf {
    let source = &request.info.path;
    let ext = extension(source);
    let typed = request.name.trim();
    // A typed extension is not doubled; the container always follows the source.
    let typed = match typed.rsplit_once('.') {
        Some((stem, given)) if given.eq_ignore_ascii_case(&ext) => stem,
        _ => typed,
    };
    let mut stem = clipx_core::filename(typed);
    if stem.is_empty() {
        let original = source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        stem = clipx_core::filename(&format!("{original} (trim)"));
    }
    if stem.is_empty() {
        stem = "trim".into();
    }
    let mut candidate = request.output_dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while candidate.exists() || candidate == *source {
        candidate = request.output_dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    candidate
}

fn extension(source: &Path) -> String {
    source
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| "mkv".into())
}

/// Where [`run_export`] writes before the file gets its final name.
pub fn temp_path(request: &ExportRequest) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    request.output_dir.join(format!(
        ".clipx-trim-{unique}.{}",
        extension(&request.info.path)
    ))
}

fn push(args: &mut Vec<String>, values: &[&str]) {
    args.extend(values.iter().map(|v| (*v).to_owned()));
}

/// Encoder and quality options keeping the source's codec family where possible.
fn video_encoder(codec: &str, ext: &str, caps: &FfmpegCapabilities, kbps: u32) -> Vec<String> {
    let mut args = Vec::new();
    let bitrate = format!("{}k", kbps.max(2_000));
    let hardware = |family: &str| {
        caps.hw_encoders
            .iter()
            .find(|e| e.validated && e.family == family && !e.ffmpeg_name.ends_with("_vaapi"))
            .map(|e| e.ffmpeg_name.clone())
    };
    let has = |name: &str| caps.has_encoder(name);
    let codec = codec.to_ascii_lowercase();
    let family = match codec.as_str() {
        "hevc" | "vp9" | "vp8" | "av1" | "mpeg4" | "mpeg2video" | "prores" => codec.as_str(),
        "h264" => "h264",
        _ if ext == "webm" => "vp9",
        _ if ext == "avi" => "mpeg4",
        _ => "h264",
    };
    match family {
        "vp9" if has("libvpx-vp9") => push(
            &mut args,
            &[
                "-c:v",
                "libvpx-vp9",
                "-crf",
                "30",
                "-b:v",
                "0",
                "-row-mt",
                "1",
            ],
        ),
        "vp8" if has("libvpx") => push(
            &mut args,
            &["-c:v", "libvpx", "-crf", "8", "-b:v", &bitrate],
        ),
        "av1" if has("libsvtav1") => push(&mut args, &["-c:v", "libsvtav1", "-crf", "28"]),
        "av1" if has("libaom-av1") => push(
            &mut args,
            &[
                "-c:v",
                "libaom-av1",
                "-crf",
                "28",
                "-b:v",
                "0",
                "-cpu-used",
                "6",
            ],
        ),
        "mpeg4" => push(&mut args, &["-c:v", "mpeg4", "-q:v", "2"]),
        "mpeg2video" => push(&mut args, &["-c:v", "mpeg2video", "-q:v", "2"]),
        "prores" => push(&mut args, &["-c:v", "prores_ks", "-profile:v", "3"]),
        "hevc" if has("libx265") => push(&mut args, &["-c:v", "libx265", "-crf", "19"]),
        _ if family == "hevc" && hardware("hevc").is_some() => {
            let encoder = hardware("hevc").unwrap_or_default();
            push(&mut args, &["-c:v", &encoder, "-b:v", &bitrate]);
        }
        _ => {
            if has("libx264") {
                push(
                    &mut args,
                    &["-c:v", "libx264", "-crf", "18", "-preset", "medium"],
                );
            } else if let Some(encoder) = hardware("h264") {
                push(
                    &mut args,
                    &["-c:v", &encoder, "-b:v", &bitrate, "-pix_fmt", "yuv420p"],
                );
            } else {
                push(
                    &mut args,
                    &[
                        "-c:v",
                        "libopenh264",
                        "-b:v",
                        &bitrate,
                        "-pix_fmt",
                        "yuv420p",
                    ],
                );
            }
        }
    }
    args
}

fn audio_encoder(codec: &str, ext: &str) -> Vec<String> {
    let codec = codec.to_ascii_lowercase();
    let encoder = match codec.as_str() {
        "aac" => "aac",
        "mp3" => "libmp3lame",
        "opus" => "libopus",
        "vorbis" => "libvorbis",
        "flac" => "flac",
        "alac" => "alac",
        "ac3" => "ac3",
        pcm if pcm.starts_with("pcm_") => return vec!["-c:a".into(), codec.clone()],
        _ => match ext {
            "webm" | "ogg" | "opus" => "libopus",
            "mp3" | "avi" => "libmp3lame",
            "flac" => "flac",
            "wav" => "pcm_s16le",
            _ => "aac",
        },
    };
    let mut args = vec!["-c:a".to_owned(), encoder.to_owned()];
    if !matches!(encoder, "flac" | "alac" | "pcm_s16le") {
        args.extend(["-b:a".to_owned(), "192k".to_owned()]);
    }
    args
}

/// Full FFmpeg argument list writing the requested range to `output`.
pub fn build_export_args(
    request: &ExportRequest,
    caps: &FfmpegCapabilities,
    output: &Path,
) -> Vec<std::ffi::OsString> {
    let info = &request.info;
    let ext = extension(&info.path);
    let mut args: Vec<std::ffi::OsString> = Vec::new();
    let mut head = Vec::new();
    push(
        &mut head,
        &[
            "-hide_banner",
            "-nostdin",
            "-loglevel",
            "error",
            "-nostats",
            "-progress",
            "pipe:1",
            "-y",
            "-ss",
            &format!("{:.3}", request.start),
            "-t",
            &format!("{:.3}", (request.end - request.start).max(0.0)),
        ],
    );
    args.extend(head.into_iter().map(Into::into));
    args.push("-i".into());
    args.push(info.path.clone().into_os_string());

    let mut tail = Vec::new();
    push(&mut tail, &["-map_metadata", "0"]);
    // `V` leaves attached pictures out of the video selection.
    if info.has_video {
        push(&mut tail, &["-map", "0:V?", "-map", "0:a?", "-map", "0:s?"]);
    } else {
        push(&mut tail, &["-map", "0:a"]);
        if info.has_attached_pic && matches!(ext.as_str(), "mp3" | "m4a" | "flac") {
            push(
                &mut tail,
                &["-map", "0:v?", "-disposition:v", "attached_pic"],
            );
        }
    }
    push(&mut tail, &["-c", "copy"]);
    // PCM is sample accurate without re-encoding.
    let copy_is_exact = !info.has_video && info.audio_codec.starts_with("pcm_");
    if request.method == TrimMethod::Accurate && !copy_is_exact {
        if info.has_video {
            tail.extend(video_encoder(
                &info.video_codec,
                &ext,
                caps,
                info.bitrate_kbps.unwrap_or(8_000),
            ));
        }
        if info.has_audio {
            tail.extend(audio_encoder(&info.audio_codec, &ext));
        }
    } else {
        push(&mut tail, &["-avoid_negative_ts", "make_zero"]);
    }
    if matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "m4a") {
        push(&mut tail, &["-movflags", "+faststart"]);
    }
    args.extend(tail.into_iter().map(Into::into));
    args.push(output.as_os_str().to_owned());
    args
}

async fn export(
    request: &ExportRequest,
    temp: &Path,
    events: &async_channel::Sender<Event>,
) -> Result<PathBuf, String> {
    let length = request.end - request.start;
    if length <= 0.0 {
        return Err("The selected range is empty".into());
    }
    clipx_platform::storage::ensure_writable_dir(&request.output_dir).map_err(|e| e.to_string())?;
    let tools = &request.tools;
    let caps = clipx_media::detect_capabilities(&tools.bin_dir, &tools.ffmpeg).await;
    let mut cmd = tools.command(false);
    cmd.args(build_export_args(request, &caps, temp));
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("FFmpeg has no output")?;
    let mut stderr = child.stderr.take().ok_or("FFmpeg has no error output")?;
    let progress = async {
        let mut lines = BufReader::new(stdout).lines();
        let mut update = ProgressUpdate::default();
        while let Ok(Some(line)) = lines.next_line().await {
            if clipx_media::parse_ffmpeg_progress_line(&line, &mut update)
                && let Some(done) = update.out_time_secs
            {
                let _ =
                    events.try_send(Event::ExportProgress((done / length).clamp(0.0, 1.0) as f32));
            }
        }
    };
    let errors = async {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text).await;
        text
    };
    let (_, errors) = tokio::join!(progress, errors);
    let status = child.wait().await.map_err(|e| e.to_string())?;
    if !status.success() {
        let tail: Vec<&str> = errors.lines().rev().take(3).collect();
        return Err(tail.into_iter().rev().collect::<Vec<_>>().join(" "));
    }
    clipx_media::finalize_unique(temp, || output_path(request)).await
}

pub async fn run_export(
    request: ExportRequest,
    temp: PathBuf,
    events: async_channel::Sender<Event>,
) {
    let event = match export(&request, &temp, &events).await {
        Ok(path) => Event::ExportDone(path),
        Err(message) => {
            let _ = tokio::fs::remove_file(&temp).await;
            Event::ExportFailed(message)
        }
    };
    let _ = events.send(event).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: TrimMethod) -> ExportRequest {
        ExportRequest {
            tools: Tools::default(),
            info: SourceMediaInfo {
                path: PathBuf::from("clip.mp4"),
                has_video: true,
                has_audio: true,
                video_codec: "h264".into(),
                audio_codec: "aac".into(),
                ..Default::default()
            },
            start: 1.5,
            end: 4.0,
            method,
            output_dir: PathBuf::from("out"),
            name: String::new(),
        }
    }

    fn args(method: TrimMethod) -> String {
        build_export_args(
            &request(method),
            &FfmpegCapabilities::default(),
            Path::new("out/x.mp4"),
        )
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
    }

    #[test]
    fn lossless_copies_and_accurate_reencodes() {
        let lossless = args(TrimMethod::Lossless);
        assert!(lossless.contains("-ss 1.500 -t 2.500 -i clip.mp4"));
        assert!(lossless.contains("-c copy"));
        assert!(!lossless.contains("-c:v"));
        assert!(args(TrimMethod::Accurate).contains("-c:a aac"));
    }

    #[test]
    fn output_never_replaces_the_source() {
        let mut same = request(TrimMethod::Accurate);
        same.output_dir = PathBuf::new();
        same.name = "clip".into();
        assert_eq!(output_path(&same), PathBuf::from("clip (2).mp4"));
    }
}
