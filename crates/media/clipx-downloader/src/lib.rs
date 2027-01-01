mod events;
mod guard;
pub mod monitor;
mod plan;
mod process;
mod service;
mod ytdlp_update;
use anyhow::Result;
use async_channel::{Receiver, Sender};
use clipx_core::removal::{PlannedItem, Removal, RemovalError};
use clipx_core::*;
pub use clipx_media as media;
use clipx_storage::Store;
pub use events::EventBus;
pub use plan::{PlanError, job_meta_from_media, plan_job};
pub use process::{url_host, valid};
pub use service::DownloadService;
use std::{collections::HashMap, path::PathBuf};
use tokio::{
    runtime::Runtime,
    task::{AbortHandle, Id, JoinHandle, JoinSet},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalStream {
    Stdout,
    Stderr,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalLevel {
    #[default]
    Info,
    Warning,
    Error,
    Debug,
}

#[derive(Debug, Clone)]
pub struct TerminalChunk {
    pub session_id: i64,
    pub title: String,
    pub pid: Option<u32>,
    pub stream: TerminalStream,
    pub level: TerminalLevel,
    pub replace_last: bool,
    pub line: String,
}

/// Classifies a terminal line by semantic severity rather than treating all
/// stderr output as errors (FFmpeg writes normal info/progress to stderr, and
/// yt-dlp writes `WARNING:` and `[debug]` to stderr).
pub fn classify_terminal_level(stream: TerminalStream, line: &str) -> TerminalLevel {
    let trimmed = line.trim_start();
    if stream == TerminalStream::App {
        if trimmed.contains("failed:") {
            return TerminalLevel::Error;
        }
        return TerminalLevel::Info;
    }
    if trimmed.starts_with("ERROR:")
        || trimmed.starts_with("FATAL:")
        || trimmed.starts_with("yt-dlp: error:")
        || trimmed.starts_with("Traceback (most recent call last):")
        || (stream == TerminalStream::Stderr
            && (trimmed.starts_with("Error ")
                || trimmed.starts_with("Error:")
                || trimmed.starts_with("error:")
                || trimmed.contains("] Error ")
                || trimmed.contains(": Invalid data found")
                || trimmed.contains(": No such file or directory")
                || trimmed.contains(": Permission denied")
                || trimmed.contains("Conversion failed!")))
    {
        return TerminalLevel::Error;
    }
    if trimmed.starts_with("WARNING:")
        || trimmed.starts_with("Warning:")
        || trimmed.starts_with("warning:")
        || (stream == TerminalStream::Stderr && trimmed.contains("] Warning"))
    {
        return TerminalLevel::Warning;
    }
    if trimmed.starts_with("[debug]") {
        return TerminalLevel::Debug;
    }
    TerminalLevel::Info
}

#[derive(Debug, Clone, Default)]
pub struct ToolDiagnostics {
    pub ytdlp_path: String,
    pub ytdlp_version: String,
    pub ytdlp_can_update: bool,
    pub ffmpeg_path: String,
    pub ffmpeg_version: String,
    pub ffprobe_path: String,
    pub ffprobe_version: String,
    pub summary: String,
}

pub enum Request {
    /// A request whose sender wants to know what happened: the affected job's id.
    Command(Command, Sender<Result<i64, CommandError>>),
    Inspect(String),
    InspectBatch {
        batch_id: String,
        urls: Vec<String>,
    },
    CancelBatchInspect(String),
    Dismiss,
    Add(Box<Job>),
    Pause(i64),
    Cancel(i64),
    CancelRetry(i64),
    Resume(i64),
    PauseAll,
    ResumeAll,
    RetryFailed,
    ClearCompleted,
    ClearHistory,
    RemoveFromHistory(i64),
    SetFavorite(i64, bool),
    Remove(i64),
    RemoveMissing(i64),
    RemoveQueued(i64),
    DeleteFile(i64),
    MoveQueue(i64, i32),
    StartNow(i64),
    SetPriorities(Vec<i64>, DownloadPriority),
    Rename(i64, String),
    SetThumbnail(String, PathBuf),
    FetchEntryThumb {
        url: String,
        index: usize,
        thumb_url: String,
    },
    CheckYtdlpUpdate,
    UpdateYtdlp,
    ClearThumbnailCache,
    Settings(Box<Settings>),
    Quit,
}
#[derive(Debug, Clone)]
pub enum Event {
    Job(Box<Job>),
    Removed(i64),
    Reordered(Vec<i64>),
    Progress(i64, Progress),
    Processing(i64),
    PlaylistItem {
        id: i64,
        index: usize,
        total: usize,
    },
    PlaylistFileDone {
        id: i64,
        bytes: u64,
    },
    PlaylistItemMoved {
        id: i64,
        item: PlaylistDownloadedItem,
    },
    PlaylistItemFailed(i64),
    Media(Box<Media>),
    Image(String, PathBuf),
    EntryImage {
        url: String,
        index: usize,
        path: PathBuf,
    },
    BatchMedia {
        batch_id: String,
        url: String,
        media: Box<Media>,
    },
    BatchError {
        batch_id: String,
        url: String,
        error: String,
    },
    BatchImage {
        batch_id: String,
        url: String,
        path: PathBuf,
    },
    BatchInspectDone {
        batch_id: String,
    },
    Error(String),
    Versions(String),
    Tools(ToolDiagnostics),
    Maintenance {
        ok: bool,
        message: String,
    },
    Terminal(TerminalChunk),
    Tray(clipx_platform::TrayEvent),
}
#[derive(Debug)]
pub enum Command {
    Add(Box<Job>),
    Cancel(i64),
    Retry(i64),
    SetFavorite(i64, bool),
    RemoveFromHistory(i64),
    RemoveMedia(Box<PlannedItem>, Removal),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandError {
    Removal(RemovalError),
    NotFound,
    Duplicate,
    NotAllowed(State),
}
pub struct Client {
    pub tx: Sender<Request>,
    pub rx: Receiver<Event>,
    pub settings: Settings,
    pub jobs: Vec<Job>,
}
pub struct Session {
    pub client: Client,
    pub worker: JoinHandle<()>,
    pub instance_guard: Option<clipx_platform::InstanceGuard>,
    /// The same engine, for callers other than the interface.
    pub downloads: DownloadService,
}

pub fn start(rt: &Runtime) -> Result<Option<Session>> {
    let (dir, folder) = clipx_platform::directories();
    let (instance_guard, instance_rx) = match clipx_platform::acquire_single_instance(rt, &dir) {
        Ok(clipx_platform::SingleInstance::ActivatedExisting) => {
            tracing::info!("Existing ClipX instance activated");
            return Ok(None);
        }
        Ok(clipx_platform::SingleInstance::Primary { guard, rx }) => (Some(guard), Some(rx)),
        Err(e) => {
            tracing::warn!(%e, "Single-instance IPC unavailable; continuing");
            (None, None)
        }
    };
    let (store, settings, jobs) = Store::open(dir.clone(), folder)?;
    let (tx, requests) = async_channel::unbounded();
    let events = EventBus::new(jobs.clone(), settings.clone());
    let rx = events.subscribe();
    let downloads = DownloadService::new(events.clone(), tx.clone(), dir.join("cache"));
    if let Some(recv) = instance_rx {
        let out = events.clone();
        rt.spawn(async move {
            while let Ok(ev) = recv.recv().await {
                let _ = out.try_send(Event::Tray(ev));
            }
        });
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        let (send, recv) = async_channel::unbounded();
        rt.spawn(clipx_platform::tray(send));
        let out = events.clone();
        rt.spawn(async move {
            while let Ok(ev) = recv.recv().await {
                let _ = out.try_send(Event::Tray(ev));
            }
        });
    }
    let mut wait_order = HashMap::new();
    let mut enqueue_seq = 0u64;
    for j in jobs.iter().rev().filter(|j| j.state == State::Queued) {
        enqueue_seq += 1;
        wait_order.insert(j.id, enqueue_seq);
    }
    let worker = Worker {
        store,
        cache: dir.join("cache"),
        settings: settings.clone(),
        jobs: jobs.clone(),
        events,
        running: HashMap::new(),
        retry_timers: HashMap::new(),
        retry_tx: tx.clone(),
        lookup: None,
        batch_lookups: HashMap::new(),
        thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
        pending_refresh: std::collections::HashSet::new(),
        wait_order,
        wait_skips: HashMap::new(),
        enqueue_seq,
    };
    Ok(Some(Session {
        client: Client {
            tx,
            rx,
            settings,
            jobs,
        },
        worker: rt.spawn(worker.run(requests)),
        instance_guard,
        downloads,
    }))
}
/// Number of dispatches ahead of a waiting job before its effective priority ages upward.
const NORMAL_STARVATION_SKIPS: u32 = 3;
const LOW_TO_NORMAL_SKIPS: u32 = 2;
const LOW_TO_HIGH_SKIPS: u32 = 5;

fn effective_priority_rank(priority: DownloadPriority, skips: u32) -> u8 {
    match priority {
        DownloadPriority::High => 2,
        DownloadPriority::Normal => {
            if skips >= NORMAL_STARVATION_SKIPS {
                2
            } else {
                1
            }
        }
        DownloadPriority::Low => {
            if skips >= LOW_TO_HIGH_SKIPS {
                2
            } else if skips >= LOW_TO_NORMAL_SKIPS {
                1
            } else {
                0
            }
        }
    }
}

struct Worker {
    store: Store,
    cache: PathBuf,
    settings: Settings,
    jobs: Vec<Job>,
    events: EventBus,
    running: HashMap<i64, AbortHandle>,
    retry_timers: HashMap<i64, AbortHandle>,
    retry_tx: Sender<Request>,
    lookup: Option<JoinHandle<()>>,
    batch_lookups: HashMap<String, AbortHandle>,
    thumb_sem: std::sync::Arc<tokio::sync::Semaphore>,
    pending_refresh: std::collections::HashSet<i64>,
    wait_order: HashMap<i64, u64>,
    wait_skips: HashMap<i64, u32>,
    enqueue_seq: u64,
}
impl Worker {
    fn mark_enqueued(&mut self, id: i64) {
        self.enqueue_seq += 1;
        self.wait_order.entry(id).or_insert(self.enqueue_seq);
        self.wait_skips.entry(id).or_insert(0);
    }
    fn clear_wait_tracking(&mut self, id: i64) {
        self.wait_order.remove(&id);
        self.wait_skips.remove(&id);
    }
    /// Picks the next eligible pending job using priority (`High -> Normal -> Low`),
    /// FIFO order within the same effective tier, and starvation-preventing aging.
    fn pick_next_pending_id(&mut self) -> Option<i64> {
        // Ensure any newly queued jobs (e.g. loaded from disk or mutated in tests) have order.
        let missing_ids: Vec<i64> = self
            .jobs
            .iter()
            .rev()
            .filter(|j| {
                j.state == State::Queued
                    && !self.running.contains_key(&j.id)
                    && !self.wait_order.contains_key(&j.id)
            })
            .map(|j| j.id)
            .collect();
        for id in missing_ids {
            self.mark_enqueued(id);
        }
        let candidates: Vec<(i64, DownloadPriority, u8, u64)> = self
            .jobs
            .iter()
            .filter(|j| j.state == State::Queued && !self.running.contains_key(&j.id))
            .map(|j| {
                let skips = self.wait_skips.get(&j.id).copied().unwrap_or(0);
                let eff = effective_priority_rank(j.priority, skips);
                let seq = self.wait_order.get(&j.id).copied().unwrap_or(u64::MAX);
                (j.id, j.priority, eff, seq)
            })
            .collect();
        let (winner_id, winner_prio, _winner_eff, winner_seq) = candidates
            .iter()
            .copied()
            .max_by_key(|&(_, _, eff, seq)| (eff, std::cmp::Reverse(seq)))?;
        self.clear_wait_tracking(winner_id);
        // Age waiting jobs that were bypassed by a newer or higher-priority dispatch.
        for (id, prio, _, seq) in candidates {
            if id != winner_id && (seq < winner_seq || prio < winner_prio) {
                *self.wait_skips.entry(id).or_insert(0) += 1;
            }
        }
        Some(winner_id)
    }
    fn cancel_retry_timer(&mut self, id: i64) {
        if let Some(h) = self.retry_timers.remove(&id) {
            h.abort();
        }
    }
    fn error(&self, e: impl ToString) {
        let _ = self.events.try_send(Event::Error(e.to_string()));
    }
    fn publish(&self, id: i64) {
        if let Some(j) = self.jobs.iter().find(|j| j.id == id) {
            if let Err(e) = self.store.save(j) {
                self.error(e)
            }
            let _ = self.events.try_send(Event::Job(Box::new(j.clone())));
        }
    }
    fn check(&self) {
        let settings = self.settings.clone();
        let tx = self.events.clone();
        tokio::spawn(async move {
            let diag = process::tool_diagnostics(&settings).await;
            let _ = tx.try_send(Event::Versions(diag.summary.clone()));
            let _ = tx.try_send(Event::Tools(diag));
        });
    }
    fn active_id(&self, task: Id) -> Option<i64> {
        self.running
            .iter()
            .find_map(|(&id, h)| (h.id() == task).then_some(id))
    }
    fn signal(&mut self, task: Id, event: Event) {
        if matches!(event, Event::Terminal(_)) {
            let _ = self.events.try_send(event);
            return;
        }
        let Some(id) = self.active_id(task) else {
            return;
        };
        let Some(job) = self
            .jobs
            .iter_mut()
            .find(|j| j.id == id && (j.state.running() || j.state == State::Queued))
        else {
            return;
        };
        match &event {
            Event::PlaylistItem {
                id: ev_id, total, ..
            } if *ev_id == id => {
                if job.playlist_selected_count == 0 && *total > 0 {
                    job.playlist_total = job.playlist_total.max(*total);
                    self.publish(id);
                }
                return;
            }
            Event::PlaylistFileDone { id: ev_id, bytes } if *ev_id == id => {
                job.playlist_done += 1;
                job.playlist_bytes = job.playlist_bytes.saturating_add(*bytes);
                job.meta.size_bytes = Some(job.playlist_bytes);
                self.publish(id);
                return;
            }
            Event::PlaylistItemMoved { id: ev_id, item } if *ev_id == id => {
                job.playlist_files.push(item.clone());
                job.playlist_files.sort_by_key(|x| x.index);
                self.publish(id);
                return;
            }
            Event::PlaylistItemFailed(ev_id) if *ev_id == id => {
                job.playlist_failed += 1;
                self.publish(id);
                return;
            }
            _ => {}
        }
        let phase = match &event {
            Event::Processing(i) if *i == id => State::Processing,
            Event::Progress(i, p) if *i == id => {
                // A reserved slot can spend time in extraction or waiting on
                // the remote server. An empty progress sample is not a transfer.
                if job.state == State::Queued && p.fraction == 0. && p.speed == 0. {
                    return;
                }
                State::Downloading
            }
            _ => return,
        };
        let is_playlist = job.playlist;
        let done = job.playlist_done;
        let target = job.target_playlist_count();
        if job.state.transition(phase) {
            self.publish(id)
        }
        if phase == State::Downloading {
            if is_playlist
                && target > 0
                && let Event::Progress(pid, mut prog) = event
            {
                prog.fraction = ((done as f32 + prog.fraction) / target as f32).clamp(0.0, 0.999);
                let _ = self.events.try_send(Event::Progress(pid, prog));
            } else {
                let _ = self.events.try_send(event);
            }
        }
    }
    fn complete(&mut self, task: Id, result: Result<PathBuf>) {
        let Some(id) = self.active_id(task) else {
            return;
        };
        self.running.remove(&id);
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return;
        };
        if !job.state.transition(if result.is_ok() {
            State::Completed
        } else {
            State::Failed
        }) {
            return;
        }
        let mut schedule_retry: Option<(i64, u32)> = None;
        match result {
            Ok(path) => {
                job.file = path;
                job.availability = Availability::Available;
                job.unavailable_tracks.clear();
                job.retry_in_secs = None;
                job.retry_count = 0;
                if job.playlist && job.playlist_bytes > 0 {
                    job.meta.size_bytes = Some(job.playlist_bytes);
                    let target = job.target_playlist_count();
                    if target > 0 && job.playlist_done < target && job.playlist_failed == 0 {
                        job.playlist_done = target;
                    }
                }
                job.meta.completed_at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs() as i64);
            }
            Err(e) => {
                let err_str = format!("{e:#}");
                tracing::warn!(%id, %err_str, "Download failed");
                job.error = friendly_download_error(&err_str);
                if self.settings.auto_retry
                    && is_transient_error(&err_str)
                    && job.retry_count < self.settings.max_auto_retries
                {
                    if is_expired_media_url_error(&err_str) {
                        self.pending_refresh.insert(id);
                    }
                    job.retry_count += 1;
                    let delay = retry_backoff_secs(job.retry_count);
                    job.retry_in_secs = Some(delay);
                    schedule_retry = Some((id, delay));
                } else {
                    self.pending_refresh.remove(&id);
                    job.retry_in_secs = None;
                }
            }
        }
        let state = job.state;
        self.publish(id);
        if let Some((retry_id, delay)) = schedule_retry {
            self.cancel_retry_timer(retry_id);
            let tx = self.retry_tx.clone();
            let handle = tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(delay as u64)).await;
                let _ = tx.send(Request::Resume(retry_id)).await;
            });
            self.retry_timers.insert(retry_id, handle.abort_handle());
        } else {
            // Native notifications are dispatched once from the UI controller so they
            // respect granular NotificationPrefs, focus state, and never duplicate.
            let _ = state;
        }
    }
    /// Checks that a command can apply, then runs it through [`Self::handle`] so it
    /// behaves exactly like the same action in the interface.
    async fn execute(&mut self, command: Command, next: &mut i64) -> Result<i64, CommandError> {
        let find = |jobs: &[Job], id| {
            jobs.iter()
                .find(|j| j.id == id)
                .map(|j| (j.state, j.retry_in_secs.is_some()))
                .ok_or(CommandError::NotFound)
        };
        match command {
            Command::Add(job) => {
                if clipx_core::is_duplicate_active(&self.jobs, &job.url) {
                    return Err(CommandError::Duplicate);
                }
                self.handle(Request::Add(job), next).await;
                Ok(*next)
            }
            Command::Cancel(id) => {
                let (state, retry_pending) = find(&self.jobs, id)?;
                if state == State::Queued || state.running() {
                    self.handle(Request::Cancel(id), next).await;
                } else if retry_pending {
                    self.handle(Request::CancelRetry(id), next).await;
                } else {
                    return Err(CommandError::NotAllowed(state));
                }
                Ok(id)
            }
            Command::Retry(id) => {
                let (state, _) = find(&self.jobs, id)?;
                if !state.retryable() {
                    return Err(CommandError::NotAllowed(state));
                }
                self.handle(Request::Resume(id), next).await;
                Ok(id)
            }
            Command::SetFavorite(id, favorite) => {
                let job = self
                    .jobs
                    .iter()
                    .find(|j| j.id == id)
                    .ok_or(CommandError::NotFound)?;
                if favorite && !job.can_favorite() {
                    return Err(CommandError::NotAllowed(job.state));
                }
                self.handle(Request::SetFavorite(id, favorite), next).await;
                Ok(id)
            }
            Command::RemoveFromHistory(id) => {
                let (state, _) = find(&self.jobs, id)?;
                if state == State::Queued || state.running() {
                    return Err(CommandError::NotAllowed(state));
                }
                if !self.jobs.iter().any(|j| j.id == id && j.in_history()) {
                    return Err(CommandError::NotFound);
                }
                self.handle(Request::RemoveFromHistory(id), next).await;
                Ok(id)
            }
            Command::RemoveMedia(item, removal) => {
                let refused = CommandError::Removal;
                let job = self
                    .jobs
                    .iter()
                    .find(|j| j.id == item.id)
                    .ok_or(refused(RemovalError::NotFound))?;
                item.check(job, removal).map_err(refused)?;
                if removal == Removal::File {
                    for (trashed, file) in item.files.iter().enumerate() {
                        let path = file.path.clone();
                        let moved =
                            tokio::task::spawn_blocking(move || clipx_platform::trash_only(&path))
                                .await;
                        if !matches!(moved, Ok(Ok(()))) {
                            return Err(refused(if trashed == 0 {
                                RemovalError::Trash
                            } else {
                                RemovalError::Partial { trashed }
                            }));
                        }
                    }
                }
                self.handle(Request::Remove(item.id), next).await;
                if self.jobs.iter().any(|j| j.id == item.id) {
                    return Err(refused(RemovalError::Record));
                }
                Ok(item.id)
            }
        }
    }
    async fn handle(&mut self, req: Request, next: &mut i64) {
        match req {
            // Unwrapped by the run loop before reaching this point.
            Request::Command(..) => {}
            Request::Quit => {
                for (_, handle) in self.batch_lookups.drain() {
                    handle.abort();
                }
            }
            Request::InspectBatch { batch_id, urls } => {
                if let Some(prev) = self.batch_lookups.remove(&batch_id) {
                    prev.abort();
                }
                let settings = self.settings.clone();
                let cache = self.cache.clone();
                let tx = self.events.clone();
                let thumb_sem = self.thumb_sem.clone();
                let bid = batch_id.clone();
                let handle = tokio::spawn(async move {
                    // Cap concurrent yt-dlp metadata lookups to avoid process spikes.
                    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(3));
                    let mut set = JoinSet::new();
                    for url in urls {
                        let sem = sem.clone();
                        let settings = settings.clone();
                        let cache = cache.clone();
                        let tx = tx.clone();
                        let thumb_sem = thumb_sem.clone();
                        let bid = bid.clone();
                        set.spawn(async move {
                            let Ok(_permit) = sem.acquire_owned().await else {
                                return;
                            };
                            match process::inspect(&settings, url.clone(), None).await {
                                Ok(m) => {
                                    let thumb = m.thumb.clone();
                                    let _ = tx.try_send(Event::BatchMedia {
                                        batch_id: bid.clone(),
                                        url: url.clone(),
                                        media: Box::new(m),
                                    });
                                    if !thumb.is_empty()
                                        && let Ok(_tp) = thumb_sem.acquire_owned().await
                                    {
                                        let path = process::thumbnail(cache, thumb).await;
                                        if !path.as_os_str().is_empty() {
                                            let _ = tx.try_send(Event::BatchImage {
                                                batch_id: bid,
                                                url,
                                                path,
                                            });
                                        }
                                    }
                                }
                                Err(e) => {
                                    let _ = tx.try_send(Event::BatchError {
                                        batch_id: bid,
                                        url,
                                        error: format!("{e:#}"),
                                    });
                                }
                            }
                        });
                    }
                    while set.join_next().await.is_some() {}
                    let _ = tx.try_send(Event::BatchInspectDone { batch_id: bid });
                });
                self.batch_lookups.insert(batch_id, handle.abort_handle());
            }
            Request::CancelBatchInspect(batch_id) => {
                if let Some(handle) = self.batch_lookups.remove(&batch_id) {
                    handle.abort();
                }
            }
            Request::Inspect(_) | Request::Dismiss => {
                if let Some(handle) = self.lookup.take() {
                    handle.abort();
                    let _ = handle.await;
                }
                if let Request::Inspect(url) = req {
                    let settings = self.settings.clone();
                    let cache = self.cache.clone();
                    let tx = self.events.clone();
                    self.lookup = Some(tokio::spawn(async move {
                        match process::inspect(&settings, url.clone(), Some(&tx)).await {
                            Ok(m) => {
                                let thumb = m.thumb.clone();
                                let _ = tx.try_send(Event::Media(Box::new(m)));
                                let path = process::thumbnail(cache, thumb).await;
                                let _ = tx.try_send(Event::Image(url, path));
                            }
                            Err(e) => {
                                let _ = tx.try_send(Event::Error(format!("{e:#}")));
                            }
                        }
                    }));
                }
            }
            Request::Settings(s) => {
                let mut s = *s;
                s.limit = s.limit.clamp(1, 8);
                let changed = self.settings.binaries != s.binaries
                    || self.settings.ytdlp_path != s.ytdlp_path
                    || self.settings.ffmpeg_path != s.ffmpeg_path
                    || self.settings.ffprobe_path != s.ffprobe_path;
                self.settings = s;
                self.events.set_settings(self.settings.clone());
                if let Err(e) = self.store.settings(&self.settings) {
                    self.error(e)
                }
                if changed {
                    self.check()
                }
            }
            Request::CheckYtdlpUpdate => {
                let settings = self.settings.clone();
                let tx = self.events.clone();
                tokio::spawn(async move {
                    let ev = match process::check_ytdlp_update(&settings).await {
                        Ok(message) => Event::Maintenance { ok: true, message },
                        Err(e) => Event::Maintenance {
                            ok: false,
                            message: format!("{e:#}"),
                        },
                    };
                    let _ = tx.try_send(ev);
                });
            }
            Request::UpdateYtdlp => {
                if !self.running.is_empty() {
                    let _ = self.events.try_send(Event::Maintenance {
                        ok: false,
                        message: "Wait for active downloads to finish before updating yt-dlp."
                            .into(),
                    });
                    return;
                }
                let settings = self.settings.clone();
                let tx = self.events.clone();
                tokio::spawn(async move {
                    let ev = match process::update_ytdlp(&settings).await {
                        Ok(message) => {
                            let diag = process::tool_diagnostics(&settings).await;
                            let _ = tx.try_send(Event::Versions(diag.summary.clone()));
                            let _ = tx.try_send(Event::Tools(diag));
                            Event::Maintenance { ok: true, message }
                        }
                        Err(e) => Event::Maintenance {
                            ok: false,
                            message: format!("{e:#}"),
                        },
                    };
                    let _ = tx.try_send(ev);
                });
            }
            Request::ClearThumbnailCache => {
                let cache = self.cache.clone();
                let tx = self.events.clone();
                tokio::spawn(async move {
                    let mut removed = 0usize;
                    let mut bytes = 0u64;
                    if let Ok(mut entries) = tokio::fs::read_dir(&cache).await {
                        while let Ok(Some(entry)) = entries.next_entry().await {
                            let path = entry.path();
                            if let Ok(meta) = entry.metadata().await
                                && meta.is_file()
                                && tokio::fs::remove_file(&path).await.is_ok()
                            {
                                removed += 1;
                                bytes += meta.len();
                            }
                        }
                    }
                    let message = if removed == 0 {
                        "Thumbnail cache is already empty.".into()
                    } else {
                        format!(
                            "Cleared {removed} cached thumbnail(s) ({:.1} MiB freed).",
                            bytes as f64 / 1_048_576.0
                        )
                    };
                    let _ = tx.try_send(Event::Maintenance { ok: true, message });
                });
            }
            Request::Add(mut j) => {
                *next += 1;
                j.id = *next;
                j.state = State::Queued;
                if j.meta.created_at.is_none() {
                    j.meta.created_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs() as i64);
                }
                let original = j.name.clone();
                let mut suffix = 1;
                while self
                    .jobs
                    .iter()
                    .any(|x| x.name == j.name && x.folder == j.folder)
                    || j.folder.join(format!("{}.{}", j.name, j.output)).exists()
                {
                    suffix += 1;
                    j.name = filename(&format!("({suffix}) {original}"));
                }
                self.jobs.insert(0, *j);
                self.mark_enqueued(*next);
                self.publish(*next)
            }
            Request::SetPriorities(ids, priority) => {
                let mut changed = Vec::new();
                for id in ids {
                    let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
                        continue;
                    };
                    if job.missing()
                        || !matches!(
                            job.state,
                            State::Queued
                                | State::Downloading
                                | State::Processing
                                | State::Paused
                                | State::Interrupted
                                | State::Failed
                                | State::Cancelled
                        )
                    {
                        continue;
                    }
                    if job.priority != priority {
                        job.priority = priority;
                        let is_active = job.state.running();
                        let name = job.name.clone();
                        changed.push((id, is_active, name));
                    }
                }
                for (id, is_active, name) in changed {
                    self.publish(id);
                    if is_active {
                        let _ = self.events.try_send(Event::Terminal(TerminalChunk {
                            session_id: id,
                            title: name,
                            pid: None,
                            stream: TerminalStream::App,
                            level: TerminalLevel::Info,
                            replace_last: false,
                            line: format!(
                                "[ClipX] Priority updated to {priority:?}. Active yt-dlp process was preserved without restarting; changes apply to scheduling and subsequent retries/phases."
                            ),
                        }));
                    }
                }
            }
            Request::MoveQueue(id, _) | Request::StartNow(id) => {
                let waiting = self
                    .jobs
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, j)| j.state == State::Queued && !self.running.contains_key(&j.id))
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                let Some(from) = waiting.iter().position(|&index| self.jobs[index].id == id) else {
                    return;
                };
                let to = match req {
                    Request::StartNow(_) => 0,
                    Request::MoveQueue(_, delta) if delta < 0 => from.saturating_sub(1),
                    _ => (from + 1).min(waiting.len() - 1),
                };
                if from == to {
                    return;
                }
                let mut swaps = waiting[from.min(to)..=from.max(to)]
                    .windows(2)
                    .map(|pair| (pair[0], pair[1]))
                    .collect::<Vec<_>>();
                if from > to {
                    swaps.reverse();
                }
                for &(a, b) in &swaps {
                    self.jobs.swap(a, b);
                }
                if let Err(e) = self.store.save_order(&self.jobs) {
                    for &(a, b) in swaps.iter().rev() {
                        self.jobs.swap(a, b);
                    }
                    self.error(e);
                    return;
                }
                let order = self.jobs.iter().map(|j| j.id).collect();
                // Rebuild wait_order to mirror the explicit queue reorder.
                self.wait_order.clear();
                self.wait_skips.clear();
                let reordered_ids: Vec<i64> = self
                    .jobs
                    .iter()
                    .rev()
                    .filter(|j| j.state == State::Queued && !self.running.contains_key(&j.id))
                    .map(|j| j.id)
                    .collect();
                for qid in reordered_ids {
                    self.mark_enqueued(qid);
                }
                let _ = self.events.try_send(Event::Reordered(order));
            }
            Request::RemoveMissing(id) | Request::RemoveQueued(id) => {
                if self.jobs.iter().any(|j| {
                    j.id == id
                        && match req {
                            Request::RemoveQueued(_) => j.state == State::Queued,
                            _ => j.missing(),
                        }
                }) {
                    if let Some(h) = self.running.remove(&id) {
                        h.abort();
                    }
                    self.clear_wait_tracking(id);
                    if let Err(e) = self.store.remove(id) {
                        self.error(e);
                        return;
                    }
                    self.jobs.retain(|j| j.id != id);
                    let _ = self.events.try_send(Event::Removed(id));
                }
            }
            Request::DeleteFile(id) => {
                let Some(index) = self.jobs.iter().position(|j| j.id == id) else {
                    return;
                };
                if self.jobs[index].missing() || self.jobs[index].state == State::Queued {
                    return;
                }
                if let Some(h) = self.running.remove(&id) {
                    h.abort();
                }
                let targets: Vec<PathBuf> =
                    if self.jobs[index].playlist && !self.jobs[index].playlist_files.is_empty() {
                        self.jobs[index]
                            .playlist_files
                            .iter()
                            .map(|item| item.file.clone())
                            .collect()
                    } else {
                        vec![self.jobs[index].file.clone()]
                    };
                for file in targets {
                    if !file.as_os_str().is_empty() && file.exists() {
                        let res = tokio::task::spawn_blocking(move || {
                            clipx_platform::move_to_trash(&file)
                        })
                        .await;
                        match res {
                            Ok(Ok(())) => {}
                            Ok(Err(e)) => {
                                self.error(format!("Could not delete file: {e}"));
                                return;
                            }
                            Err(e) => {
                                self.error(format!("Could not delete file: {e}"));
                                return;
                            }
                        }
                    }
                }
                if let Err(e) = self.store.remove(id) {
                    self.error(e);
                    return;
                }
                self.jobs.remove(index);
                let _ = self.events.try_send(Event::Removed(id));
            }
            Request::FetchEntryThumb {
                url,
                index,
                thumb_url,
            } => {
                let cache = self.cache.clone();
                let tx = self.events.clone();
                let sem = self.thumb_sem.clone();
                tokio::spawn(async move {
                    let Ok(_permit) = sem.acquire_owned().await else {
                        return;
                    };
                    let path = process::thumbnail(cache, thumb_url).await;
                    let _ = tx.try_send(Event::EntryImage { url, index, path });
                });
            }
            Request::SetThumbnail(url, path) => {
                if path.as_os_str().is_empty() {
                    return;
                }
                let target = normalize_url(&url);
                let ids: Vec<i64> = self
                    .jobs
                    .iter_mut()
                    .filter(|j| {
                        j.thumbnail.as_os_str().is_empty() && normalize_url(&j.url) == target
                    })
                    .map(|j| {
                        j.thumbnail = path.clone();
                        j.id
                    })
                    .collect();
                for id in ids {
                    self.publish(id);
                }
            }
            Request::CancelRetry(id) => {
                self.cancel_retry_timer(id);
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
                    job.retry_in_secs = None;
                    self.publish(id);
                }
            }
            Request::PauseAll => {
                let ids: Vec<i64> = self
                    .jobs
                    .iter()
                    .filter(|j| {
                        matches!(
                            j.state,
                            State::Queued | State::Downloading | State::Processing
                        )
                    })
                    .map(|j| j.id)
                    .collect();
                for id in ids {
                    self.cancel_retry_timer(id);
                    if let Some(h) = self.running.remove(&id) {
                        h.abort();
                    }
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id)
                        && j.state.transition(State::Paused)
                    {
                        j.retry_in_secs = None;
                        self.clear_wait_tracking(id);
                        self.publish(id);
                    }
                }
            }
            Request::ResumeAll => {
                let ids: Vec<i64> = self
                    .jobs
                    .iter()
                    .filter(|j| matches!(j.state, State::Paused | State::Interrupted))
                    .map(|j| j.id)
                    .collect();
                for id in ids {
                    self.cancel_retry_timer(id);
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id)
                        && j.state.transition(State::Queued)
                    {
                        j.error.clear();
                        j.retry_in_secs = None;
                        self.mark_enqueued(id);
                        self.publish(id);
                    }
                }
            }
            Request::RetryFailed => {
                let ids: Vec<i64> = self
                    .jobs
                    .iter()
                    .filter(|j| matches!(j.state, State::Failed | State::Cancelled))
                    .map(|j| j.id)
                    .collect();
                for id in ids {
                    self.cancel_retry_timer(id);
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id)
                        && j.state.transition(State::Queued)
                    {
                        j.error.clear();
                        j.retry_count = 0;
                        j.retry_in_secs = None;
                        self.mark_enqueued(id);
                        self.publish(id);
                    }
                }
            }
            Request::ClearCompleted => {
                let ids: Vec<i64> = self
                    .jobs
                    .iter()
                    .filter(|j| j.state == State::Completed && !j.missing())
                    .map(|j| j.id)
                    .collect();
                for id in ids {
                    if self.store.remove(id).is_ok() {
                        self.jobs.retain(|j| j.id != id);
                        let _ = self.events.try_send(Event::Removed(id));
                    }
                }
            }
            Request::ClearHistory => {
                let ids: Vec<i64> = self
                    .jobs
                    .iter_mut()
                    .filter(|j| {
                        matches!(j.state, State::Completed | State::Failed | State::Cancelled)
                            && !j.history_hidden
                    })
                    .map(|j| {
                        j.history_hidden = true;
                        j.id
                    })
                    .collect();
                for id in ids {
                    self.publish(id);
                }
            }
            Request::RemoveFromHistory(id) => {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id)
                    && !job.history_hidden
                {
                    job.history_hidden = true;
                    self.publish(id);
                }
            }
            Request::SetFavorite(id, fav) => {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
                    let next = fav && job.can_favorite();
                    if job.favorite != next || (!fav && job.favorite) {
                        job.favorite = if fav { next } else { false };
                        self.publish(id);
                    }
                }
            }
            Request::Pause(id)
            | Request::Cancel(id)
            | Request::Remove(id)
            | Request::Resume(id)
            | Request::Rename(id, _) => {
                self.cancel_retry_timer(id);
                let Some(index) = self.jobs.iter().position(|j| j.id == id) else {
                    return;
                };
                if matches!(
                    req,
                    Request::Pause(_) | Request::Cancel(_) | Request::Remove(_)
                ) && let Some(h) = self.running.remove(&id)
                {
                    h.abort();
                }
                let job = &mut self.jobs[index];
                match req {
                    Request::Remove(_) => {
                        if let Err(e) = self.store.remove(id) {
                            self.error(e);
                            return;
                        }
                        self.jobs.remove(index);
                        self.clear_wait_tracking(id);
                        let _ = self.events.try_send(Event::Removed(id));
                        return;
                    }
                    Request::Pause(_) => {
                        if !job.state.transition(State::Paused) {
                            return;
                        }
                        self.clear_wait_tracking(id);
                    }
                    Request::Cancel(_) => {
                        if !job.state.transition(State::Cancelled) {
                            return;
                        }
                        self.clear_wait_tracking(id);
                    }
                    Request::Resume(_) => {
                        if !job.state.transition(State::Queued) {
                            return;
                        }
                        job.error.clear();
                        self.mark_enqueued(id);
                    }
                    Request::Rename(_, raw_name) => {
                        if job.missing() {
                            return;
                        }
                        if job.state.running() {
                            self.error(clipx_core::i18n::t("err-rename-active"));
                            return;
                        }
                        let trimmed = raw_name.trim();
                        let name = filename(trimmed);
                        if trimmed.is_empty()
                            || name.is_empty()
                            || trimmed.contains('/')
                            || trimmed.contains('\\')
                            || trimmed.contains('\0')
                        {
                            self.error(clipx_core::i18n::t("err-rename-invalid"));
                            return;
                        }
                        if job.playlist {
                            let is_root_dir = job.folder == self.settings.folder
                                || job.folder == clipx_platform::directories().1
                                || job.folder.file_name().is_some_and(|n| n == "Playlists");
                            if !is_root_dir
                                && !job.folder.as_os_str().is_empty()
                                && job.folder.exists()
                                && let Some(parent) = job.folder.parent()
                            {
                                let new_folder = parent.join(&name);
                                if new_folder != job.folder {
                                    if new_folder.exists() {
                                        self.error(clipx_core::i18n::t("err-rename-exists"));
                                        return;
                                    }
                                    if let Err(e) =
                                        tokio::fs::rename(&job.folder, &new_folder).await
                                    {
                                        self.error(clipx_core::i18n::t_args(
                                            "err-rename-failed",
                                            &[("reason", e.to_string().into())],
                                        ));
                                        return;
                                    }
                                    let old_folder = job.folder.clone();
                                    job.folder = new_folder.clone();
                                    if let Ok(rel) = job.file.strip_prefix(&old_folder) {
                                        job.file = new_folder.join(rel);
                                    }
                                    for item in &mut job.playlist_files {
                                        if let Ok(rel) = item.file.strip_prefix(&old_folder) {
                                            item.file = new_folder.join(rel);
                                        }
                                    }
                                }
                            }
                        } else if !job.file.as_os_str().is_empty() && job.file.exists() {
                            let new_name = match job.file.extension().and_then(|e| e.to_str()) {
                                Some(ext) if !ext.is_empty() => format!("{name}.{ext}"),
                                _ => name.clone(),
                            };
                            let new_file = job.file.with_file_name(new_name);
                            if new_file != job.file {
                                if new_file.exists() {
                                    self.error(clipx_core::i18n::t("err-rename-exists"));
                                    return;
                                }
                                if let Err(e) = tokio::fs::rename(&job.file, &new_file).await {
                                    self.error(clipx_core::i18n::t_args(
                                        "err-rename-failed",
                                        &[("reason", e.to_string().into())],
                                    ));
                                    return;
                                }
                                job.file = new_file;
                            }
                        }
                        job.name = name;
                    }
                    _ => return,
                }
                self.publish(id)
            }
        }
    }
    async fn run(mut self, requests: Receiver<Request>) {
        let (tracking, changes) = monitor::start(&self.jobs);
        let mut tasks = JoinSet::new();
        let (signals, updates) = async_channel::unbounded();
        let mut posters = JoinSet::new();
        let mut probes = JoinSet::new();
        self.check();
        let mut next = self.jobs.iter().map(|j| j.id).max().unwrap_or_default();
        loop {
            while self.running.len() < self.settings.limit.max(1) {
                let Some(id) = self.pick_next_pending_id() else {
                    break;
                };
                let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
                    continue;
                };
                // Immediately mark the job Processing once a worker claims it so it
                // never appears Pending/Queued while yt-dlp is initializing or probing.
                if job.state.transition(State::Processing) {
                    self.publish(id);
                }
                let Some(j) = self.jobs.iter().find(|j| j.id == id) else {
                    continue;
                };
                let mut job = j.clone();
                let refresh_meta = self.pending_refresh.remove(&id);
                let signals = signals.clone();
                let settings = self.settings.clone();
                self.running.insert(
                    id,
                    tasks.spawn(async move {
                        let task = tokio::task::id();
                        if refresh_meta {
                            let _ = signals.try_send((
                                task,
                                Event::Terminal(TerminalChunk {
                                    session_id: id,
                                    title: job.name.clone(),
                                    pid: None,
                                    stream: TerminalStream::App,
                                    level: TerminalLevel::Info,
                                    replace_last: false,
                                    line: "[ClipX] Refreshing media metadata after HTTP 403 before retrying...".into(),
                                }),
                            ));
                            let lookup = if job.restricted {
                                process::inspect_restricted(&settings, job.url.clone()).await
                            } else {
                                process::inspect(&settings, job.url.clone(), None).await
                            };
                            if let Ok(fresh) = lookup {
                                // Preserve exact requested audio/video mode and height; never silently downgrade.
                                let matched = fresh.formats.iter().find(|f| {
                                    f.audio == job.format.audio
                                        && f.height == job.format.height
                                        && f.ext == job.format.ext
                                }).or_else(|| {
                                    fresh.formats.iter().find(|f| {
                                        f.audio == job.format.audio
                                            && f.height == job.format.height
                                    })
                                });
                                if let Some(fmt) = matched {
                                    job.format = fmt.clone();
                                } else {
                                    anyhow::bail!(
                                        "Requested quality ({}) is no longer available after metadata refresh",
                                        job.format.quality
                                    );
                                }
                            }
                        }
                        process::transfer(&settings, &job, |event| {
                            let _ = signals.try_send((task, event));
                        })
                        .await
                    }),
                );
            }
            tokio::select! {
                biased;
                Ok((task,event))=updates.recv()=>self.signal(task,event),
                Some(joined)=tasks.join_next_with_id(),if !tasks.is_empty()=>{
                    let (task,result)=match joined{
                        Ok(pair)=>pair,
                        Err(e)=>(e.id(),Err(anyhow::anyhow!("Download task stopped: {e}"))),
                    };
                    let id=self.active_id(task);
                    self.complete(task,result);
                    tracking.send_replace(monitor::targets(&self.jobs));
                    if let Some(id)=id && let Some(j)=self.jobs.iter().find(|j|j.id==id)
                        && j.state==State::Completed {
                        if !j.playlist {
                            let settings = self.settings.clone();
                            let path = j.file.clone();
                            let existing_meta = j.meta.clone();
                            let is_audio = j.media_kind() == MediaKind::Audio;
                            probes.spawn(async move {
                                (id, process::probe_file(&settings, &path, &existing_meta, is_audio).await)
                            });
                        }
                        if !j.format.audio && j.thumbnail.as_os_str().is_empty() {
                            let settings = self.settings.clone();
                            let cache = self.cache.clone();
                            let path = j.file.clone();
                            posters.spawn(async move {
                                (id, process::poster(&settings, &path, &cache).await)
                            });
                        }
                    }
                }
                Some(result)=probes.join_next(),if !probes.is_empty()=>{
                    if let Ok((id, meta))=result && let Some(job)=self.jobs.iter_mut().find(|j|j.id==id){
                        job.meta = meta;
                        self.publish(id);
                    }
                }
                Some(result)=posters.join_next(),if !posters.is_empty()=>{
                    if let Ok((id,Some(path)))=result && let Some(job)=self.jobs.iter_mut().find(|j|j.id==id){
                        job.thumbnail=path;self.publish(id);
                    }
                }
                Ok((target, status)) = changes.recv() => {
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == target.id)
                        && target.matches(job) && (job.availability != status.availability || job.unavailable_tracks != status.tracks) {
                        let mut updated = job.clone();
                        updated.availability = status.availability;
                        updated.unavailable_tracks = status.tracks;
                        match self.store.save(&updated) {
                            Ok(()) => {
                                *job = updated;
                                let _ = self.events.try_send(Event::Job(Box::new(job.clone())));
                            }
                            Err(e) => self.error(e),
                        }
                    }
                }
                request = requests.recv() => match request {
                    Ok(Request::Quit) | Err(_) => break,
                    Ok(Request::Command(command, reply)) => {
                        let removes = matches!(command, Command::RemoveMedia(..));
                        let result = self.execute(command, &mut next).await;
                        if removes { tracking.send_replace(monitor::targets(&self.jobs)); }
                        let _ = reply.try_send(result);
                    }
                    Ok(request) => {
                        let refresh = matches!(request, Request::Remove(_) | Request::RemoveMissing(_) | Request::RemoveQueued(_) | Request::ClearCompleted | Request::DeleteFile(_) | Request::Rename(..));
                        self.handle(request, &mut next).await;
                        if refresh { tracking.send_replace(monitor::targets(&self.jobs)); }
                    },
                }
            }
        }
        if let Some(h) = self.lookup {
            h.abort();
            let _ = h.await;
        }
        tasks.shutdown().await;
        posters.shutdown().await;
        probes.shutdown().await;
        for job in &mut self.jobs {
            if job.state.running() {
                job.state.transition(State::Interrupted);
                if let Err(e) = self.store.save(job) {
                    tracing::error!(%e)
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn web_only() {
        assert!(valid("https://example.org/video"));
        assert!(!valid("file:///tmp/private"));
        assert!(!valid("--exec"))
    }
    #[tokio::test]
    async fn stale_attempt_events_and_panics_release_slots() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-events-{}", std::process::id()));
        let (store, mut settings, _) = Store::open(root.clone(), root.clone())?;
        settings.notifications = false;
        let events = EventBus::default();
        let rx = events.subscribe();
        let (retry_tx, _retry_rx) = async_channel::unbounded();
        let mut worker = Worker {
            store,
            settings,
            cache: root.clone(),
            jobs: vec![Job {
                id: 1,
                state: State::Queued,
                ..Default::default()
            }],
            events,
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx,
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
            pending_refresh: std::collections::HashSet::new(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        let mut tasks = JoinSet::new();
        let old = tasks.spawn(async { std::future::pending::<Result<PathBuf>>().await });
        let old_id = old.id();
        old.abort();
        let _ = tasks.join_next_with_id().await;
        let current = tasks.spawn(async { std::future::pending::<Result<PathBuf>>().await });
        let current_id = current.id();
        worker.running.insert(1, current);
        worker.signal(old_id, Event::Processing(1));
        worker.complete(old_id, Err(anyhow::anyhow!("stale")));
        assert_eq!(worker.jobs[0].state, State::Queued);
        assert_eq!(worker.running.len(), 1);
        worker.signal(current_id, Event::Progress(1, Progress::default()));
        assert_eq!(worker.jobs[0].state, State::Queued);
        worker.signal(
            current_id,
            Event::Progress(
                1,
                Progress {
                    fraction: 0.1,
                    ..Default::default()
                },
            ),
        );
        assert_eq!(worker.jobs[0].state, State::Downloading);
        worker.signal(current_id, Event::Processing(1));
        let file = root.join("completed.mp4");
        std::fs::write(&file, b"media")?;
        worker.complete(current_id, Ok(file));
        worker.complete(current_id, Err(anyhow::anyhow!("duplicate")));
        worker.signal(current_id, Event::Progress(1, Progress::default()));
        assert_eq!(worker.jobs[0].state, State::Completed);
        assert!(worker.running.is_empty());
        let terminal_count = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|e| matches!(e,Event::Job(j) if j.state==State::Completed))
            .count();
        assert_eq!(terminal_count, 1);
        worker.jobs.push(Job {
            id: 2,
            state: State::Downloading,
            ..Default::default()
        });
        let mut panics = JoinSet::<Result<PathBuf>>::new();
        let task = panics.spawn(async { panic!("simulated task panic") });
        worker.running.insert(2, task);
        let err = panics.join_next_with_id().await.unwrap().unwrap_err();
        worker.complete(
            err.id(),
            Err(anyhow::anyhow!("Download task stopped: {err}")),
        );
        assert_eq!(worker.jobs[1].state, State::Failed);
        assert!(worker.running.is_empty());
        tasks.shutdown().await;
        drop(worker);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[tokio::test]
    async fn rename_updates_files_and_playlist_folders_safely() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let (store, settings, _) = Store::open(root.clone(), root.clone())?;
        let single_file = root.join("old-video.mp4");
        let existing_conflict = root.join("taken.mp4");
        std::fs::write(&single_file, b"video")?;
        std::fs::write(&existing_conflict, b"other")?;

        let pl_dir = root.join("Old Playlist");
        std::fs::create_dir_all(&pl_dir)?;
        let track1 = pl_dir.join("001 - Track One.mp3");
        std::fs::write(&track1, b"audio")?;

        let events = EventBus::default();
        let _rx = events.subscribe();
        let (retry_tx, _retry_rx) = async_channel::unbounded();
        let mut worker = Worker {
            store,
            settings,
            cache: root.clone(),
            jobs: vec![
                Job {
                    id: 1,
                    name: "old-video".into(),
                    folder: root.clone(),
                    file: single_file.clone(),
                    state: State::Completed,
                    ..Default::default()
                },
                Job {
                    id: 2,
                    name: "Old Playlist".into(),
                    folder: pl_dir.clone(),
                    file: track1.clone(),
                    playlist: true,
                    state: State::Completed,
                    playlist_files: vec![PlaylistDownloadedItem {
                        index: 1,
                        title: "Track One".into(),
                        duration: 120,
                        file: track1.clone(),
                        audio: true,
                    }],
                    ..Default::default()
                },
            ],
            events,
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx,
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
            pending_refresh: std::collections::HashSet::new(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        let mut next = 2;

        // Conflict must NOT overwrite existing file or change job name.
        worker
            .handle(Request::Rename(1, "taken".into()), &mut next)
            .await;
        assert_eq!(worker.jobs[0].name, "old-video");
        assert!(single_file.exists());
        assert_eq!(std::fs::read(&existing_conflict)?, b"other");

        // Invalid path separator must be rejected.
        worker
            .handle(Request::Rename(1, "bad/name".into()), &mut next)
            .await;
        assert_eq!(worker.jobs[0].name, "old-video");

        // Valid single rename preserves extension.
        worker
            .handle(Request::Rename(1, "new-video".into()), &mut next)
            .await;
        assert_eq!(worker.jobs[0].name, "new-video");
        assert_eq!(worker.jobs[0].file, root.join("new-video.mp4"));
        assert!(root.join("new-video.mp4").exists());
        assert!(!single_file.exists());

        // Playlist rename moves folder and updates folder, file, and playlist_files paths.
        worker
            .handle(Request::Rename(2, "New Playlist".into()), &mut next)
            .await;
        let new_pl_dir = root.join("New Playlist");
        assert_eq!(worker.jobs[1].name, "New Playlist");
        assert_eq!(worker.jobs[1].folder, new_pl_dir);
        assert_eq!(worker.jobs[1].file, new_pl_dir.join("001 - Track One.mp3"));
        assert_eq!(
            worker.jobs[1].playlist_files[0].file,
            new_pl_dir.join("001 - Track One.mp3")
        );
        assert!(new_pl_dir.join("001 - Track One.mp3").exists());
        assert!(!pl_dir.exists());

        // Removing from history must keep both the library entry and the file on disk intact.
        worker
            .handle(Request::RemoveFromHistory(1), &mut next)
            .await;
        assert!(worker.jobs[0].history_hidden);
        assert!(worker.jobs[0].file.exists());
        assert_eq!(worker.jobs.len(), 2);

        drop(worker);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[tokio::test]
    #[ignore = "requires access to the Creative Commons Elephants Dream item on Internet Archive"]
    async fn archive_media() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-archive-{}", std::process::id()));
        let settings = Settings::default();
        let media = process::inspect(
            &settings,
            "https://archive.org/details/ElephantsDream".into(),
            None,
        )
        .await?;
        let format = media
            .formats
            .iter()
            .find(|f| !f.audio && f.height == 240)
            .expect("240p source")
            .clone();
        let job = Job {
            folder: root.clone(),
            url: media.url,
            name: "Elephants Dream".into(),
            output: format.ext.clone(),
            playlist: media.playlist,
            format,
            ..Default::default()
        };
        let (tx, _rx) = async_channel::unbounded();
        let path = process::download(&settings.binaries, &job, &tx).await?;
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_streams"])
            .arg(path)
            .output()?;
        assert!(
            probe.status.success()
                && String::from_utf8_lossy(&probe.stdout).contains("codec_type=video")
        );
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn scheduler_respects_capacity_and_priority_across_restart() -> Result<()> {
        use std::{os::unix::fs::PermissionsExt, time::Duration};
        for limit in [1, 2, 3] {
            let root = std::env::temp_dir()
                .join(format!("clipx-scheduler-{}-{limit}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let (store, mut settings, _) = Store::open(root.clone(), root.clone())?;
            settings.limit = limit;
            settings.notifications = false;
            settings.binaries = root.clone();
            let exe = root.join("yt-dlp");
            std::fs::write(
                &exe,
                r#"#!/bin/sh
while [ "$#" -gt 0 ]; do
  case "$1" in
    -P) shift; dir="$1" ;;
    --) shift; url="$1"; break ;;
  esac
  shift
done
[ -n "$dir" ] || exit 0
echo 'CX:{"downloaded_bytes":0,"total_bytes":100,"speed":0}'
echo 'CX:{"downloaded_bytes":20,"total_bytes":100,"speed":10}'
while [ ! -f "$dir/../release" ]; do sleep .02; done
case "$url" in */fail) echo 'ERROR: fixture failed' >&2; exit 1;; esac
out="$dir/${dir##*/}.mp4"
echo data > "$out"
printf 'FILE:"%s"\n' "$out"
"#,
            )?;
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755))?;
            let (tx, requests) = async_channel::unbounded();
            let events = EventBus::default();
            let rx = events.subscribe();
            let mut worker = Worker {
                store,
                settings,
                cache: root.join("cache"),
                jobs: vec![],
                events,
                running: HashMap::new(),
                retry_timers: HashMap::new(),
                retry_tx: tx.clone(),
                lookup: None,
                batch_lookups: HashMap::new(),
                thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
                pending_refresh: Default::default(),
                wait_order: HashMap::new(),
                wait_skips: HashMap::new(),
                enqueue_seq: 0,
            };
            let mut next = 0;
            for id in 1..=5 {
                worker
                    .handle(
                        Request::Add(Box::new(Job {
                            name: format!("job-{id}"),
                            folder: root.clone(),
                            output: "mp4".into(),
                            url: format!(
                                "https://example.org/{}",
                                if id == 5 { "fail" } else { "ok" }
                            ),
                            state: State::Downloading,
                            ..Default::default()
                        })),
                        &mut next,
                    )
                    .await;
            }
            worker.handle(Request::MoveQueue(3, -1), &mut next).await;
            worker.handle(Request::MoveQueue(1, 1), &mut next).await;
            worker.handle(Request::StartNow(5), &mut next).await;
            let expected = [5, 3, 1, 2, 4];
            let (store, _, jobs) = Store::open(root.clone(), root.clone())?;
            assert_eq!(
                queued_jobs(&jobs)
                    .into_iter()
                    .map(|j| j.id)
                    .collect::<Vec<_>>(),
                expected
            );
            worker.store = store;
            worker.jobs = jobs;
            let task = tokio::spawn(worker.run(requests));
            let mut states = HashMap::new();
            let mut started = Vec::new();
            let mut released = false;
            tokio::time::timeout(Duration::from_secs(12), async {
                while let Ok(event) = rx.recv().await {
                    if let Event::Job(job) = event {
                        let old = states.insert(job.id, job.state);
                        if job.state.running() && !old.is_some_and(State::running) {
                            assert_eq!(old, Some(State::Queued));
                            started.push(job.id);
                        }
                        let active = states.values().filter(|s| s.running()).count();
                        assert!(active <= limit);
                        if !released && active == limit {
                            assert!(
                                expected[limit..]
                                    .iter()
                                    .all(|id| states[id] == State::Queued)
                            );
                            tx.send(Request::Pause(5)).await.unwrap();
                            released = true;
                        }
                        if job.id == 5 && job.state == State::Paused {
                            std::fs::write(root.join("release"), b"").unwrap();
                        }
                        if states.values().filter(|s| **s == State::Completed).count() == 4 {
                            break;
                        }
                    }
                }
            })
            .await?;
            assert_eq!(
                started[..limit]
                    .iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>(),
                expected[..limit].iter().copied().collect()
            );
            if limit == 1 {
                assert_eq!(started, expected);
            }
            assert_eq!(states[&5], State::Paused);
            tx.send(Request::Quit).await?;
            task.await?;
            let (store, _, jobs) = Store::open(root.clone(), root.clone())?;
            assert!(jobs.iter().all(|j| states[&j.id] == j.state));
            drop(store);
            std::fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires the local server from scripts/smoke.sh"]
    async fn local_media_queue() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-queue-{}", std::process::id()));
        let (store, mut settings, _) = Store::open(root.clone(), root.join("output"))?;
        settings.limit = 2;
        settings.notifications = false;
        let media =
            process::inspect(&settings, "http://127.0.0.1:18372/slow.mp4".into(), None).await?;
        let (tx, requests) = async_channel::unbounded();
        let events = EventBus::default();
        let rx = events.subscribe();
        let worker = tokio::spawn(
            Worker {
                store,
                settings: settings.clone(),
                cache: root.join("cache"),
                jobs: vec![],
                events,
                running: HashMap::new(),
                retry_timers: HashMap::new(),
                retry_tx: tx.clone(),
                lookup: None,
                batch_lookups: HashMap::new(),
                thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
                pending_refresh: std::collections::HashSet::new(),
                wait_order: HashMap::new(),
                wait_skips: HashMap::new(),
                enqueue_seq: 0,
            }
            .run(requests),
        );
        let format = media.formats.iter().find(|f| !f.audio).unwrap().clone();
        for i in 0..4 {
            tx.send(Request::Add(Box::new(Job {
                url: if i == 3 {
                    "http://127.0.0.1:18372/missing.mp4".into()
                } else {
                    media.url.clone()
                },
                name: format!("sample-{i}"),
                folder: settings.folder.clone(),
                format: format.clone(),
                output: "mp4".into(),
                ..Default::default()
            })))
            .await?;
        }
        let mut states = HashMap::new();
        let mut max_active = 0;
        let mut queued = false;
        let mut cancelled = false;
        tokio::time::timeout(std::time::Duration::from_secs(70), async {
            loop {
                match rx.recv().await.unwrap() {
                    Event::Job(j) => {
                        states.insert(j.id, j.state);
                        max_active =
                            max_active.max(states.values().filter(|s| s.running()).count());
                        queued |= states.get(&3) == Some(&State::Queued)
                            && states.values().filter(|s| s.running()).count() == 2;
                    }
                    Event::Progress(1, p) if p.fraction > 0.05 && !cancelled => {
                        cancelled = true;
                        tx.send(Request::Cancel(1)).await.unwrap();
                    }
                    _ => (),
                }
                if [
                    State::Cancelled,
                    State::Completed,
                    State::Completed,
                    State::Failed,
                ]
                .iter()
                .enumerate()
                .all(|(i, s)| states.get(&((i + 1) as i64)) == Some(s))
                {
                    break;
                }
            }
        })
        .await?;
        assert!(queued && cancelled);
        assert_eq!(max_active, 2);
        tx.send(Request::Quit).await?;
        worker.await?;
        let (store, _, jobs) = Store::open(root.clone(), settings.folder)?;
        for j in jobs {
            assert_eq!(states[&j.id], j.state);
            if j.state == State::Completed {
                assert!(j.file.is_file())
            }
        }
        drop(store);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[tokio::test]
    async fn priority_scheduler_orders_and_prevents_starvation() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-prio-starve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (store, settings, _) = Store::open(root.clone(), root.clone())?;
        let (tx, _rx_req) = async_channel::unbounded();
        let events = EventBus::default();
        let _rx = events.subscribe();
        let mut worker = Worker {
            store,
            settings,
            cache: root.clone(),
            jobs: vec![],
            events,
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx: tx,
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
            pending_refresh: std::collections::HashSet::new(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        let mut next = 0;
        for (name, priority) in [
            ("low-1", DownloadPriority::Low),
            ("normal-1", DownloadPriority::Normal),
            ("high-1", DownloadPriority::High),
            ("high-2", DownloadPriority::High),
            ("normal-2", DownloadPriority::Normal),
        ] {
            worker
                .handle(
                    Request::Add(Box::new(Job {
                        name: name.into(),
                        folder: root.clone(),
                        priority,
                        ..Default::default()
                    })),
                    &mut next,
                )
                .await;
        }
        // Dispatch order: High FIFO (3,4). After picking 3 and 4, low-1 (1) and normal-1 (2)
        // have each been bypassed twice (low-1 promoted to Normal, normal-1 still Normal with skips=2).
        let first = worker.pick_next_pending_id().unwrap();
        assert_eq!(first, 3);
        worker
            .jobs
            .iter_mut()
            .find(|j| j.id == first)
            .unwrap()
            .state = State::Processing;
        let second = worker.pick_next_pending_id().unwrap();
        assert_eq!(second, 4);
        worker
            .jobs
            .iter_mut()
            .find(|j| j.id == second)
            .unwrap()
            .state = State::Processing;
        for i in 6..=10 {
            worker
                .handle(
                    Request::Add(Box::new(Job {
                        name: format!("high-{i}"),
                        folder: root.clone(),
                        priority: DownloadPriority::High,
                        ..Default::default()
                    })),
                    &mut next,
                )
                .await;
        }
        let mut picked = Vec::new();
        while let Some(id) = worker.pick_next_pending_id() {
            worker.jobs.iter_mut().find(|j| j.id == id).unwrap().state = State::Processing;
            picked.push(id);
        }
        // Both normal-1 (2) and low-1 (1) must be picked BEFORE the very last high jobs finish.
        let low_pos = picked.iter().position(|&id| id == 1).unwrap();
        let normal_pos = picked.iter().position(|&id| id == 2).unwrap();
        assert!(
            normal_pos < 4,
            "normal job starved: picked order was {picked:?}"
        );
        assert!(low_pos < 6, "low job starved: picked order was {picked:?}");
        drop(worker);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[tokio::test]
    async fn set_priorities_updates_eligible_and_preserves_active_without_abort() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-set-prio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (store, settings, _) = Store::open(root.clone(), root.clone())?;
        let (tx, _rx_req) = async_channel::unbounded();
        let events = EventBus::default();
        let rx = events.subscribe();
        let mut worker = Worker {
            store,
            settings,
            cache: root.clone(),
            jobs: vec![
                Job {
                    id: 1,
                    name: "active".into(),
                    state: State::Downloading,
                    priority: DownloadPriority::Normal,
                    ..Default::default()
                },
                Job {
                    id: 2,
                    name: "pending".into(),
                    state: State::Queued,
                    priority: DownloadPriority::Normal,
                    ..Default::default()
                },
                Job {
                    id: 3,
                    name: "paused".into(),
                    state: State::Paused,
                    priority: DownloadPriority::Normal,
                    ..Default::default()
                },
                Job {
                    id: 4,
                    name: "done".into(),
                    state: State::Completed,
                    priority: DownloadPriority::Normal,
                    ..Default::default()
                },
                Job {
                    id: 5,
                    name: "missing".into(),
                    state: State::Failed,
                    availability: Availability::Deleted,
                    priority: DownloadPriority::Normal,
                    ..Default::default()
                },
            ],
            events,
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx: tx,
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
            pending_refresh: std::collections::HashSet::new(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        let mut tasks = JoinSet::new();
        let active_handle = tasks.spawn(async { std::future::pending::<Result<PathBuf>>().await });
        worker.running.insert(1, active_handle);
        let mut next = 5;
        worker
            .handle(
                Request::SetPriorities(vec![1, 2, 3, 4, 5], DownloadPriority::High),
                &mut next,
            )
            .await;
        assert_eq!(worker.jobs[0].priority, DownloadPriority::High);
        assert_eq!(worker.jobs[0].state, State::Downloading);
        assert!(worker.running.contains_key(&1));
        assert_eq!(worker.jobs[1].priority, DownloadPriority::High);
        assert_eq!(worker.jobs[2].priority, DownloadPriority::High);
        // Completed and deleted jobs must NOT change priority.
        assert_eq!(worker.jobs[3].priority, DownloadPriority::Normal);
        assert_eq!(worker.jobs[4].priority, DownloadPriority::Normal);
        let got_note = std::iter::from_fn(|| rx.try_recv().ok()).any(
            |ev| matches!(ev, Event::Terminal(chunk) if chunk.line.contains("without restarting")),
        );
        assert!(got_note);
        tasks.shutdown().await;
        drop(worker);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[tokio::test]
    #[ignore = "requires the local server from scripts/smoke.sh"]
    async fn local_media_playlist() -> Result<()> {
        let root = tempfile::tempdir()?;
        let settings = Settings::default();
        let media = process::inspect(
            &settings,
            "http://127.0.0.1:18372/playlist.html".into(),
            None,
        )
        .await?;
        assert!(media.playlist);
        assert_eq!(media.entries.len(), 2);
        for (selection, audio, expected) in [("", false, vec![1, 2]), ("2", true, vec![2])] {
            let format = media
                .formats
                .iter()
                .find(|f| f.audio == audio)
                .unwrap()
                .clone();
            let job = Job {
                id: if audio { 2 } else { 1 },
                url: media.url.clone(),
                name: "Local playlist".into(),
                folder: root.path().join(if audio { "audio" } else { "video" }),
                output: if audio { "mp3" } else { "mp4" }.into(),
                format,
                playlist: true,
                playlist_items: selection.into(),
                playlist_total: 2,
                ..Default::default()
            };
            let mut moved = Vec::new();
            process::transfer(&settings, &job, |event| {
                if let Event::PlaylistItemMoved { item, .. } = event {
                    moved.push(item);
                }
            })
            .await?;
            moved.sort_by_key(|item| item.index);
            assert_eq!(
                moved.iter().map(|item| item.index).collect::<Vec<_>>(),
                expected
            );
            for item in moved {
                assert!(item.file.is_file());
                let probe = std::process::Command::new("ffprobe")
                    .args(["-v", "error", "-show_streams"])
                    .arg(&item.file)
                    .output()?;
                assert!(probe.status.success());
                let info = String::from_utf8(probe.stdout)?;
                assert!(info.contains("codec_type=audio"));
                assert_eq!(info.contains("codec_type=video"), !audio);
            }
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires the local server from scripts/smoke.sh"]
    async fn local_media() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-media-{}", std::process::id()));
        let dir = PathBuf::new();
        let default_settings = Settings::default();
        let m = process::inspect(
            &default_settings,
            "http://127.0.0.1:18372/sample.mp4".into(),
            None,
        )
        .await?;
        let (tx, rx) = async_channel::unbounded();
        for audio in [false, true] {
            let f = m.formats.iter().find(|f| f.audio == audio).unwrap();
            let j = Job {
                folder: root.clone(),
                format: f.clone(),
                url: m.url.clone(),
                name: "test % file".into(),
                output: if audio { "mp3" } else { "mp4" }.into(),
                ..Default::default()
            };
            let path = process::download(&dir, &j, &tx).await?;
            assert_eq!(path.extension().unwrap(), j.output.as_str());
            if !audio {
                assert!(
                    process::poster(&default_settings, &path, &root)
                        .await
                        .is_some()
                );
            }
            let probe = std::process::Command::new("ffprobe")
                .args(["-v", "error", "-show_streams"])
                .arg(path)
                .output()?;
            assert!(probe.status.success());
            let data = String::from_utf8(probe.stdout)?;
            assert!(data.contains("codec_type=audio"));
            assert_eq!(data.contains("codec_type=video"), !audio);
            assert!(
                std::iter::from_fn(|| rx.try_recv().ok()).any(|e| matches!(e, Event::Progress(..)))
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            let tools = root.join("broken-tools");
            std::fs::create_dir_all(&tools)?;
            for bin in ["yt-dlp", "ffprobe"] {
                let output = std::process::Command::new("which").arg(bin).output()?;
                assert!(output.status.success());
                symlink(String::from_utf8(output.stdout)?.trim(), tools.join(bin))?;
            }
            let ffmpeg = tools.join("ffmpeg");
            std::fs::write(
                &ffmpeg,
                r#"#!/bin/sh
if [ "$1" = -version ]; then exec /usr/bin/ffmpeg "$@"; fi
echo 'Synthetic encoder failure' >&2
exit 12
"#,
            )?;
            std::fs::set_permissions(&ffmpeg, std::fs::Permissions::from_mode(0o755))?;
            let job = Job {
                url: m.url.clone(),
                folder: root.clone(),
                name: "failed conversion".into(),
                format: m.formats.iter().find(|f| f.audio).unwrap().clone(),
                output: "mp3".into(),
                ..Default::default()
            };
            let result = process::download(&tools, &job, &tx).await;
            assert!(result.is_err(), "A failed FFmpeg must not complete");
            assert!(!root.join("failed conversion.mp3").exists());
        }
        let dash = process::inspect(
            &default_settings,
            m.url.replace("sample.mp4", "stream.mpd"),
            None,
        )
        .await?;
        let split = Job {
            format: dash.formats.iter().find(|f| f.merge).unwrap().clone(),
            url: dash.url,
            folder: root.clone(),
            name: "joined".into(),
            output: "mp4".into(),
            ..Default::default()
        };
        let joined = process::download(&dir, &split, &tx).await?;
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_streams"])
            .arg(joined)
            .output()?;
        let info = String::from_utf8(probe.stdout)?;
        assert!(
            probe.status.success()
                && info.contains("codec_type=audio")
                && info.contains("codec_type=video")
        );
        let slow = Job {
            id: 11,
            folder: root.clone(),
            url: m.url.replace("sample.mp4", "slow.mp4"),
            format: m.formats.iter().find(|f| !f.audio).unwrap().clone(),
            name: "interrupted".into(),
            output: "mp4".into(),
            ..Default::default()
        };
        while rx.try_recv().is_ok() {}
        let sender = tx.clone();
        let pending = slow.clone();
        let active =
            tokio::spawn(
                async move { process::download(&PathBuf::new(), &pending, &sender).await },
            );
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            loop {
                if let Event::Progress(_, p) = rx.recv().await.unwrap()
                    && p.fraction > 0.05
                    && p.fraction < 0.9
                {
                    break;
                }
            }
        })
        .await?;
        active.abort();
        assert!(active.await.unwrap_err().is_cancelled());
        let resumed = process::download(&dir, &slow, &tx).await?;
        assert_eq!(
            std::fs::read(resumed)?,
            std::fs::read(root.join("test % file.mp4"))?
        );
        std::fs::remove_dir_all(root)?;
        Ok(())
    }

    #[tokio::test]
    async fn commands_share_the_queue_and_reach_every_subscriber() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (store, settings, jobs) =
            Store::open(dir.path().join("data"), dir.path().join("media"))?;
        let bus = EventBus::new(jobs.clone(), settings.clone());
        let (interface, other) = (bus.subscribe(), bus.subscribe());
        let (tx, requests) = async_channel::unbounded();
        let mut worker = Worker {
            store,
            cache: dir.path().join("cache"),
            settings,
            jobs,
            events: bus.clone(),
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx: tx.clone(),
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(1)),
            pending_refresh: Default::default(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        // Runs the command logic directly so that nothing is actually transferred.
        drop(requests);
        let mut next = 0;
        let job = Job {
            url: "https://example.com/v".into(),
            name: "v".into(),
            folder: dir.path().into(),
            output: "mp4".into(),
            ..Default::default()
        };
        let id = worker
            .execute(Command::Add(Box::new(job.clone())), &mut next)
            .await
            .unwrap();
        assert_eq!(bus.download(id).unwrap().job.state, State::Queued);
        assert_eq!(
            worker.execute(Command::Add(Box::new(job)), &mut next).await,
            Err(CommandError::Duplicate)
        );
        assert_eq!(
            worker.execute(Command::Retry(id), &mut next).await,
            Err(CommandError::NotAllowed(State::Queued))
        );
        worker
            .execute(Command::Cancel(id), &mut next)
            .await
            .unwrap();
        assert_eq!(bus.download(id).unwrap().job.state, State::Cancelled);
        worker.execute(Command::Retry(id), &mut next).await.unwrap();
        assert_eq!(bus.download(id).unwrap().job.state, State::Queued);
        assert_eq!(
            worker.execute(Command::Cancel(99), &mut next).await,
            Err(CommandError::NotFound)
        );
        for receiver in [interface, other] {
            let states: Vec<State> = std::iter::from_fn(|| receiver.try_recv().ok())
                .filter_map(|e| match e {
                    Event::Job(j) => Some(j.state),
                    _ => None,
                })
                .collect();
            assert_eq!(states, [State::Queued, State::Cancelled, State::Queued]);
        }
        Ok(())
    }

    #[tokio::test]
    async fn favorites_and_history_commands_persist_and_keep_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (store, settings, _) = Store::open(dir.path().join("data"), dir.path().join("media"))?;
        let file = dir.path().join("done.mp4");
        std::fs::write(&file, b"media")?;
        let done = Job {
            id: 1,
            state: State::Completed,
            file: file.clone(),
            ..Default::default()
        };
        let queued = Job {
            id: 2,
            state: State::Queued,
            ..Default::default()
        };
        store.save(&done)?;
        store.save(&queued)?;
        let (tx, _requests) = async_channel::unbounded();
        let mut worker = Worker {
            store,
            cache: dir.path().join("cache"),
            settings,
            jobs: vec![queued, done],
            events: EventBus::default(),
            running: HashMap::new(),
            retry_timers: HashMap::new(),
            retry_tx: tx,
            lookup: None,
            batch_lookups: HashMap::new(),
            thumb_sem: std::sync::Arc::new(tokio::sync::Semaphore::new(1)),
            pending_refresh: Default::default(),
            wait_order: HashMap::new(),
            wait_skips: HashMap::new(),
            enqueue_seq: 0,
        };
        let mut next = 2;
        worker
            .execute(Command::SetFavorite(1, true), &mut next)
            .await
            .unwrap();
        worker
            .execute(Command::RemoveFromHistory(1), &mut next)
            .await
            .unwrap();
        assert_eq!(
            worker
                .execute(Command::SetFavorite(2, true), &mut next)
                .await,
            Err(CommandError::NotAllowed(State::Queued))
        );
        assert_eq!(
            worker
                .execute(Command::RemoveFromHistory(2), &mut next)
                .await,
            Err(CommandError::NotAllowed(State::Queued))
        );
        assert_eq!(
            worker
                .execute(Command::RemoveFromHistory(1), &mut next)
                .await,
            Err(CommandError::NotFound)
        );
        drop(worker);
        let (_, _, jobs) = Store::open(dir.path().join("data"), dir.path().join("media"))?;
        let saved = jobs.iter().find(|j| j.id == 1).unwrap();
        assert!(saved.favorite && saved.history_hidden);
        assert!(file.exists());
        Ok(())
    }
}
