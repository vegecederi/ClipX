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
pub fn executable(dir: &Path, name: &str) -> PathBuf {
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
pub fn command(dir: &Path, name: &str) -> Command {
    let mut c = Command::new(executable(dir, name));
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
            [("Show ClipX", TrayEvent::Show), ("Quit", TrayEvent::Quit)]
                .into_iter()
                .map(|(label, ev)| {
                    StandardItem {
                        label: label.into(),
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
