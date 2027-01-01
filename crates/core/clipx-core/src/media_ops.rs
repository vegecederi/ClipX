//! The contract between the media engines (converter, compressor and trimmer) and their
//! remote callers. Callers choose from fixed options; FFmpeg arguments and output
//! folders are deliberately absent.

use crate::downloads::DownloadEventKind;
use std::{future::Future, path::PathBuf, pin::Pin};

pub use crate::downloads::DownloadEventKind as OperationEventKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Convert,
    Compress,
    Trim,
}

impl OperationKind {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Convert => "convert",
            Self::Compress => "compress",
            Self::Trim => "trim",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationState {
    /// Added in the application and not started yet.
    Pending,
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl OperationState {
    pub fn finished(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone)]
pub struct Operation {
    /// `<kind>-<number>`, unique while the application runs.
    pub id: String,
    pub kind: OperationKind,
    pub state: OperationState,
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    /// From 0 to 1.
    pub progress: f32,
    pub speed: Option<String>,
    pub elapsed_secs: u64,
    pub eta_secs: Option<u64>,
    pub error: Option<String>,
}

/// Unset options keep the converter's defaults for the chosen format.
#[derive(Debug, Clone, Default)]
pub struct NewConversion {
    pub input: PathBuf,
    pub format: String,
    pub resolution: Option<String>,
    pub fps: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub video_bitrate: Option<String>,
    pub audio_bitrate: Option<String>,
    pub quality: Option<u32>,
    pub remux_only: Option<bool>,
    pub preserve_metadata: Option<bool>,
    pub preserve_subtitles: Option<bool>,
}

/// Unset options keep the compressor's preset for the chosen mode.
#[derive(Debug, Clone, Default)]
pub struct NewCompression {
    pub input: PathBuf,
    /// `quality`, `balanced` (default) or `max_compression`.
    pub mode: Option<String>,
    pub video_codec: Option<String>,
    pub video_bitrate: Option<String>,
    pub target_size_mb: Option<f32>,
    pub resolution: Option<String>,
    pub fps: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_bitrate: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NewTrim {
    pub input: PathBuf,
    pub start_secs: f64,
    pub end_secs: f64,
    /// Copy streams instead of re-encoding.
    pub lossless: bool,
    /// File name without folder; the extension follows the source.
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub enum MediaRequest {
    Convert(NewConversion),
    Compress(NewCompression),
    Trim(NewTrim),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    InvalidRequest(String),
    ForbiddenPath,
    NotFound,
    Conflict(String),
    Unprocessable(String),
    Busy,
    Unavailable,
}

pub type OperationFuture = Pin<Box<dyn Future<Output = Result<Operation, MediaError>> + Send>>;

#[derive(Debug, Clone)]
pub struct OperationEvent {
    pub kind: DownloadEventKind,
    /// The operation right after the change, or as last seen when removed.
    pub operation: Operation,
    /// Unix time in milliseconds.
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub enum OperationDelivery {
    Event(Box<OperationEvent>),
    /// The subscriber fell behind and this many events were discarded.
    Missed(u64),
}

/// One subscription to media events. Reading slowly never delays the engines.
pub trait OperationEvents: Send {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<OperationDelivery>> + Send + '_>>;
}

/// The media engines, as seen by the API and the interface.
pub trait MediaOperations: Send + Sync + 'static {
    /// Newest first.
    fn list(&self) -> Vec<Operation>;
    fn get(&self, id: &str) -> Option<Operation>;
    /// Validates the request and queues it; the work continues in the background.
    fn start(&self, request: MediaRequest) -> OperationFuture;
    /// Like [`Self::start`], also accepting an input among the `granted` files, which the
    /// person at this computer picked. Remote callers never get to name any.
    fn start_granted(&self, request: MediaRequest, granted: Vec<PathBuf>) -> OperationFuture {
        let _ = granted;
        self.start(request)
    }
    fn cancel(&self, id: String) -> OperationFuture;
    /// Forgets a finished trim. Conversions and compressions are cleared on their pages.
    fn dismiss(&self, id: &str);
    fn subscribe(&self) -> Box<dyn OperationEvents>;
}
