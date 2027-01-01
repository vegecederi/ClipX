//! Turns the server on and off while the application runs.
//!
//! The controller owns the server on a background task. Callers on any thread send it the
//! wanted preferences and watch the status it reports, which reflects what actually
//! happened to the socket rather than what was asked for.

use crate::{ApiServer, ApiState, start, token};
use clipx_core::{ApiPrefs, downloads::Downloads, media_ops::MediaOperations};
use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot, watch},
};

/// What the server is doing right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiStatus {
    Disabled,
    Starting,
    Running(SocketAddr),
    Failed(ApiFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiFailure {
    PortInUse(u16),
    Other(String),
}

enum Command {
    Apply(ApiPrefs),
    RegenerateToken(oneshot::Sender<io::Result<()>>),
    Shutdown(oneshot::Sender<()>),
}

/// Cheap to clone; all clones control the same server.
#[derive(Clone)]
pub struct ApiController {
    commands: mpsc::UnboundedSender<Command>,
    status: watch::Receiver<ApiStatus>,
    data_dir: Arc<Path>,
}

impl ApiController {
    /// Starts the controller with the server off. Call [`Self::apply`] to turn it on.
    pub fn spawn(
        runtime: &Handle,
        data_dir: PathBuf,
        downloads: Arc<dyn Downloads>,
        media: Arc<dyn MediaOperations>,
    ) -> Self {
        let data_dir: Arc<Path> = data_dir.into();
        let (commands, received) = mpsc::unbounded_channel();
        let (report, status) = watch::channel(ApiStatus::Disabled);
        let state = ApiState::new("", downloads, media);
        runtime.spawn(run(data_dir.clone(), state, received, report));
        Self {
            commands,
            status,
            data_dir,
        }
    }

    /// Starts, stops or moves the server to match `prefs`. Applying the same preferences
    /// after a failure tries again.
    pub fn apply(&self, prefs: ApiPrefs) {
        let _ = self.commands.send(Command::Apply(prefs));
    }

    pub fn status(&self) -> ApiStatus {
        self.status.borrow().clone()
    }

    /// A receiver that is notified of every status change.
    pub fn subscribe(&self) -> watch::Receiver<ApiStatus> {
        self.status.clone()
    }

    /// The access token, created on first use.
    pub fn token(&self) -> io::Result<String> {
        token::load_or_create(&self.data_dir)
    }

    /// Replaces the token. The previous one stops working immediately.
    pub async fn regenerate_token(&self) -> io::Result<()> {
        let (reply, done) = oneshot::channel();
        let _ = self.commands.send(Command::RegenerateToken(reply));
        done.await.unwrap_or_else(|_| Err(stopped()))
    }

    /// Stops the server and the controller, waiting for requests in flight.
    pub async fn shutdown(&self) {
        let (reply, done) = oneshot::channel();
        if self.commands.send(Command::Shutdown(reply)).is_ok() {
            let _ = done.await;
        }
    }
}

fn stopped() -> io::Error {
    io::Error::other("the API controller has stopped")
}

async fn run(
    data_dir: Arc<Path>,
    state: ApiState,
    mut commands: mpsc::UnboundedReceiver<Command>,
    report: watch::Sender<ApiStatus>,
) {
    let mut server: Option<(u16, ApiServer)> = None;
    loop {
        let command = match server.as_mut() {
            Some((_, running)) => tokio::select! {
                command = commands.recv() => command,
                () = running.stopped() => {
                    server = None;
                    report.send_replace(ApiStatus::Failed(ApiFailure::Other(
                        "the server stopped unexpectedly".into(),
                    )));
                    continue;
                }
            },
            None => commands.recv().await,
        };
        match command {
            Some(Command::Apply(prefs)) => {
                if prefs.enabled && server.as_ref().is_some_and(|(port, _)| *port == prefs.port) {
                    continue;
                }
                if let Some((_, running)) = server.take() {
                    running.shutdown().await;
                }
                if !prefs.enabled {
                    report.send_replace(ApiStatus::Disabled);
                    continue;
                }
                report.send_replace(ApiStatus::Starting);
                let status = match launch(&data_dir, prefs.port, &state).await {
                    Ok(running) => {
                        let address = running.address();
                        server = Some((prefs.port, running));
                        ApiStatus::Running(address)
                    }
                    Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
                        ApiStatus::Failed(ApiFailure::PortInUse(prefs.port))
                    }
                    Err(err) => ApiStatus::Failed(ApiFailure::Other(err.to_string())),
                };
                report.send_replace(status);
            }
            Some(Command::RegenerateToken(reply)) => {
                let result = token::regenerate(&data_dir).map(|token| state.set_token(token));
                let _ = reply.send(result);
            }
            Some(Command::Shutdown(reply)) => {
                if let Some((_, running)) = server.take() {
                    running.shutdown().await;
                }
                report.send_replace(ApiStatus::Disabled);
                let _ = reply.send(());
                return;
            }
            // Every handle was dropped; dropping the server stops it.
            None => return,
        }
    }
}

async fn launch(data_dir: &Path, port: u16, state: &ApiState) -> io::Result<ApiServer> {
    state.set_token(token::load_or_create(data_dir)?);
    start(port, state.clone()).await
}
