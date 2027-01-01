//! A loopback HTTP proxy that only connects to public addresses.
//!
//! Checking a URL before handing it to yt-dlp is not enough: a site can redirect to a
//! local address, or its name can resolve differently a moment later (DNS rebinding).
//! Downloads requested through the API therefore go through this proxy, which resolves
//! every destination itself and connects to the very address it checked.

use clipx_core::downloads::is_public_ip;
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};

const MAX_HEAD: usize = 32 * 1024;
const MAX_CONNECTIONS: usize = 128;

/// Stops with everything it is relaying when dropped.
pub(crate) struct Guard {
    address: SocketAddr,
    task: JoinHandle<()>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Guard {
    pub(crate) async fn start() -> io::Result<Self> {
        Self::allowing(is_public_ip).await
    }

    async fn allowing(allow: fn(IpAddr) -> bool) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let task = tokio::spawn(async move {
            // Owned by this task, so aborting it also ends the connections.
            let mut connections = JoinSet::new();
            loop {
                let Ok((client, _)) = listener.accept().await else {
                    return;
                };
                while connections.try_join_next().is_some() {}
                if connections.len() < MAX_CONNECTIONS {
                    connections.spawn(async move {
                        let _ = relay(client, allow).await;
                    });
                }
            }
        });
        Ok(Self { address, task })
    }

    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.address)
    }
}

/// The request to make: where to, and what to send there first.
struct Target {
    host: String,
    port: u16,
    /// `None` for `CONNECT`, which sends nothing of its own.
    head: Option<String>,
}

fn split_authority(authority: &str, default_port: u16) -> Option<(String, u16)> {
    if authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port.parse().ok()?),
        _ => (authority, default_port),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (!host.is_empty()).then(|| (host.to_owned(), port))
}

fn parse(head: &str) -> Option<Target> {
    let mut lines = head.split("\r\n");
    let mut request = lines.next()?.split(' ');
    let (method, uri, version) = (request.next()?, request.next()?, request.next()?);
    if method == "CONNECT" {
        let (host, port) = split_authority(uri, 443)?;
        return Some(Target {
            host,
            port,
            head: None,
        });
    }
    let rest = uri.strip_prefix("http://")?;
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(cut);
    let (host, port) = split_authority(authority, 80)?;
    let slash = if path.starts_with('/') { "" } else { "/" };
    let mut forwarded = format!("{method} {slash}{path} {version}\r\n");
    for line in lines.filter(|line| !line.is_empty()) {
        let name = line.split(':').next().unwrap_or_default();
        if !name.eq_ignore_ascii_case("connection")
            && !name.to_ascii_lowercase().starts_with("proxy-")
        {
            forwarded.push_str(line);
            forwarded.push_str("\r\n");
        }
    }
    // One request per connection: the next one may be for another host.
    forwarded.push_str("Connection: close\r\n\r\n");
    Some(Target {
        host,
        port,
        head: Some(forwarded),
    })
}

/// Connects to `host` only if every address it resolves to is allowed.
async fn connect(host: &str, port: u16, allow: fn(IpAddr) -> bool) -> io::Result<TcpStream> {
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port)).await?.collect();
    if addresses.is_empty() || !addresses.iter().all(|a| allow(a.ip())) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    TcpStream::connect(addresses.as_slice()).await
}

async fn relay(mut client: TcpStream, allow: fn(IpAddr) -> bool) -> io::Result<()> {
    let mut buffer = Vec::new();
    let end = loop {
        if let Some(at) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        if buffer.len() > MAX_HEAD || client.read_buf(&mut buffer).await? == 0 {
            return Ok(());
        }
    };
    let Some(target) = std::str::from_utf8(&buffer[..end]).ok().and_then(parse) else {
        return refuse(&mut client, "400 Bad Request").await;
    };
    let mut server = match connect(&target.host, target.port, allow).await {
        Ok(server) => server,
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
            tracing::warn!("Blocked a request to a non-public address");
            return refuse(&mut client, "403 Forbidden").await;
        }
        Err(_) => return refuse(&mut client, "502 Bad Gateway").await,
    };
    match &target.head {
        Some(head) => server.write_all(head.as_bytes()).await?,
        None => {
            client
                .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                .await?
        }
    }
    server.write_all(&buffer[end..]).await?;
    tokio::io::copy_bidirectional(&mut client, &mut server).await?;
    Ok(())
}

async fn refuse(client: &mut TcpStream, status: &str) -> io::Result<()> {
    let answer = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    client.write_all(answer.as_bytes()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn answer(proxy: &Guard, request: String) -> String {
        let mut stream = TcpStream::connect(proxy.address).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply).await;
        String::from_utf8_lossy(&reply).into_owned()
    }

    /// Stands for a service on this computer; records what reaches it.
    async fn local_service() -> (u16, JoinHandle<String>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = vec![0; 1024];
            let read = stream.read(&mut head).await.unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nsecret")
                .await
                .unwrap();
            String::from_utf8_lossy(&head[..read]).into_owned()
        });
        (port, seen)
    }

    #[tokio::test]
    async fn local_destinations_are_refused() {
        let proxy = Guard::start().await.unwrap();
        let (port, _seen) = local_service().await;
        for request in [
            format!("GET http://127.0.0.1:{port}/ HTTP/1.1\r\n\r\n"),
            format!("GET http://localhost:{port}/ HTTP/1.1\r\n\r\n"),
            format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n"),
            format!("CONNECT [::1]:{port} HTTP/1.1\r\n\r\n"),
            "CONNECT 169.254.169.254:80 HTTP/1.1\r\n\r\n".into(),
        ] {
            let reply = answer(&proxy, request.clone()).await;
            assert!(reply.starts_with("HTTP/1.1 403"), "{request} -> {reply}");
        }
    }

    #[tokio::test]
    async fn allowed_requests_are_relayed() {
        let proxy = Guard::allowing(|_| true).await.unwrap();
        let (port, seen) = local_service().await;
        let request = format!(
            "GET http://127.0.0.1:{port}/a?b HTTP/1.1\r\nHost: x\r\nProxy-Connection: keep-alive\r\n\r\n"
        );
        assert!(answer(&proxy, request).await.ends_with("secret"));
        assert_eq!(
            seen.await.unwrap(),
            "GET /a?b HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        );
    }
}
