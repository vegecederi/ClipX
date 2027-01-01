//! Still pictures, waveform peaks and keyframe lookup, all streamed from FFmpeg.

use crate::{Event, PREVIEW_HEIGHT, PREVIEW_WIDTH, RawImage, THUMB_HEIGHT, THUMB_WIDTH, Tools};
use clipx_media::SourceMediaInfo;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::io::AsyncReadExt;

const DECODE_TIMEOUT: Duration = Duration::from_secs(20);
const WAVE_RATE: u32 = 8_000;
/// Upper bound on stored peaks, whatever the duration.
const WAVE_MAX_BUCKETS: f64 = 200_000.0;

pub(crate) async fn probe(tools: &Tools, path: &Path) -> Result<SourceMediaInfo, String> {
    if let Err(reason) = clipx_media::check_media_input(path) {
        return Err(reason.message(path));
    }
    let info = clipx_media::probe_media(&tools.bin_dir, &tools.ffprobe, path)
        .await
        .map_err(|e| e.to_string())?;
    if info.duration_secs <= 0.0 || !(info.has_video || info.has_audio) {
        return Err(format!("{}: no playable audio or video", path.display()));
    }
    Ok(info)
}

/// Filter producing a transparent-padded BGRA picture of exactly the preview size.
/// Pixel aspect is normalized first; FFmpeg applies rotation metadata by itself.
pub(crate) fn preview_filter() -> String {
    format!(
        "scale=trunc(iw*sar/2)*2:ih,setsar=1,\
         scale={PREVIEW_WIDTH}:{PREVIEW_HEIGHT}:force_original_aspect_ratio=decrease,\
         format=bgra,pad={PREVIEW_WIDTH}:{PREVIEW_HEIGHT}:(ow-iw)/2:(oh-ih)/2:color=0x00000000"
    )
}

async fn still(
    tools: &Tools,
    path: &Path,
    time: Option<f64>,
    keyframe_only: bool,
    filter: &str,
    width: u32,
    height: u32,
) -> Option<RawImage> {
    let mut cmd = tools.command(false);
    cmd.args(["-v", "error", "-nostdin", "-threads", "1"]);
    if let Some(time) = time {
        if keyframe_only {
            cmd.arg("-noaccurate_seek");
        }
        cmd.args(["-ss", &format!("{time:.3}")]);
    }
    cmd.arg("-i").arg(path).args([
        "-map",
        "0:v:0",
        "-frames:v",
        "1",
        "-vf",
        filter,
        "-pix_fmt",
        "bgra",
        "-f",
        "rawvideo",
        "pipe:1",
    ]);
    let output = tokio::time::timeout(DECODE_TIMEOUT, cmd.output())
        .await
        .ok()?
        .ok()?;
    let expected = width as usize * height as usize * 4;
    (output.stdout.len() == expected).then_some(RawImage {
        width,
        height,
        bgra: output.stdout,
    })
}

pub(crate) async fn frame(
    tools: Tools,
    info: Arc<SourceMediaInfo>,
    generation: u64,
    time: f64,
    events: async_channel::Sender<Event>,
) {
    if !info.has_video {
        return;
    }
    // The very end of a file has no picture to decode.
    let last = info.duration_secs - 1.5 / f64::from(info.fps.unwrap_or(30.0).max(1.0));
    let time = time.min(last).max(0.0);
    if let Some(image) = still(
        &tools,
        &info.path,
        Some(time),
        false,
        &preview_filter(),
        PREVIEW_WIDTH,
        PREVIEW_HEIGHT,
    )
    .await
    {
        let _ = events.send(Event::Frame { generation, image }).await;
    }
}

pub(crate) async fn cover(
    tools: Tools,
    path: PathBuf,
    generation: u64,
    events: async_channel::Sender<Event>,
) {
    if let Some(image) = still(
        &tools,
        &path,
        None,
        false,
        &preview_filter(),
        PREVIEW_WIDTH,
        PREVIEW_HEIGHT,
    )
    .await
    {
        let _ = events.send(Event::Frame { generation, image }).await;
    }
}

pub(crate) async fn thumbnails(
    tools: Tools,
    path: PathBuf,
    generation: u64,
    times_ms: Vec<u64>,
    events: async_channel::Sender<Event>,
) {
    let filter = format!(
        "scale={THUMB_WIDTH}:{THUMB_HEIGHT}:force_original_aspect_ratio=increase,\
         crop={THUMB_WIDTH}:{THUMB_HEIGHT}"
    );
    for time_ms in times_ms {
        // Keyframe seeking keeps thumbnails cheap on long files.
        let image = still(
            &tools,
            &path,
            Some(time_ms as f64 / 1000.0),
            true,
            &filter,
            THUMB_WIDTH,
            THUMB_HEIGHT,
        )
        .await;
        if let Some(image) = image {
            let event = Event::Thumbnail {
                generation,
                time_ms,
                image,
            };
            if events.send(event).await.is_err() {
                return;
            }
        }
    }
}

/// Decodes the first audio stream at a low rate and reports peaks progressively,
/// so memory stays bounded however long the file is.
pub(crate) async fn waveform(
    tools: Tools,
    info: Arc<SourceMediaInfo>,
    generation: u64,
    events: async_channel::Sender<Event>,
) {
    let samples_per_bucket = (info.duration_secs * f64::from(WAVE_RATE) / WAVE_MAX_BUCKETS)
        .ceil()
        .max(80.0) as usize;
    let bucket_secs = samples_per_bucket as f64 / f64::from(WAVE_RATE);
    let send = |peaks: Vec<u8>, done: bool| {
        events.send(Event::Waveform {
            generation,
            bucket_secs,
            peaks,
            done,
        })
    };
    if !info.has_audio {
        let _ = send(Vec::new(), true).await;
        return;
    }
    let mut cmd = tools.command(false);
    cmd.args(["-v", "error", "-nostdin", "-i"])
        .arg(&info.path)
        .args(["-map", "0:a:0", "-ac", "1", "-ar", "8000", "-f", "s16le"])
        .arg("pipe:1")
        .stderr(std::process::Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        let _ = send(Vec::new(), true).await;
        return;
    };
    let Some(mut out) = child.stdout.take() else {
        return;
    };
    let mut buffer = vec![0u8; 64 * 1024];
    let mut carry: Option<u8> = None;
    let (mut peaks, mut peak, mut counted) = (Vec::new(), 0u16, 0usize);
    let mut last_report = Instant::now();
    loop {
        let read = match out.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        for &byte in &buffer[..read] {
            let Some(low) = carry.take() else {
                carry = Some(byte);
                continue;
            };
            peak = peak.max(i16::from_le_bytes([low, byte]).unsigned_abs());
            counted += 1;
            if counted == samples_per_bucket {
                peaks.push((peak >> 7).min(255) as u8);
                (peak, counted) = (0, 0);
            }
        }
        if last_report.elapsed() > Duration::from_millis(250) && !peaks.is_empty() {
            last_report = Instant::now();
            if send(std::mem::take(&mut peaks), false).await.is_err() {
                return;
            }
        }
    }
    if counted > 0 {
        peaks.push((peak >> 7).min(255) as u8);
    }
    let _ = send(peaks, true).await;
}

pub(crate) async fn keyframe(
    tools: Tools,
    path: PathBuf,
    time: f64,
    events: async_channel::Sender<Event>,
) {
    let mut cmd = tools.command(true);
    cmd.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-skip_frame",
        "nokey",
        "-show_entries",
        "frame=pts_time",
        "-of",
        "csv=p=0",
        "-read_intervals",
        &format!("{:.3}%{:.3}", (time - 30.0).max(0.0), time + 0.05),
    ])
    .arg(&path);
    let found = match tokio::time::timeout(DECODE_TIMEOUT, cmd.output()).await {
        Ok(Ok(output)) => last_keyframe(&String::from_utf8_lossy(&output.stdout), time),
        _ => None,
    };
    let _ = events
        .send(Event::Keyframe {
            requested: time,
            keyframe: found,
        })
        .await;
}

fn last_keyframe(csv: &str, time: f64) -> Option<f64> {
    csv.lines()
        .filter_map(|line| line.split(',').next()?.trim().parse::<f64>().ok())
        .filter(|&pts| pts <= time + 0.001)
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keyframe_is_the_last_one_not_after_the_cut() {
        assert_eq!(super::last_keyframe("0.0\n2.0,\n4.0\n", 3.5), Some(2.0));
        assert_eq!(super::last_keyframe("", 3.5), None);
    }
}
