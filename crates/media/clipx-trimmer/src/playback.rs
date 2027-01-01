//! Preview playback: FFmpeg decodes to pipes, audio goes to the system device and its
//! position is the clock that paces the pictures.

use crate::{Event, PREVIEW_HEIGHT, PREVIEW_WIDTH, RawImage, Tools};
use clipx_media::SourceMediaInfo;
use clipx_platform::audio::{AudioOutput, CHANNELS, SAMPLE_RATE};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::io::AsyncReadExt;

/// One 20 ms block of interleaved samples.
const CHUNK_BYTES: usize = 960 * CHANNELS * 2;
const MAX_PREVIEW_FPS: f64 = 30.0;

#[derive(Default)]
struct AudioState {
    played_frames: AtomicU64,
    finished: AtomicBool,
    /// Set when playback is dropped so queued audio is not played out.
    stop: AtomicBool,
}

struct StopOnDrop(Arc<AudioState>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

fn audio_thread(
    mut chunks: tokio::sync::mpsc::Receiver<Vec<u8>>,
    state: Arc<AudioState>,
    volume: Arc<AtomicU32>,
    events: async_channel::Sender<Event>,
) {
    let mut output = match AudioOutput::open() {
        Ok(output) => output,
        Err(reason) => {
            let _ = events.send_blocking(Event::AudioUnavailable(reason));
            state.finished.store(true, Ordering::Relaxed);
            return;
        }
    };
    let mut written = 0u64;
    while let Some(bytes) = chunks.blocking_recv() {
        if state.stop.load(Ordering::Relaxed) {
            break;
        }
        let gain = f32::from_bits(volume.load(Ordering::Relaxed));
        let samples: Vec<i16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| (f32::from(i16::from_le_bytes([b[0], b[1]])) * gain) as i16)
            .collect();
        if output.write(&samples).is_err() {
            break;
        }
        written += (samples.len() / CHANNELS) as u64;
        state.played_frames.store(
            written.saturating_sub(output.pending_frames()),
            Ordering::Relaxed,
        );
    }
    // Let the device play what it still holds.
    let deadline = Instant::now() + Duration::from_millis(500);
    while !state.stop.load(Ordering::Relaxed)
        && output.pending_frames() > 0
        && Instant::now() < deadline
    {
        state.played_frames.store(
            written.saturating_sub(output.pending_frames()),
            Ordering::Relaxed,
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    state.finished.store(true, Ordering::Relaxed);
}

/// Audio position while sound is running, wall time otherwise.
struct Clock {
    start: f64,
    audio: Option<Arc<AudioState>>,
    anchor: (f64, Instant),
}

impl Clock {
    fn now(&mut self) -> f64 {
        if let Some(audio) = &self.audio {
            let time = self.start
                + audio.played_frames.load(Ordering::Relaxed) as f64 / f64::from(SAMPLE_RATE);
            self.anchor = (time, Instant::now());
            if !audio.finished.load(Ordering::Relaxed) {
                return time;
            }
            self.audio = None;
        }
        self.anchor.0 + self.anchor.1.elapsed().as_secs_f64()
    }
}

pub(crate) async fn run(
    tools: Tools,
    info: Arc<SourceMediaInfo>,
    play: u64,
    start: f64,
    end: f64,
    volume: Arc<AtomicU32>,
    events: async_channel::Sender<Event>,
) {
    let length = (end - start).max(0.0);
    let seek = format!("{start:.3}");
    let duration = format!("{length:.3}");
    let input = |extra: &[&str]| {
        let mut cmd = tools.command(false);
        cmd.args([
            "-v", "error", "-nostdin", "-ss", &seek, "-t", &duration, "-i",
        ])
        .arg(&info.path)
        .args(extra)
        .arg("pipe:1")
        .stderr(std::process::Stdio::null());
        cmd.spawn()
    };

    let mut audio = None;
    let mut _audio_child = None;
    let mut _stop_audio = None;
    let mut audio_feed = None;
    if info.has_audio
        && let Ok(mut child) = input(&["-map", "0:a:0", "-ac", "2", "-ar", "48000", "-f", "s16le"])
        && let Some(mut out) = child.stdout.take()
    {
        let state = Arc::new(AudioState::default());
        let (chunk_tx, chunk_rx) = tokio::sync::mpsc::channel::<Vec<u8>>(6);
        let (thread_state, thread_events) = (state.clone(), events.clone());
        let spawned = std::thread::Builder::new()
            .name("clipx-trim-audio".into())
            .spawn(move || audio_thread(chunk_rx, thread_state, volume, thread_events));
        if spawned.is_ok() {
            _stop_audio = Some(StopOnDrop(state.clone()));
            audio = Some(state);
            _audio_child = Some(child);
            audio_feed = Some(async move {
                loop {
                    let mut bytes = vec![0u8; CHUNK_BYTES];
                    let mut filled = 0;
                    while filled < bytes.len() {
                        match out.read(&mut bytes[filled..]).await {
                            Ok(0) | Err(_) => break,
                            Ok(read) => filled += read,
                        }
                    }
                    bytes.truncate(filled);
                    if filled == 0 || chunk_tx.send(bytes).await.is_err() {
                        break;
                    }
                }
            });
        }
    }

    let rate = info
        .fps
        .map(f64::from)
        .filter(|fps| *fps > 0.0)
        .unwrap_or(MAX_PREVIEW_FPS)
        .min(MAX_PREVIEW_FPS);
    let filter = format!("fps={rate},{}", crate::preview::preview_filter());
    let mut _video_child = None;
    let mut video = None;
    if info.has_video
        && let Ok(mut child) = input(&[
            "-map", "0:v:0", "-vf", &filter, "-pix_fmt", "bgra", "-f", "rawvideo",
        ])
    {
        video = child.stdout.take();
        _video_child = Some(child);
    }

    let pictures = async {
        let mut clock = Clock {
            start,
            audio,
            anchor: (start, Instant::now()),
        };
        let size = PREVIEW_WIDTH as usize * PREVIEW_HEIGHT as usize * 4;
        let mut index = 0u64;
        loop {
            let picture = match &mut video {
                Some(out) => {
                    let mut bgra = vec![0u8; size];
                    match out.read_exact(&mut bgra).await {
                        Ok(_) => Some(bgra),
                        Err(_) => {
                            video = None;
                            None
                        }
                    }
                }
                None => None,
            };
            let due = start + index as f64 / rate;
            index += 1;
            let mut now = clock.now();
            let target = if picture.is_some() { due } else { now + 0.03 };
            while now < target.min(end) {
                let wait = (target - now).clamp(0.002, 0.015);
                tokio::time::sleep(Duration::from_secs_f64(wait)).await;
                now = clock.now();
            }
            // A picture that is already late is skipped to catch up with the sound.
            if let Some(bgra) = picture
                && now - due < 0.12
            {
                let image = RawImage {
                    width: PREVIEW_WIDTH,
                    height: PREVIEW_HEIGHT,
                    bgra,
                };
                if events
                    .send(Event::PlaybackFrame { play, image })
                    .await
                    .is_err()
                {
                    return;
                }
            }
            let time = clock.now().min(end);
            let _ = events.try_send(Event::Position { play, time });
            let drained = info.has_video && video.is_none() && clock.audio.is_none();
            if time >= end - 0.005 || drained {
                break;
            }
        }
        let _ = events.send(Event::PlaybackEnded { play }).await;
    };

    // Dropping this future stops both decoders and silences the audio thread.
    match audio_feed {
        Some(feed) => {
            tokio::join!(feed, pictures);
        }
        None => pictures.await,
    }
}
