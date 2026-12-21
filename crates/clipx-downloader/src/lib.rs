mod process;
use anyhow::Result;
use async_channel::{Receiver, Sender};
use clipx_core::*;
use clipx_storage::Store;
pub use process::valid;
use std::{collections::HashMap, path::PathBuf};
use tokio::{
    runtime::Runtime,
    task::{AbortHandle, Id, JoinHandle, JoinSet},
};

pub enum Request {
    Inspect(String),
    Dismiss,
    Add(Box<Job>),
    Pause(i64),
    Cancel(i64),
    Resume(i64),
    Remove(i64),
    Rename(i64, String),
    Settings(Settings),
    Quit,
}
pub enum Event {
    Job(Box<Job>),
    Removed(i64),
    Progress(i64, Progress),
    Processing(i64),
    Media(Box<Media>),
    Image(String, PathBuf),
    Error(String),
    Versions(String),
    Tray(clipx_platform::TrayEvent),
}
pub struct Client {
    pub tx: Sender<Request>,
    pub rx: Receiver<Event>,
    pub settings: Settings,
    pub jobs: Vec<Job>,
}
pub fn start(rt: &Runtime) -> Result<(Client, JoinHandle<()>)> {
    let (dir, folder) = clipx_platform::directories();
    let (store, settings, jobs) = Store::open(dir.clone(), folder)?;
    let (tx, requests) = async_channel::unbounded();
    let (events, rx) = async_channel::unbounded();
    #[cfg(target_os = "linux")]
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
    let worker = Worker {
        store,
        cache: dir.join("cache"),
        settings: settings.clone(),
        jobs: jobs.clone(),
        events,
        running: HashMap::new(),
        lookup: None,
    };
    Ok((
        Client {
            tx,
            rx,
            settings,
            jobs,
        },
        rt.spawn(worker.run(requests)),
    ))
}
struct Worker {
    store: Store,
    cache: PathBuf,
    settings: Settings,
    jobs: Vec<Job>,
    events: Sender<Event>,
    running: HashMap<i64, AbortHandle>,
    lookup: Option<JoinHandle<()>>,
}
impl Worker {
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
        let dir = self.settings.binaries.clone();
        let tx = self.events.clone();
        tokio::spawn(async move {
            let _ = tx.try_send(Event::Versions(process::versions(&dir).await));
        });
    }
    fn active_id(&self, task: Id) -> Option<i64> {
        self.running
            .iter()
            .find_map(|(&id, h)| (h.id() == task).then_some(id))
    }
    fn signal(&mut self, task: Id, event: Event) {
        let Some(id) = self.active_id(task) else {
            return;
        };
        let Some(job) = self
            .jobs
            .iter_mut()
            .find(|j| j.id == id && j.state.running())
        else {
            return;
        };
        let phase = match &event {
            Event::Processing(i) if *i == id => State::Processing,
            Event::Progress(i, _) if *i == id => State::Downloading,
            _ => return,
        };
        if job.state.transition(phase) {
            self.publish(id)
        }
        if phase == State::Downloading {
            let _ = self.events.try_send(event);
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
        match result {
            Ok(path) => job.file = path,
            Err(e) => {
                tracing::warn!(%id,%e,"Download failed");
                job.error = format!("{e:#}");
            }
        }
        let state = job.state;
        let name = job.name.clone();
        self.publish(id);
        if self.settings.notifications {
            clipx_platform::notify(format!("ClipX · {state:?}"), name)
        }
    }
    async fn handle(&mut self, req: Request, next: &mut i64) {
        match req {
            Request::Quit => (),
            Request::Inspect(_) | Request::Dismiss => {
                if let Some(handle) = self.lookup.take() {
                    handle.abort();
                    let _ = handle.await;
                }
                if let Request::Inspect(url) = req {
                    let dir = self.settings.binaries.clone();
                    let cache = self.cache.clone();
                    let tx = self.events.clone();
                    self.lookup = Some(tokio::spawn(async move {
                        match process::inspect(&dir, url.clone()).await {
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
                let changed = self.settings.binaries != s.binaries;
                self.settings = s;
                if let Err(e) = self.store.settings(&self.settings) {
                    self.error(e)
                }
                if changed {
                    self.check()
                }
            }
            Request::Add(mut j) => {
                *next += 1;
                j.id = *next;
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
                self.publish(*next)
            }
            Request::Pause(id)
            | Request::Cancel(id)
            | Request::Remove(id)
            | Request::Resume(id)
            | Request::Rename(id, _) => {
                let Some(index) = self.jobs.iter().position(|j| j.id == id) else {
                    return;
                };
                if matches!(
                    req,
                    Request::Pause(_) | Request::Cancel(_) | Request::Remove(_)
                ) && let Some(h) = self.running.get(&id)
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
                        let _ = self.events.try_send(Event::Removed(id));
                        return;
                    }
                    Request::Pause(_) => {
                        if !job.state.transition(State::Paused) {
                            return;
                        }
                    }
                    Request::Cancel(_) => {
                        if !job.state.transition(State::Cancelled) {
                            return;
                        }
                    }
                    Request::Resume(_) => {
                        if !job.state.transition(State::Queued) {
                            return;
                        }
                        job.error.clear()
                    }
                    Request::Rename(_, name)
                        if !job.state.running() && !filename(&name).is_empty() =>
                    {
                        let name = filename(&name);
                        if job.state == State::Completed && !job.playlist {
                            let new = job.file.with_file_name(format!(
                                "{}.{}",
                                name,
                                job.file.extension().unwrap_or_default().to_string_lossy()
                            ));
                            if new != job.file {
                                if new.exists() {
                                    self.error("Filename already in use");
                                    return;
                                }
                                if let Err(e) = tokio::fs::rename(&job.file, &new).await {
                                    self.error(e);
                                    return;
                                }
                                job.file = new;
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
        let mut tasks = JoinSet::new();
        let (signals, updates) = async_channel::unbounded();
        let mut posters = JoinSet::new();
        self.check();
        let mut next = self.jobs.iter().map(|j| j.id).max().unwrap_or_default();
        loop {
            while self.running.len() < self.settings.limit {
                let Some(j) = self
                    .jobs
                    .iter_mut()
                    .rev()
                    .find(|j| j.state == State::Queued && !self.running.contains_key(&j.id))
                else {
                    break;
                };
                j.state.transition(State::Downloading);
                let job = j.clone();
                let id = j.id;
                self.publish(id);
                let signals = signals.clone();
                let dir = self.settings.binaries.clone();
                self.running.insert(
                    id,
                    tasks.spawn(async move {
                        let task = tokio::task::id();
                        process::transfer(&dir, &job, |event| {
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
                    if let Some(id)=id && let Some(j)=self.jobs.iter().find(|j|j.id==id)
                        && j.state==State::Completed && !j.format.audio && j.thumbnail.as_os_str().is_empty(){
                        let dir=self.settings.binaries.clone();let cache=self.cache.clone();let path=j.file.clone();
                        posters.spawn(async move{(id,process::poster(&dir,&path,&cache).await)});
                    }
                }
                Some(result)=posters.join_next(),if !posters.is_empty()=>{
                    if let Ok((id,Some(path)))=result && let Some(job)=self.jobs.iter_mut().find(|j|j.id==id){
                        job.thumbnail=path;self.publish(id);
                    }
                }
                request = requests.recv() => match request {
                    Ok(Request::Quit) | Err(_) => break,
                    Ok(request) => self.handle(request, &mut next).await,
                }
            }
        }
        if let Some(h) = self.lookup {
            h.abort();
            let _ = h.await;
        }
        tasks.shutdown().await;
        posters.shutdown().await;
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
        let (events, rx) = async_channel::unbounded();
        let mut worker = Worker {
            store,
            settings,
            cache: root.clone(),
            jobs: vec![Job {
                id: 1,
                state: State::Downloading,
                ..Default::default()
            }],
            events,
            running: HashMap::new(),
            lookup: None,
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
        assert_eq!(worker.jobs[0].state, State::Downloading);
        assert_eq!(worker.running.len(), 1);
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
    #[ignore = "requires access to the Creative Commons Elephants Dream item on Internet Archive"]
    async fn archive_media() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-archive-{}", std::process::id()));
        let dir = PathBuf::new();
        let media =
            process::inspect(&dir, "https://archive.org/details/ElephantsDream".into()).await?;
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
        let path = process::download(&dir, &job, &tx).await?;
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
    #[tokio::test]
    #[ignore = "requires the local server from scripts/smoke.sh"]
    async fn local_media_queue() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-queue-{}", std::process::id()));
        let (store, mut settings, _) = Store::open(root.clone(), root.join("output"))?;
        settings.limit = 2;
        settings.notifications = false;
        let media =
            process::inspect(&PathBuf::new(), "http://127.0.0.1:18372/slow.mp4".into()).await?;
        let (tx, requests) = async_channel::unbounded();
        let (events, rx) = async_channel::unbounded();
        let worker = tokio::spawn(
            Worker {
                store,
                settings: settings.clone(),
                cache: root.join("cache"),
                jobs: vec![],
                events,
                running: HashMap::new(),
                lookup: None,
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
                        queued |= j.id == 3
                            && j.state == State::Queued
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
    #[ignore = "requires the local server from scripts/smoke.sh"]
    async fn local_media() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clipx-media-{}", std::process::id()));
        let dir = PathBuf::new();
        let m = process::inspect(&dir, "http://127.0.0.1:18372/sample.mp4".into()).await?;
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
                assert!(process::poster(&dir, &path, &root).await.is_some());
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
        let dash = process::inspect(&dir, m.url.replace("sample.mp4", "stream.mpd")).await?;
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
}
