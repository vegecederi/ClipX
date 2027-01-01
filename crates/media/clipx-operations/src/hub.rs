use clipx_compressor::{CompressorClient, CompressorEvent, CompressorJob, CompressorState};
use clipx_converter::{ConverterClient, ConverterEvent, ConverterJob, ConverterState};
use clipx_core::{
    Settings,
    media_ops::{
        Operation, OperationDelivery, OperationEvent, OperationEventKind, OperationEvents,
        OperationKind, OperationState,
    },
};
use clipx_trimmer::{Event as TrimEvent, ExportRequest, run_export, temp_path};
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    runtime::Handle,
    sync::{Notify, Semaphore, broadcast},
    task::JoinHandle,
};

/// How many events a subscriber may lag behind before the oldest are dropped.
const BACKLOG: usize = 512;
const PARALLEL_TRIMS: usize = 2;
/// Finished trims kept for inspection.
const KEPT_TRIMS: usize = 100;

struct RunningTrim {
    cancel: Arc<Notify>,
    task: Option<JoinHandle<()>>,
}

struct Board {
    /// Newest first.
    operations: Vec<Operation>,
    events: broadcast::Sender<OperationEvent>,
    trims: HashMap<String, RunningTrim>,
    next_trim: u64,
}

impl Board {
    fn publish(&self, kind: OperationEventKind, operation: &Operation) {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        // Never blocks; a full backlog discards its oldest entry.
        let _ = self.events.send(OperationEvent {
            kind,
            operation: operation.clone(),
            timestamp_ms,
        });
    }

    fn upsert(&mut self, next: Operation) {
        use OperationEventKind as K;
        let kind = match self.operations.iter_mut().find(|o| o.id == next.id) {
            None => {
                self.operations.insert(0, next.clone());
                Some(K::Created)
            }
            Some(old) => {
                let changed = old.state != next.state;
                *old = next.clone();
                changed.then_some(match next.state {
                    OperationState::Completed => K::Completed,
                    OperationState::Cancelled => K::Cancelled,
                    OperationState::Failed => K::Failed,
                    _ => K::StateChanged,
                })
            }
        };
        if let Some(kind) = kind {
            self.publish(kind, &next);
        }
    }

    fn progress(
        &mut self,
        id: &str,
        fraction: f32,
        speed: Option<String>,
        elapsed_secs: u64,
        eta_secs: Option<u64>,
    ) {
        let Some(operation) = self
            .operations
            .iter_mut()
            .find(|o| o.id == id && o.state == OperationState::Running)
        else {
            return;
        };
        operation.progress = fraction;
        if speed.is_some() {
            operation.speed = speed;
        }
        operation.elapsed_secs = elapsed_secs;
        operation.eta_secs = eta_secs;
        let operation = operation.clone();
        self.publish(OperationEventKind::Progress, &operation);
    }

    fn remove(&mut self, id: &str) {
        if let Some(index) = self.operations.iter().position(|o| o.id == id) {
            let operation = self.operations.remove(index);
            self.publish(OperationEventKind::Removed, &operation);
        }
    }
}

fn converter_operation(job: &ConverterJob) -> Operation {
    use ConverterState as S;
    Operation {
        id: format!("{}-{}", OperationKind::Convert.prefix(), job.id),
        kind: OperationKind::Convert,
        state: match job.state {
            S::Pending => OperationState::Pending,
            S::Queued => OperationState::Queued,
            S::Converting => OperationState::Running,
            S::Completed => OperationState::Completed,
            S::Failed => OperationState::Failed,
            S::Cancelled => OperationState::Cancelled,
        },
        input: job.source.path.clone(),
        output: job.output_path.clone(),
        progress: job.progress,
        speed: job.speed.clone(),
        elapsed_secs: job.elapsed_secs,
        eta_secs: job.eta_secs,
        error: job.error.clone(),
    }
}

fn compressor_operation(job: &CompressorJob) -> Operation {
    use CompressorState as S;
    Operation {
        id: format!("{}-{}", OperationKind::Compress.prefix(), job.id),
        kind: OperationKind::Compress,
        state: match job.state {
            S::Pending => OperationState::Pending,
            S::Queued => OperationState::Queued,
            S::Compressing => OperationState::Running,
            S::Completed => OperationState::Completed,
            S::Failed => OperationState::Failed,
            S::Cancelled => OperationState::Cancelled,
        },
        input: job.source.path.clone(),
        output: job.output_path.clone(),
        progress: job.progress,
        speed: job.speed.clone(),
        elapsed_secs: job.elapsed_secs,
        eta_secs: job.eta_secs,
        error: job.error.clone(),
    }
}

struct Subscription(broadcast::Receiver<OperationEvent>);

impl OperationEvents for Subscription {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<OperationDelivery>> + Send + '_>> {
        Box::pin(async move {
            match self.0.recv().await {
                Ok(event) => Some(OperationDelivery::Event(Box::new(event))),
                Err(broadcast::error::RecvError::Lagged(n)) => Some(OperationDelivery::Missed(n)),
                Err(broadcast::error::RecvError::Closed) => None,
            }
        })
    }
}

pub(crate) type SettingsSource = Arc<dyn Fn() -> Settings + Send + Sync>;
pub(crate) type CompletedDownloads = Arc<dyn Fn() -> Vec<std::path::PathBuf> + Send + Sync>;

/// Cheap to clone; all clones share the same operations.
#[derive(Clone)]
pub struct MediaHub {
    board: Arc<Mutex<Board>>,
    pub(crate) runtime: Handle,
    pub(crate) converter: async_channel::Sender<clipx_converter::ConverterRequest>,
    pub(crate) compressor: async_channel::Sender<clipx_compressor::CompressorRequest>,
    pub(crate) settings: SettingsSource,
    pub(crate) downloaded: CompletedDownloads,
    pub(crate) lookups: Arc<Semaphore>,
    trim_slots: Arc<Semaphore>,
    pub(crate) submitting: Arc<tokio::sync::Mutex<()>>,
}

impl MediaHub {
    /// Taps the engines' events. The returned clients carry the same events onward, so
    /// hand those to the interface instead of the originals.
    ///
    /// `settings` must reflect the current preferences and `downloaded` lists the files
    /// of completed downloads, which remote callers may also process.
    pub fn attach(
        runtime: &Handle,
        converter: ConverterClient,
        compressor: CompressorClient,
        settings: impl Fn() -> Settings + Send + Sync + 'static,
        downloaded: impl Fn() -> Vec<std::path::PathBuf> + Send + Sync + 'static,
    ) -> (Self, ConverterClient, CompressorClient) {
        let hub = Self {
            board: Arc::new(Mutex::new(Board {
                operations: Vec::new(),
                events: broadcast::Sender::new(BACKLOG),
                trims: HashMap::new(),
                next_trim: 0,
            })),
            runtime: runtime.clone(),
            converter: converter.tx.clone(),
            compressor: compressor.tx.clone(),
            settings: Arc::new(settings),
            downloaded: Arc::new(downloaded),
            lookups: Arc::new(Semaphore::new(2)),
            trim_slots: Arc::new(Semaphore::new(PARALLEL_TRIMS)),
            submitting: Default::default(),
        };

        let (forward, converter_rx) = async_channel::unbounded();
        let tap = hub.clone();
        let source = converter.rx;
        runtime.spawn(async move {
            while let Ok(event) = source.recv().await {
                tap.converter_event(&event);
                // The hub keeps working after the interface stops listening.
                let _ = forward.try_send(event);
            }
        });

        let (forward, compressor_rx) = async_channel::unbounded();
        let tap = hub.clone();
        let source = compressor.rx;
        runtime.spawn(async move {
            while let Ok(event) = source.recv().await {
                tap.compressor_event(&event);
                let _ = forward.try_send(event);
            }
        });

        (
            hub,
            ConverterClient {
                tx: converter.tx,
                rx: converter_rx,
            },
            CompressorClient {
                tx: compressor.tx,
                rx: compressor_rx,
            },
        )
    }

    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn converter_event(&self, event: &ConverterEvent) {
        let prefix = OperationKind::Convert.prefix();
        match event {
            ConverterEvent::JobUpdated(job) => self.board().upsert(converter_operation(job)),
            ConverterEvent::Progress {
                id,
                fraction,
                speed,
                elapsed_secs,
                eta_secs,
            } => self.board().progress(
                &format!("{prefix}-{id}"),
                *fraction,
                speed.clone(),
                *elapsed_secs,
                *eta_secs,
            ),
            ConverterEvent::JobRemoved(id) => self.board().remove(&format!("{prefix}-{id}")),
            _ => {}
        }
    }

    fn compressor_event(&self, event: &CompressorEvent) {
        let prefix = OperationKind::Compress.prefix();
        match event {
            CompressorEvent::JobUpdated(job) => self.board().upsert(compressor_operation(job)),
            CompressorEvent::Progress {
                id,
                fraction,
                speed,
                elapsed_secs,
                eta_secs,
            } => self.board().progress(
                &format!("{prefix}-{id}"),
                *fraction,
                speed.clone(),
                *elapsed_secs,
                *eta_secs,
            ),
            CompressorEvent::JobRemoved(id) => self.board().remove(&format!("{prefix}-{id}")),
            _ => {}
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<Operation> {
        self.board().operations.clone()
    }

    pub(crate) fn find(&self, id: &str) -> Option<Operation> {
        self.board().operations.iter().find(|o| o.id == id).cloned()
    }

    pub(crate) fn receiver(&self) -> Box<dyn OperationEvents> {
        Box::new(Subscription(self.board().events.subscribe()))
    }

    pub(crate) fn start_trim(&self, request: ExportRequest) -> Operation {
        let cancel = Arc::new(Notify::new());
        let operation = {
            let mut board = self.board();
            board.next_trim += 1;
            let operation = Operation {
                id: format!("{}-{}", OperationKind::Trim.prefix(), board.next_trim),
                kind: OperationKind::Trim,
                state: OperationState::Queued,
                input: request.info.path.clone(),
                output: None,
                progress: 0.0,
                speed: None,
                elapsed_secs: 0,
                eta_secs: None,
                error: None,
            };
            board.upsert(operation.clone());
            board.trims.insert(
                operation.id.clone(),
                RunningTrim {
                    cancel: cancel.clone(),
                    task: None,
                },
            );
            operation
        };
        let hub = self.clone();
        let started = operation.clone();
        let task = self.runtime.spawn(hub.run_trim(started, request, cancel));
        if let Some(running) = self.board().trims.get_mut(&operation.id) {
            running.task = Some(task);
        }
        operation
    }

    async fn run_trim(self, mut operation: Operation, request: ExportRequest, cancel: Arc<Notify>) {
        let temp = temp_path(&request);
        let work = async {
            let _slot = self.trim_slots.acquire().await.ok()?;
            operation.state = OperationState::Running;
            self.board().upsert(operation.clone());
            let (events, received) = async_channel::unbounded();
            let started = Instant::now();
            let export = run_export(request, temp.clone(), events);
            let watch = async {
                while let Ok(event) = received.recv().await {
                    match event {
                        TrimEvent::ExportProgress(fraction) => self.board().progress(
                            &operation.id,
                            fraction,
                            None,
                            started.elapsed().as_secs(),
                            None,
                        ),
                        TrimEvent::ExportDone(path) => return Some(Ok(path)),
                        TrimEvent::ExportFailed(message) => return Some(Err(message)),
                        _ => {}
                    }
                }
                None
            };
            let (_, result) = tokio::join!(export, watch);
            result.map(|r| (r, started.elapsed().as_secs()))
        };
        let outcome = tokio::select! {
            outcome = work => Some(outcome),
            () = cancel.notified() => None,
        };
        // Dropping the export above killed FFmpeg.
        let _ = tokio::fs::remove_file(&temp).await;
        let mut board = self.board();
        let Some(mut finished) = board
            .operations
            .iter()
            .find(|o| o.id == operation.id)
            .cloned()
        else {
            return;
        };
        match outcome {
            None => finished.state = OperationState::Cancelled,
            Some(Some((Ok(path), elapsed))) => {
                finished.state = OperationState::Completed;
                finished.progress = 1.0;
                finished.elapsed_secs = elapsed;
                finished.output = Some(path);
            }
            Some(Some((Err(message), _))) => {
                finished.state = OperationState::Failed;
                finished.error = Some(message);
            }
            Some(None) => {
                finished.state = OperationState::Failed;
                finished.error = Some("The export ended unexpectedly".into());
            }
        }
        board.trims.remove(&operation.id);
        board.upsert(finished);
        let old: Vec<String> = board
            .operations
            .iter()
            .filter(|o| o.kind == OperationKind::Trim && o.state.finished())
            .skip(KEPT_TRIMS)
            .map(|o| o.id.clone())
            .collect();
        for id in old {
            board.remove(&id);
        }
    }

    /// Returns whether a running trim was asked to stop.
    pub(crate) fn cancel_trim(&self, id: &str) -> bool {
        match self.board().trims.get(id) {
            Some(running) => {
                running.cancel.notify_one();
                true
            }
            None => false,
        }
    }

    pub(crate) fn dismiss_trim(&self, id: &str) {
        let mut board = self.board();
        if board
            .operations
            .iter()
            .any(|o| o.id == id && o.kind == OperationKind::Trim && o.state.finished())
        {
            board.remove(id);
        }
    }

    /// Cancels every unfinished operation and waits for the temporary files to go.
    pub async fn shutdown(&self) {
        let mut unfinished: Vec<Operation> = self
            .snapshot()
            .into_iter()
            .filter(|o| matches!(o.state, OperationState::Queued | OperationState::Running))
            .collect();
        // Waiting jobs first, so that stopping a running one does not start the next.
        unfinished.sort_by_key(|o| o.state != OperationState::Queued);
        for operation in &unfinished {
            let number = operation.id.rsplit('-').next();
            let Some(number) = number.and_then(|n| n.parse::<i64>().ok()) else {
                continue;
            };
            match operation.kind {
                OperationKind::Convert => {
                    let request = clipx_converter::ConverterRequest::Cancel(number);
                    let _ = self.converter.send(request).await;
                }
                OperationKind::Compress => {
                    let request = clipx_compressor::CompressorRequest::Cancel(number);
                    let _ = self.compressor.send(request).await;
                }
                OperationKind::Trim => {}
            }
        }
        let tasks: Vec<_> = self
            .board()
            .trims
            .values_mut()
            .filter_map(|t| {
                t.cancel.notify_one();
                t.task.take()
            })
            .collect();
        for task in tasks {
            let _ = task.await;
        }
        let ended = async {
            while unfinished
                .iter()
                .any(|u| self.find(&u.id).is_some_and(|o| !o.state.finished()))
            {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), ended).await;
    }
}
