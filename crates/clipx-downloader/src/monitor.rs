use clipx_core::{Availability, Job, State};
use notify::{RecursiveMode, Watcher};
use std::{
    collections::{HashMap, HashSet},
    io::ErrorKind,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::watch;
pub use tokio::sync::watch::Sender as WatchSender;

#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub id: i64,
    files: Vec<(Option<usize>, PathBuf)>,
}

#[derive(PartialEq, Eq, Clone)]
pub struct Status {
    pub availability: Availability,
    pub tracks: HashSet<usize>,
}

impl Target {
    fn from_job(job: &Job) -> Option<Self> {
        if job.state != State::Completed {
            return None;
        }
        let files = if job.playlist && !job.playlist_files.is_empty() {
            job.playlist_files
                .iter()
                .map(|item| (Some(item.index), item.file.clone()))
                .collect()
        } else {
            vec![(None, job.file.clone())]
        };
        Some(Self { id: job.id, files })
    }

    pub fn for_path(id: i64, path: PathBuf) -> Self {
        Self {
            id,
            files: vec![(None, path)],
        }
    }

    pub fn matches(&self, job: &Job) -> bool {
        Self::from_job(job).as_ref() == Some(self)
    }

    fn status(&self) -> Status {
        let mut availability = Availability::Deleted;
        let mut tracks = HashSet::new();
        for (index, path) in &self.files {
            let state = probe(path);
            if state == Availability::Available {
                availability = Availability::Available;
            } else {
                if state == Availability::Unavailable && availability != Availability::Available {
                    availability = Availability::Unavailable;
                }
                if let Some(index) = index {
                    tracks.insert(*index);
                }
            }
        }
        Status {
            availability,
            tracks,
        }
    }
}

fn probe(path: &Path) -> Availability {
    match path.metadata() {
        Ok(meta) if meta.is_file() => Availability::Available,
        Err(e)
            if e.kind() == ErrorKind::NotFound
                && path
                    .parent()
                    .is_some_and(|parent| parent.metadata().is_ok_and(|m| m.is_dir())) =>
        {
            Availability::Deleted
        }
        _ => Availability::Unavailable,
    }
}

pub(super) fn targets(jobs: &[Job]) -> Vec<Target> {
    jobs.iter().filter_map(Target::from_job).collect()
}

#[derive(Default)]
struct Monitor {
    watcher: Option<notify::RecommendedWatcher>,
    dirs: HashSet<PathBuf>,
    previous: HashMap<i64, (Target, Status)>,
}

impl Monitor {
    fn scan(
        &mut self,
        files: Vec<Target>,
        changes: &async_channel::Sender<(Target, Status)>,
        wake: &async_channel::Sender<()>,
    ) {
        if self.watcher.is_none() {
            let wake = wake.clone();
            self.watcher =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    if event.is_err() || event.is_ok_and(|e| !e.kind.is_access()) {
                        let _ = wake.try_send(());
                    }
                })
                .ok();
        }
        let desired: HashSet<_> = files
            .iter()
            .flat_map(|t| &t.files)
            .filter_map(|(_, p)| p.parent())
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        if let Some(watcher) = &mut self.watcher {
            self.dirs.retain(|dir| {
                if desired.contains(dir) && dir.is_dir() {
                    return true;
                }
                let _ = watcher.unwatch(dir);
                false
            });
            for dir in desired {
                if !self.dirs.contains(&dir)
                    && watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok()
                {
                    self.dirs.insert(dir);
                }
            }
        }
        let mut current = HashMap::new();
        for target in files {
            let status = target.status();
            if self
                .previous
                .get(&target.id)
                .is_none_or(|(old, state)| old != &target || state != &status)
            {
                let _ = changes.try_send((target.clone(), status.clone()));
            }
            current.insert(target.id, (target, status));
        }
        self.previous = current;
    }
}

/// Starts a single shared file watcher backed by the same `Monitor` engine
/// used for Downloads, allowing Converter and Compressor to track external
/// deletions and reappearances without creating duplicate monitor systems.
pub fn start_paths() -> (
    watch::Sender<Vec<Target>>,
    async_channel::Receiver<(Target, Status)>,
) {
    start_targets(Vec::new())
}

pub(super) fn start(
    jobs: &[Job],
) -> (
    watch::Sender<Vec<Target>>,
    async_channel::Receiver<(Target, Status)>,
) {
    start_targets(targets(jobs))
}

fn start_targets(
    initial: Vec<Target>,
) -> (
    watch::Sender<Vec<Target>>,
    async_channel::Receiver<(Target, Status)>,
) {
    let (tracking, mut updates) = watch::channel(initial);
    let (changes, results) = async_channel::unbounded();
    let (wake, events) = async_channel::bounded(1);
    tokio::spawn(async move {
        let mut monitor = Monitor::default();
        loop {
            let files = updates.borrow_and_update().clone();
            let changes = changes.clone();
            let wake = wake.clone();
            let scan = tokio::task::spawn_blocking(move || {
                monitor.scan(files, &changes, &wake);
                monitor
            })
            .await;
            let Ok(state) = scan else { break };
            monitor = state;
            tokio::select! {
                result = updates.changed() => if result.is_err() { break },
                Ok(()) = events.recv() => {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let _ = events.try_recv();
                }
                // Recover missed events, unmounted volumes and failed watches.
                _ = tokio::time::sleep(Duration::from_secs(90)), if !monitor.previous.is_empty() => {}
            }
        }
    });
    (tracking, results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipx_core::PlaylistDownloadedItem;

    #[tokio::test]
    async fn tracks_external_removal_and_reappearance() {
        let root = std::env::temp_dir().join(format!("clipx-monitor-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("video.mp4");
        let job = Job {
            id: 1,
            file: file.clone(),
            state: State::Completed,
            ..Default::default()
        };
        let (_tracking, changes) = start(&[job]);
        let next = || async {
            tokio::time::timeout(Duration::from_secs(5), changes.recv())
                .await
                .unwrap()
                .unwrap()
                .1
                .availability
        };
        assert_eq!(next().await, Availability::Deleted);
        std::fs::write(&file, b"video").unwrap();
        assert_eq!(next().await, Availability::Available);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(next().await, Availability::Deleted);
        std::fs::remove_dir(&root).unwrap();
        assert_eq!(probe(&file), Availability::Unavailable);
    }

    #[test]
    fn tracks_missing_playlist_items_individually() {
        let file = std::env::current_exe().unwrap();
        let job = Job {
            state: State::Completed,
            playlist: true,
            playlist_files: vec![
                PlaylistDownloadedItem {
                    index: 1,
                    file: file.clone(),
                    ..Default::default()
                },
                PlaylistDownloadedItem {
                    index: 2,
                    file: file.join("missing"),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let status = Target::from_job(&job).unwrap().status();
        assert_eq!(status.availability, Availability::Available);
        assert_eq!(status.tracks, HashSet::from([2]));
    }
}
