//! Lifecycle of the HTTP server.

use crate::{ApiState, router};
use axum::serve::Listener;
use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    runtime::Handle,
    sync::{OwnedSemaphorePermit, Semaphore, oneshot},
    task::JoinHandle,
};

/// How long requests in flight may take to finish on shutdown.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);

/// A running server. Dropping it also asks the server to stop.
pub struct ApiServer {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<io::Result<()>>,
}

/// Binds the loopback interface and serves in the background. Port 0 picks a free port.
///
/// Fails if the port cannot be bound, so the caller can report it.
pub async fn start(port: u16, state: ApiState) -> io::Result<ApiServer> {
    // Always loopback: exposing the API to the network is deliberately not configurable.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let address = listener.local_addr()?;
    let (stop, stopped) = oneshot::channel::<()>();
    let app = router(state.clone());
    let task = Handle::current().spawn(async move {
        axum::serve(Bounded::new(listener), app)
            .with_graceful_shutdown(async move {
                // Also resolves when the server is dropped.
                let _ = stopped.await;
                // Event streams never end by themselves.
                state.close_streams();
            })
            .await
    });
    tracing::info!(%address, "ClipX API listening");
    Ok(ApiServer {
        address,
        stop,
        task,
    })
}

/// Open connections beyond this wait in the system's backlog.
const MAX_CONNECTIONS: usize = 64;

struct Bounded {
    listener: TcpListener,
    slots: Arc<Semaphore>,
}

impl Bounded {
    fn new(listener: TcpListener) -> Self {
        Self {
            listener,
            slots: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
        }
    }
}

/// A connection holding its slot until it is closed.
struct Counted {
    stream: TcpStream,
    _slot: OwnedSemaphorePermit,
}

impl Listener for Bounded {
    type Io = Counted;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Counted, SocketAddr) {
        let slot = self.slots.clone().acquire_owned().await;
        let slot = slot.expect("the semaphore is never closed");
        // Axum's implementation retries the errors that accepting can produce.
        let (stream, address) = Listener::accept(&mut self.listener).await;
        (
            Counted {
                stream,
                _slot: slot,
            },
            address,
        )
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

impl AsyncRead for Counted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buffer)
    }
}

impl AsyncWrite for Counted {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, data)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

impl ApiServer {
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Resolves if the server ends by itself. The server must be dropped afterwards.
    pub(crate) async fn stopped(&mut self) {
        let _ = (&mut self.task).await;
    }

    /// Stops accepting connections and waits for requests in flight, up to a limit.
    pub async fn shutdown(mut self) {
        let _ = self.stop.send(());
        match tokio::time::timeout(SHUTDOWN_GRACE, &mut self.task).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(err))) => tracing::warn!(%err, "ClipX API stopped with an error"),
            Ok(Err(err)) => tracing::warn!(%err, "ClipX API task failed"),
            Err(_) => self.task.abort(),
        }
    }
}
