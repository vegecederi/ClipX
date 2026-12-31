//! Fan-out of the worker's events. The interface and every other consumer subscribe
//! here, and the current list of jobs is kept up to date for readers that only need a
//! snapshot.

use crate::Event;
use async_channel::{Receiver, Sender};
use clipx_core::{
    Job, Progress, Settings, State,
    downloads::{Delivery, Download, DownloadEvent, DownloadEventKind, DownloadEvents},
};
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

/// How many events a remote subscriber may lag behind before the oldest are dropped.
const REMOTE_BACKLOG: usize = 512;

#[derive(Default)]
struct Board {
    /// Newest first, the same order the interface shows.
    jobs: Vec<Job>,
    progress: HashMap<i64, Progress>,
    settings: Settings,
    subscribers: Vec<Sender<Event>>,
    /// Bounded feed for remote consumers, created on the first subscription.
    remote: Option<broadcast::Sender<DownloadEvent>>,
}

impl Board {
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Job(job) => {
                if job.state != State::Downloading {
                    self.progress.remove(&job.id);
                }
                match self.jobs.iter_mut().find(|j| j.id == job.id) {
                    Some(old) => *old = (**job).clone(),
                    None => self.jobs.insert(0, (**job).clone()),
                }
            }
            Event::Removed(id) => {
                self.jobs.retain(|j| j.id != *id);
                self.progress.remove(id);
            }
            Event::Reordered(order) => {
                self.jobs
                    .sort_by_key(|j| order.iter().position(|id| *id == j.id));
            }
            Event::Progress(id, progress) => {
                self.progress.insert(*id, *progress);
            }
            _ => {}
        }
    }

    /// What `event` means to a remote consumer. Must run before [`Self::apply`].
    fn classify(&self, event: &Event) -> Option<(DownloadEventKind, i64)> {
        use DownloadEventKind as K;
        let find = |id: i64| self.jobs.iter().find(|j| j.id == id);
        match event {
            Event::Job(job) => {
                let kind = match find(job.id) {
                    None => K::Created,
                    Some(old) if old.state != job.state => match job.state {
                        State::Completed => K::Completed,
                        State::Cancelled => K::Cancelled,
                        State::Failed => K::Failed,
                        _ => K::StateChanged,
                    },
                    Some(old) if old.favorite != job.favorite => {
                        if job.favorite {
                            K::FavoriteAdded
                        } else {
                            K::FavoriteRemoved
                        }
                    }
                    Some(old) if job.history_hidden && !old.history_hidden => K::HistoryRemoved,
                    Some(old)
                        if old.name != job.name
                            || old.file != job.file
                            || old.availability != job.availability =>
                    {
                        K::Updated
                    }
                    Some(_) => return None,
                };
                Some((kind, job.id))
            }
            Event::Removed(id) => find(*id).map(|_| (K::Removed, *id)),
            Event::Progress(id, _) => find(*id).map(|_| (K::Progress, *id)),
            _ => None,
        }
    }

    /// Never blocks: a full backlog discards its oldest entry.
    fn broadcast(&self, kind: DownloadEventKind, id: i64) {
        let Some(remote) = self.remote.as_ref().filter(|r| r.receiver_count() > 0) else {
            return;
        };
        let download = (kind != DownloadEventKind::Removed)
            .then(|| self.jobs.iter().find(|j| j.id == id))
            .flatten()
            .map(|j| self.download(j));
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let _ = remote.send(DownloadEvent {
            kind,
            id,
            download,
            timestamp_ms,
        });
    }

    fn download(&self, job: &Job) -> Download {
        Download {
            job: job.clone(),
            progress: self.progress.get(&job.id).copied(),
        }
    }
}

struct Subscription(broadcast::Receiver<DownloadEvent>);

impl DownloadEvents for Subscription {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<Delivery>> + Send + '_>> {
        Box::pin(async move {
            match self.0.recv().await {
                Ok(event) => Some(Delivery::Event(Box::new(event))),
                Err(broadcast::error::RecvError::Lagged(missed)) => Some(Delivery::Missed(missed)),
                Err(broadcast::error::RecvError::Closed) => None,
            }
        })
    }
}

/// Cheap to clone; all clones share the same subscribers and snapshot.
#[derive(Clone, Default)]
pub struct EventBus(Arc<Mutex<Board>>);

impl EventBus {
    pub fn new(jobs: Vec<Job>, settings: Settings) -> Self {
        Self(Arc::new(Mutex::new(Board {
            jobs,
            settings,
            ..Default::default()
        })))
    }

    fn board(&self) -> MutexGuard<'_, Board> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Receives every event published from now on.
    pub fn subscribe(&self) -> Receiver<Event> {
        let (send, receive) = async_channel::unbounded();
        self.board().subscribers.push(send);
        receive
    }

    /// A bounded subscription to download changes, for consumers that may be slow.
    pub fn subscribe_downloads(&self) -> Box<dyn DownloadEvents> {
        let mut board = self.board();
        let remote = board
            .remote
            .get_or_insert_with(|| broadcast::Sender::new(REMOTE_BACKLOG));
        Box::new(Subscription(remote.subscribe()))
    }

    /// Returns whether anyone is still listening.
    pub fn try_send(&self, event: Event) -> bool {
        // Updating and delivering under one lock keeps every consumer in the same order.
        let mut board = self.board();
        let change = board.classify(&event);
        board.apply(&event);
        if let Some((kind, id)) = change {
            board.broadcast(kind, id);
        }
        board
            .subscribers
            .retain(|s| s.try_send(event.clone()).is_ok());
        !board.subscribers.is_empty()
    }

    pub fn downloads(&self) -> Vec<Download> {
        let board = self.board();
        board.jobs.iter().map(|j| board.download(j)).collect()
    }

    pub fn download(&self, id: i64) -> Option<Download> {
        let board = self.board();
        board
            .jobs
            .iter()
            .find(|j| j.id == id)
            .map(|j| board.download(j))
    }

    pub fn settings(&self) -> Settings {
        self.board().settings.clone()
    }

    pub(crate) fn set_settings(&self, settings: Settings) {
        self.board().settings = settings;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(state: State) -> Event {
        Event::Job(Box::new(Job {
            id: 1,
            state,
            ..Default::default()
        }))
    }

    #[tokio::test]
    async fn remote_subscribers_get_typed_events_and_never_block_the_engine() {
        use DownloadEventKind as K;
        let bus = EventBus::default();
        let _interface = bus.subscribe();
        let mut remote = bus.subscribe_downloads();
        for event in [
            job(State::Queued),
            job(State::Queued),
            job(State::Downloading),
            Event::Progress(1, Progress::default()),
            job(State::Completed),
            Event::Removed(1),
        ] {
            bus.try_send(event);
        }
        for expected in [
            K::Created,
            K::StateChanged,
            K::Progress,
            K::Completed,
            K::Removed,
        ] {
            let Some(Delivery::Event(event)) = remote.next().await else {
                panic!("expected {expected:?}");
            };
            assert_eq!((event.kind, event.id), (expected, 1));
        }

        bus.try_send(job(State::Downloading));
        for _ in 0..REMOTE_BACKLOG * 2 {
            bus.try_send(Event::Progress(1, Progress::default()));
        }
        assert!(matches!(remote.next().await, Some(Delivery::Missed(n)) if n > 0));
    }
    #[tokio::test]
    async fn library_changes_are_told_apart() {
        use DownloadEventKind as K;
        let bus = EventBus::default();
        let mut remote = bus.subscribe_downloads();
        let mut record = Job {
            id: 1,
            state: State::Completed,
            ..Default::default()
        };
        let publish = |job: &Job| {
            bus.try_send(Event::Job(Box::new(job.clone())));
        };
        publish(&record);
        record.favorite = true;
        publish(&record);
        record.favorite = false;
        publish(&record);
        record.history_hidden = true;
        publish(&record);
        record.name = "renamed".into();
        publish(&record);
        for expected in [
            K::Created,
            K::FavoriteAdded,
            K::FavoriteRemoved,
            K::HistoryRemoved,
            K::Updated,
        ] {
            let Some(Delivery::Event(event)) = remote.next().await else {
                panic!("expected {expected:?}");
            };
            assert_eq!(event.kind, expected);
        }
    }
}
