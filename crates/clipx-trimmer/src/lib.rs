//! Media Trimmer engine: analysis, preview playback and trimmed export through FFmpeg.
//!
//! The worker owns a small runtime on its own thread. Dropping every request sender
//! ends it, which kills all FFmpeg processes (`kill_on_drop`) and releases audio.

mod export;
mod playback;
mod preview;

pub use export::{
    ExportRequest, TrimMethod, build_export_args, output_path, run_export, temp_path,
};

use clipx_media::SourceMediaInfo;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};
use tokio::task::{AbortHandle, JoinSet};

/// Preview frames are letterboxed (with transparency) into this box.
pub const PREVIEW_WIDTH: u32 = 960;
pub const PREVIEW_HEIGHT: u32 = 540;
/// Filmstrip thumbnails are cropped to fill this box.
pub const THUMB_WIDTH: u32 = 128;
pub const THUMB_HEIGHT: u32 = 72;

/// Where the user's FFmpeg lives, taken from the preferences.
#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub bin_dir: PathBuf,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Tools {
    pub(crate) fn command(&self, probe: bool) -> tokio::process::Command {
        let (path, name) = if probe {
            (&self.ffprobe, "ffprobe")
        } else {
            (&self.ffmpeg, "ffmpeg")
        };
        clipx_platform::command_with_override(&self.bin_dir, path, name)
    }
}

/// A decoded picture, `width * height * 4` bytes in BGRA order.
#[derive(Clone)]
pub struct RawImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl std::fmt::Debug for RawImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RawImage({}x{})", self.width, self.height)
    }
}

/// `generation` identifies the opened media and `play` one playback run, so that late
/// answers about something already replaced can be discarded.
#[derive(Debug)]
pub enum Request {
    Open {
        generation: u64,
        tools: Tools,
        path: PathBuf,
    },
    Close,
    /// Decode the single picture at `time`. Only the latest pending request is served.
    Frame {
        time: f64,
    },
    /// Replace the filmstrip queue with these timestamps (milliseconds).
    Thumbnails {
        times_ms: Vec<u64>,
    },
    Play {
        play: u64,
        start: f64,
        end: f64,
    },
    Stop,
    Volume(f32),
    /// Find the keyframe a lossless cut starting at `time` would really begin on.
    Keyframe {
        time: f64,
    },
    Export(Box<ExportRequest>),
    CancelExport,
}

#[derive(Debug)]
pub enum Event {
    Opened {
        generation: u64,
        info: Box<SourceMediaInfo>,
    },
    OpenFailed {
        generation: u64,
        message: String,
    },
    Frame {
        generation: u64,
        image: RawImage,
    },
    Thumbnail {
        generation: u64,
        time_ms: u64,
        image: RawImage,
    },
    /// Next run of waveform peaks, each covering `bucket_secs`.
    Waveform {
        generation: u64,
        bucket_secs: f64,
        peaks: Vec<u8>,
        done: bool,
    },
    Position {
        play: u64,
        time: f64,
    },
    PlaybackFrame {
        play: u64,
        image: RawImage,
    },
    PlaybackEnded {
        play: u64,
    },
    AudioUnavailable(String),
    Keyframe {
        requested: f64,
        keyframe: Option<f64>,
    },
    ExportProgress(f32),
    ExportDone(PathBuf),
    ExportFailed(String),
    ExportCancelled,
}

#[derive(Clone)]
pub struct TrimmerClient {
    tx: async_channel::Sender<Request>,
    pub rx: async_channel::Receiver<Event>,
}

impl TrimmerClient {
    pub fn send(&self, request: Request) {
        let _ = self.tx.try_send(request);
    }

    pub fn spawn() -> std::io::Result<Self> {
        let (tx, requests) = async_channel::unbounded();
        // Bounded: pictures are large, so a slow UI must slow the decoders down.
        let (events, rx) = async_channel::bounded(12);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        std::thread::Builder::new()
            .name("clipx-trimmer".into())
            .spawn(move || runtime.block_on(worker(requests, events)))?;
        Ok(Self { tx, rx })
    }
}

struct Media {
    generation: u64,
    tools: Tools,
    info: Arc<SourceMediaInfo>,
}

fn abort(task: &mut Option<AbortHandle>) {
    if let Some(task) = task.take() {
        task.abort();
    }
}

async fn worker(requests: async_channel::Receiver<Request>, events: async_channel::Sender<Event>) {
    let volume = Arc::new(AtomicU32::new(1.0f32.to_bits()));
    let mut media: Option<Media> = None;
    // Everything tied to the opened media; aborted as a whole when it changes.
    let mut analysis: JoinSet<()> = JoinSet::new();
    let mut frames: JoinSet<()> = JoinSet::new();
    let mut pending_frame: Option<f64> = None;
    let mut opening: Option<AbortHandle> = None;
    let mut thumbnails: Option<AbortHandle> = None;
    let mut playing: Option<AbortHandle> = None;
    let mut keyframe: Option<AbortHandle> = None;
    let mut export: Option<(AbortHandle, PathBuf)> = None;
    let mut exports: JoinSet<()> = JoinSet::new();
    let (opened_tx, opened_rx) = async_channel::unbounded::<Media>();

    loop {
        tokio::select! {
            request = requests.recv() => {
                let Ok(request) = request else { break };
                match request {
                    Request::Open { generation, tools, path } => {
                        abort(&mut opening);
                        abort(&mut playing);
                        abort(&mut thumbnails);
                        abort(&mut keyframe);
                        analysis.abort_all();
                        frames.abort_all();
                        pending_frame = None;
                        media = None;
                        let (events, opened) = (events.clone(), opened_tx.clone());
                        opening = Some(analysis.spawn(async move {
                            match preview::probe(&tools, &path).await {
                                Ok(info) => {
                                    let _ = opened
                                        .send(Media { generation, tools, info: Arc::new(info) })
                                        .await;
                                }
                                Err(message) => {
                                    let _ = events
                                        .send(Event::OpenFailed { generation, message })
                                        .await;
                                }
                            }
                        }));
                    }
                    Request::Close => {
                        abort(&mut playing);
                        abort(&mut thumbnails);
                        abort(&mut keyframe);
                        analysis.abort_all();
                        frames.abort_all();
                        pending_frame = None;
                        media = None;
                    }
                    Request::Frame { time } => {
                        pending_frame = Some(time);
                    }
                    Request::Thumbnails { times_ms } => {
                        abort(&mut thumbnails);
                        if let Some(m) = &media {
                            thumbnails = Some(analysis.spawn(preview::thumbnails(
                                m.tools.clone(),
                                m.info.path.clone(),
                                m.generation,
                                times_ms,
                                events.clone(),
                            )));
                        }
                    }
                    Request::Play { play, start, end } => {
                        abort(&mut playing);
                        frames.abort_all();
                        pending_frame = None;
                        if let Some(m) = &media {
                            playing = Some(analysis.spawn(playback::run(
                                m.tools.clone(),
                                m.info.clone(),
                                play,
                                start,
                                end,
                                volume.clone(),
                                events.clone(),
                            )));
                        }
                    }
                    Request::Stop => abort(&mut playing),
                    Request::Volume(value) => {
                        volume.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                    }
                    Request::Keyframe { time } => {
                        abort(&mut keyframe);
                        if let Some(m) = &media {
                            keyframe = Some(analysis.spawn(preview::keyframe(
                                m.tools.clone(),
                                m.info.path.clone(),
                                time,
                                events.clone(),
                            )));
                        }
                    }
                    Request::Export(request) => {
                        if exports.is_empty() {
                            let temp = export::temp_path(&request);
                            let handle = exports.spawn(export::run_export(
                                *request,
                                temp.clone(),
                                events.clone(),
                            ));
                            export = Some((handle, temp));
                        }
                    }
                    Request::CancelExport => {
                        if let Some((handle, temp)) = export.take() {
                            handle.abort();
                            // Wait for the process to be gone before removing its file.
                            while exports.join_next().await.is_some() {}
                            let _ = tokio::fs::remove_file(temp).await;
                            let _ = events.send(Event::ExportCancelled).await;
                        }
                    }
                }
            }
            Ok(opened) = opened_rx.recv() => {
                let info = opened.info.clone();
                let generation = opened.generation;
                analysis.spawn(preview::waveform(
                    opened.tools.clone(),
                    info.clone(),
                    generation,
                    events.clone(),
                ));
                if !info.has_video && info.has_attached_pic {
                    analysis.spawn(preview::cover(
                        opened.tools.clone(),
                        info.path.clone(),
                        generation,
                        events.clone(),
                    ));
                }
                media = Some(opened);
                let _ = events
                    .send(Event::Opened { generation, info: Box::new((*info).clone()) })
                    .await;
            }
            Some(_) = analysis.join_next(), if !analysis.is_empty() => {}
            Some(_) = frames.join_next(), if !frames.is_empty() => {}
            Some(_) = exports.join_next(), if !exports.is_empty() => {
                export = None;
            }
        }
        // One picture decode at a time; scrubbing only ever queues the latest target.
        if frames.is_empty()
            && let Some(m) = &media
            && let Some(time) = pending_frame.take()
        {
            frames.spawn(preview::frame(
                m.tools.clone(),
                m.info.clone(),
                m.generation,
                time,
                events.clone(),
            ));
        }
    }
}
