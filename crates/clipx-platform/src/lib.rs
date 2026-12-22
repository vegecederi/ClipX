use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::{Child, Command};
pub fn directories() -> (PathBuf, PathBuf) {
    let home = dirs::home_dir().unwrap_or_default();
    (
        dirs::data_local_dir()
            .unwrap_or_else(|| home.clone())
            .join("clipx"),
        dirs::download_dir().unwrap_or_else(|| home.join("Downloads")),
    )
}
pub fn logs_dir() -> PathBuf {
    let dir = directories().0.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
pub fn display_backend() -> String {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
            return "Wayland".into();
        }
        if std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()) {
            return "X11".into();
        }
        "Linux (headless)".into()
    }
    #[cfg(target_os = "windows")]
    {
        "Win32".into()
    }
    #[cfg(target_os = "macos")]
    {
        "Cocoa".into()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        "Unknown".into()
    }
}
pub fn executable(dir: &Path, name: &str) -> PathBuf {
    executable_with_override(dir, Path::new(""), name)
}
pub fn executable_with_override(dir: &Path, override_path: &Path, name: &str) -> PathBuf {
    if !override_path.as_os_str().is_empty() {
        return override_path.to_path_buf();
    }
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if !dir.as_os_str().is_empty() {
        return dir.join(name);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let bundled = parent.join("bin").join(&name);
        if bundled.is_file() {
            return bundled;
        }
    }
    name.into()
}
pub fn resolve_executable_path(dir: &Path, override_path: &Path, name: &str) -> Option<PathBuf> {
    let candidate = executable_with_override(dir, override_path, name);
    if candidate.components().count() > 1 {
        return candidate.is_file().then_some(candidate);
    }
    let path_var = std::env::var_os("PATH")?;
    for entry in std::env::split_paths(&path_var) {
        let full = entry.join(&candidate);
        if full.is_file() {
            return Some(full);
        }
    }
    None
}
pub fn is_system_managed_binary(path: &Path) -> bool {
    #[cfg(unix)]
    {
        let s = path.to_string_lossy();
        s.starts_with("/usr/bin/")
            || s.starts_with("/usr/sbin/")
            || s.starts_with("/bin/")
            || s.starts_with("/sbin/")
            || s.starts_with("/usr/lib/")
            || s.starts_with("/nix/store/")
            || s.starts_with("/snap/")
            || s.starts_with("/app/bin/")
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}
pub fn command(dir: &Path, name: &str) -> Command {
    command_with_override(dir, Path::new(""), name)
}
pub fn command_with_override(dir: &Path, override_path: &Path, name: &str) -> Command {
    let mut c = Command::new(executable_with_override(dir, override_path, name));
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    c.process_group(0);
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    c
}
pub fn move_to_trash(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(status) = std::process::Command::new("gio")
            .arg("trash")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && status.success()
        {
            return Ok(());
        }
        if let Ok(status) = std::process::Command::new("kioclient")
            .arg("move")
            .arg(path)
            .arg("trash:/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && status.success()
        {
            return Ok(());
        }
    }
    std::fs::remove_file(path)
}
/// The parent has exited but descendants still own its inherited pipe handles.
pub fn kill_inherited_group(group: Option<u32>) {
    #[cfg(unix)]
    if let Some(id) = group {
        // command() creates a process group whose ID equals the original PID.
        unsafe {
            libc::kill(-(id as i32), libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    let _ = group;
}
pub struct Process(pub Child);
impl Drop for Process {
    fn drop(&mut self) {
        if let Some(id) = self.0.id() {
            #[cfg(unix)]
            // Each command starts its own process group. A live child still owns its PID.
            unsafe {
                libc::kill(-(id as i32), libc::SIGKILL);
            }
            #[cfg(windows)]
            let _ = std::process::Command::new("taskkill")
                .args(["/T", "/F", "/PID", &id.to_string()])
                .status();
            let _ = self.0.start_kill();
        }
    }
}
pub fn open(path: PathBuf) {
    std::thread::spawn(move || {
        if let Err(e) = open::that(path) {
            eprintln!("{e}")
        }
    });
}
pub fn notify(title: String, message: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .appname("ClipX")
            .summary(&title)
            .body(&message)
            .show();
    });
}
#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    Show,
    Quit,
}
#[cfg(target_os = "linux")]
pub async fn tray(tx: async_channel::Sender<TrayEvent>) {
    use ksni::{TrayMethods, menu::StandardItem};
    struct Tray(async_channel::Sender<TrayEvent>);
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "clipx".into()
        }
        fn title(&self) -> String {
            "ClipX".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let mut data = include_bytes!("../../../assets/tray.rgba").to_vec();
            for rgba in data.as_chunks_mut::<4>().0 {
                rgba.rotate_right(1)
            }
            vec![ksni::Icon {
                width: 32,
                height: 32,
                data,
            }]
        }
        fn activate(&mut self, _: i32, _: i32) {
            let _ = self.0.try_send(TrayEvent::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            [
                (clipx_core::i18n::t("tray-show"), TrayEvent::Show),
                (clipx_core::i18n::t("tray-quit"), TrayEvent::Quit),
            ]
            .into_iter()
            .map(|(label, ev)| {
                StandardItem {
                    label,
                    activate: Box::new(move |t: &mut Self| {
                        let _ = t.0.try_send(ev);
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect()
        }
    }
    match Tray(tx).spawn().await {
        Ok(_handle) => std::future::pending::<()>().await,
        Err(e) => eprintln!("StatusNotifier unavailable: {e}"),
    }
}

/// Guards the single-instance IPC endpoint and cleans it up on exit.
pub struct InstanceGuard {
    path: PathBuf,
}
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub enum SingleInstance {
    /// Another instance is already running and has been signaled to show its window.
    ActivatedExisting,
    /// This process is the primary instance; listen on `rx` for future activation requests.
    Primary {
        guard: InstanceGuard,
        rx: async_channel::Receiver<TrayEvent>,
    },
}

fn instance_endpoint_path(data_dir: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
            && !runtime_dir.is_empty()
        {
            return PathBuf::from(runtime_dir).join("clipx.sock");
        }
        data_dir.join("clipx.sock")
    }
    #[cfg(not(unix))]
    {
        data_dir.join("clipx.port")
    }
}

/// Acquires single-instance ownership or signals an existing instance to present its window.
pub fn acquire_single_instance(
    rt: &tokio::runtime::Runtime,
    data_dir: &Path,
) -> std::io::Result<SingleInstance> {
    let _ = std::fs::create_dir_all(data_dir);
    let path = instance_endpoint_path(data_dir);
    acquire_single_instance_at(rt, path)
}

pub fn acquire_single_instance_at(
    rt: &tokio::runtime::Runtime,
    path: PathBuf,
) -> std::io::Result<SingleInstance> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        if let Ok(mut stream) = UnixStream::connect(&path) {
            let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
            if stream.write_all(b"SHOW\n").is_ok() {
                return Ok(SingleInstance::ActivatedExisting);
            }
        }
        // Stale socket from an unexpected termination; safe to remove.
        let _ = std::fs::remove_file(&path);
        let listener = {
            let _enter = rt.enter();
            tokio::net::UnixListener::bind(&path)?
        };
        let (tx, rx) = async_channel::unbounded();
        rt.spawn(async move {
            use tokio::io::AsyncReadExt;
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 32];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if n == 0 || buf[..n].starts_with(b"SHOW") {
                    let _ = tx.try_send(TrayEvent::Show);
                }
            }
        });
        Ok(SingleInstance::Primary {
            guard: InstanceGuard { path },
            rx,
        })
    }
    #[cfg(not(unix))]
    {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(port) = text.trim().parse::<u16>()
        {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            if let Ok(mut stream) =
                TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(500))
            {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(500)));
                if stream.write_all(b"CLIPX_SHOW\n").is_ok() {
                    let mut reply = [0u8; 8];
                    if stream
                        .read(&mut reply)
                        .is_ok_and(|n| &reply[..n] == b"OK\n")
                    {
                        return Ok(SingleInstance::ActivatedExisting);
                    }
                }
            }
        }
        let listener = {
            let _enter = rt.enter();
            std::net::TcpListener::bind("127.0.0.1:0")?
        };
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        std::fs::write(&path, port.to_string())?;
        let listener = {
            let _enter = rt.enter();
            tokio::net::TcpListener::from_std(listener)?
        };
        let (tx, rx) = async_channel::unbounded();
        rt.spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 32];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                if buf[..n].starts_with(b"CLIPX_SHOW") {
                    let _ = stream.write_all(b"OK\n").await;
                    let _ = tx.try_send(TrayEvent::Show);
                }
            }
        });
        Ok(SingleInstance::Primary {
            guard: InstanceGuard { path },
            rx,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_signals_existing_and_recovers_stale_socket() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(format!("clipx-ipc-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sock = dir.join("test.sock");

        // Stale file before first start should be recovered cleanly.
        std::fs::write(&sock, b"stale").unwrap();
        let first = acquire_single_instance_at(&rt, sock.clone()).unwrap();
        let (guard, rx) = match first {
            SingleInstance::Primary { guard, rx } => (guard, rx),
            SingleInstance::ActivatedExisting => panic!("Expected primary instance"),
        };

        // Second invocation signals primary and does not take over.
        let second = acquire_single_instance_at(&rt, sock.clone()).unwrap();
        assert!(matches!(second, SingleInstance::ActivatedExisting));
        let ev = rt
            .block_on(async {
                tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await
            })
            .unwrap()
            .unwrap();
        assert!(matches!(ev, TrayEvent::Show));

        drop(guard);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
