//! Native text clipboard access. Call only on a worker thread.

/// Read the current text, returning an empty string on failure or cancellation.
pub fn read_clipboard_text(cancelled: impl Fn() -> bool) -> String {
    if cancelled() {
        return String::new();
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        use wl_clipboard_rs::paste::{ClipboardType, Error, MimeType, Seat, get_contents};
        match get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Text) {
            Ok((pipe, _)) => return read_pipe(pipe, cancelled),
            // Compositors without data-control (including GNOME) can
            // expose the clipboard through XWayland instead.
            Err(Error::MissingProtocol { .. }) if std::env::var_os("DISPLAY").is_some() => {}
            Err(_) => return String::new(),
        }
    }
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn read_pipe(
    mut pipe: impl std::io::Read + std::os::fd::AsFd,
    cancelled: impl Fn() -> bool,
) -> String {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use std::time::{Duration, Instant};

    // A producer may keep the pipe open indefinitely, even after writing
    // part of the text. Never apply a partial URL or wait for EOF forever.
    let started = Instant::now();
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    while started.elapsed() < Duration::from_secs(2) && !cancelled() {
        let mut fds = [PollFd::new(&pipe, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        };
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) => continue,
            Ok(_) => {}
            Err(_) => break,
        }
        match pipe.read(&mut buffer) {
            Ok(0) => return String::from_utf8(bytes).unwrap_or_default(),
            Ok(n) if bytes.len() + n <= 1024 * 1024 => bytes.extend_from_slice(&buffer[..n]),
            _ => break,
        }
    }
    String::new()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_complete_text_only() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"https://example.org").unwrap();
        drop(writer);
        assert_eq!(read_pipe(reader, || false), "https://example.org");
    }

    #[test]
    fn cancels_stalled_transfer_without_returning_partial_text() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"https://example").unwrap();
        let start = std::time::Instant::now();
        assert!(read_pipe(reader, || start.elapsed().as_millis() > 75).is_empty());
        assert!(start.elapsed().as_secs() < 1);
    }
}
