mod clipboard;
pub use clipboard::read_clipboard_text;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::{Child, Command};

/// Converts a UTC Unix timestamp (seconds) into a pseudo-Unix timestamp shifted by the
/// system's local timezone offset (including DST rules for that timestamp).
/// Use strictly for display and calendar-day grouping; keep stored timestamps in UTC.
pub fn utc_to_local_secs(utc_secs: i64) -> i64 {
    #[cfg(unix)]
    {
        let t = utc_secs as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let res = unsafe { libc::localtime_r(&t, &mut tm) };
        if res.is_null() {
            return utc_secs;
        }
        utc_secs.saturating_add(tm.tm_gmtoff as i64)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{
            FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
        };
        const WINDOWS_TICK_DIFF: i64 = 11_644_473_600;
        const TICKS_PER_SEC: i64 = 10_000_000;
        let Some(ticks) = utc_secs
            .checked_add(WINDOWS_TICK_DIFF)
            .and_then(|s| s.checked_mul(TICKS_PER_SEC))
            .filter(|&v| v >= 0)
        else {
            return utc_secs;
        };
        let ft_utc = FILETIME {
            dwLowDateTime: (ticks as u64) as u32,
            dwHighDateTime: ((ticks as u64) >> 32) as u32,
        };
        unsafe {
            let mut st_utc: SYSTEMTIME = std::mem::zeroed();
            if FileTimeToSystemTime(&ft_utc, &mut st_utc) == 0 {
                return utc_secs;
            }
            let mut st_local: SYSTEMTIME = std::mem::zeroed();
            if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &st_utc, &mut st_local) == 0 {
                return utc_secs;
            }
            let mut ft_local: FILETIME = std::mem::zeroed();
            if SystemTimeToFileTime(&st_local, &mut ft_local) == 0 {
                return utc_secs;
            }
            let local_ticks =
                ((ft_local.dwHighDateTime as u64) << 32) | (ft_local.dwLowDateTime as u64);
            (local_ticks as i64 / TICKS_PER_SEC) - WINDOWS_TICK_DIFF
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        utc_secs
    }
}

/// Performs one-time platform initialization (e.g. AppUserModelID on Windows, process name on Linux).
pub fn init_platform() {
    #[cfg(target_os = "linux")]
    {
        unsafe {
            libc::prctl(libc::PR_SET_NAME, c"ClipX".as_ptr(), 0, 0, 0);
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let id: Vec<u16> = "vegecederi.ClipX\0".encode_utf16().collect();
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
        }
    }
}

/// Opens the native Win32 window system menu (Restore/Move/Size/Minimize/Maximize/Close)
/// at the current cursor position on Windows. Returns `true` if handled natively.
pub fn show_native_window_menu_at_cursor() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnableMenuItem, GetCursorPos, GetForegroundWindow, GetSystemMenu, IsZoomed,
            MF_BYCOMMAND, MF_DISABLED, MF_ENABLED, MF_GRAYED, PostMessageW, SC_MAXIMIZE, SC_MOVE,
            SC_RESTORE, SC_SIZE, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
            TrackPopupMenuEx, WM_SYSCOMMAND,
        };
        unsafe {
            let mut hwnd = GetActiveWindow();
            if hwnd.is_null() {
                hwnd = GetForegroundWindow();
            }
            if hwnd.is_null() {
                return false;
            }
            let hmenu = GetSystemMenu(hwnd, 0);
            if hmenu.is_null() {
                return false;
            }
            let zoomed = IsZoomed(hwnd) != 0;
            EnableMenuItem(
                hmenu,
                SC_RESTORE,
                MF_BYCOMMAND
                    | if zoomed {
                        MF_ENABLED
                    } else {
                        MF_GRAYED | MF_DISABLED
                    },
            );
            EnableMenuItem(
                hmenu,
                SC_MAXIMIZE,
                MF_BYCOMMAND
                    | if zoomed {
                        MF_GRAYED | MF_DISABLED
                    } else {
                        MF_ENABLED
                    },
            );
            EnableMenuItem(
                hmenu,
                SC_MOVE,
                MF_BYCOMMAND
                    | if zoomed {
                        MF_GRAYED | MF_DISABLED
                    } else {
                        MF_ENABLED
                    },
            );
            EnableMenuItem(
                hmenu,
                SC_SIZE,
                MF_BYCOMMAND
                    | if zoomed {
                        MF_GRAYED | MF_DISABLED
                    } else {
                        MF_ENABLED
                    },
            );
            let mut pt = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pt) == 0 {
                return false;
            }
            let cmd = TrackPopupMenuEx(
                hmenu,
                TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                hwnd,
                std::ptr::null(),
            );
            if cmd != 0 {
                PostMessageW(hwnd, WM_SYSCOMMAND, cmd as usize, 0);
            }
            true
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
/// Resolves the default downloads root (`Documents/ClipX`) without performing filesystem I/O.
pub fn default_downloads_dir() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_default();
    dirs::document_dir()
        .or_else(dirs::download_dir)
        .unwrap_or_else(|| home.join("Documents"))
        .join("ClipX")
}

/// Resolves the default converted media folder (`Documents/ClipX/Converted`) without I/O.
pub fn default_converted_dir() -> PathBuf {
    default_downloads_dir().join("Converted")
}

/// Resolves the default compressed media folder (`Documents/ClipX/Compressed`) without I/O.
pub fn default_compressed_dir() -> PathBuf {
    default_downloads_dir().join("Compressed")
}

pub fn directories() -> (PathBuf, PathBuf) {
    static INIT_DOCS: std::sync::Once = std::sync::Once::new();
    let home = dirs::home_dir().unwrap_or_default();
    let docs_root = default_downloads_dir();
    INIT_DOCS.call_once(|| {
        let _ = std::fs::create_dir_all(&docs_root);
    });
    (
        dirs::data_local_dir()
            .unwrap_or_else(|| home.clone())
            .join("clipx"),
        docs_root,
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
/// Updates to the app-bundled yt-dlp live in the user's data directory. The
/// app version scopes the override so a new installer starts with its own bundle.
pub fn bundled_ytdlp_update_path(dir: &Path, override_path: &Path) -> Option<PathBuf> {
    if !dir.as_os_str().is_empty() || !override_path.as_os_str().is_empty() {
        return None;
    }
    let name = format!("yt-dlp{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::current_exe().ok()?;
    if !exe.parent()?.join("bin").join(&name).is_file() {
        return None;
    }
    Some(
        dirs::data_local_dir()
            .or_else(dirs::home_dir)?
            .join("clipx")
            .join("tool-updates")
            .join(clipx_core::APP_VERSION_SEMVER)
            .join(name),
    )
}

pub fn executable_with_override(dir: &Path, override_path: &Path, name: &str) -> PathBuf {
    if !override_path.as_os_str().is_empty() {
        return override_path.to_path_buf();
    }
    if name == "yt-dlp"
        && let Some(updated) = bundled_ytdlp_update_path(dir, override_path)
        && updated.is_file()
    {
        return updated;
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

/// Detects an installed or bundled JavaScript runtime compatible with yt-dlp's EJS
/// challenge solver, preferring Deno as recommended by yt-dlp, then Node.js, Bun, and QuickJS.
pub fn detect_js_runtime(dir: &Path) -> Option<(&'static str, PathBuf)> {
    let candidates: &[(&str, &str)] = &[
        ("deno", "deno"),
        ("node", "node"),
        ("bun", "bun"),
        ("quickjs", "qjs"),
    ];
    for &(runtime, bin) in candidates {
        if let Some(p) = resolve_executable_path(dir, Path::new(""), bin) {
            return Some((runtime, p));
        }
        // Also check common per-user Deno installation directory (~/.deno/bin/deno).
        if runtime == "deno" {
            let exe = format!("deno{}", std::env::consts::EXE_SUFFIX);
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
            if let Some(home) = home {
                let p = PathBuf::from(home).join(".deno").join("bin").join(exe);
                if p.is_file() {
                    return Some((runtime, p));
                }
            }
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
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &id.to_string()])
                    .creation_flags(0x08000000)
                    .status();
            }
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
/// Single entry point for playing a local media file.
/// Currently delegates to the OS default player; structured as a single hook
/// so a future built-in ClipX player can replace or supplement it cleanly.
pub fn play_media(path: PathBuf) {
    open(path);
}
/// Payload for a native OS desktop notification.
#[derive(Debug, Clone)]
pub struct NativeNotification {
    pub title: String,
    pub body: String,
    pub open_path: Option<PathBuf>,
    pub open_folder: Option<PathBuf>,
    pub open_file_label: Option<String>,
    pub open_folder_label: Option<String>,
}

/// Sends a native desktop notification synchronously and returns the backend error, if any.
pub fn send_native_notification_blocking(
    payload: NativeNotification,
    wait_for_actions: bool,
) -> Result<(), String> {
    let mut n = notify_rust::Notification::new();
    n.appname("ClipX")
        .summary(&payload.title)
        .body(&payload.body)
        .icon("clipx");
    #[cfg(target_os = "windows")]
    {
        n.app_id("vegecederi.ClipX");
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let has_actions = wait_for_actions
            && (payload.open_path.is_some() && payload.open_file_label.is_some()
                || payload.open_folder.is_some() && payload.open_folder_label.is_some());
        if has_actions {
            if let (Some(_), Some(label)) = (&payload.open_path, &payload.open_file_label) {
                n.action("open-file", label);
            }
            if let (Some(_), Some(label)) = (&payload.open_folder, &payload.open_folder_label) {
                n.action("open-folder", label);
            }
        }
        let handle = n.show().map_err(|e| e.to_string())?;
        if has_actions {
            handle.wait_for_action(|action| match action {
                "open-file" => {
                    if let Some(ref p) = payload.open_path {
                        open(p.clone());
                    }
                }
                "open-folder" => {
                    if let Some(ref f) = payload.open_folder {
                        open(f.clone());
                    }
                }
                _ => {}
            });
        }
        Ok(())
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        let _ = wait_for_actions;
        n.show().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Sends a native desktop notification on a background thread without blocking
/// the UI. Logs backend errors instead of silently discarding them.
pub fn notify(title: String, message: String) {
    notify_rich(NativeNotification {
        title,
        body: message,
        open_path: None,
        open_folder: None,
        open_file_label: None,
        open_folder_label: None,
    });
}

pub fn notify_rich(payload: NativeNotification) {
    std::thread::spawn(move || {
        let title = payload.title.clone();
        if let Err(err) = send_native_notification_blocking(payload, true) {
            tracing::warn!(%err, %title, "Native desktop notification failed");
        } else {
            tracing::debug!(%title, "Native desktop notification delivered");
        }
    });
}
#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    Show,
    SmartDownload,
    CustomDownload,
    Settings,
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
            let item = |key: &str, ev: TrayEvent| -> ksni::MenuItem<Self> {
                StandardItem {
                    label: clipx_core::i18n::t(key),
                    activate: Box::new(move |t: &mut Self| {
                        let _ = t.0.try_send(ev);
                    }),
                    ..Default::default()
                }
                .into()
            };
            vec![
                item("tray-show", TrayEvent::Show),
                item("action-smart-download", TrayEvent::SmartDownload),
                item("action-custom-download", TrayEvent::CustomDownload),
                item("nav-settings", TrayEvent::Settings),
                ksni::MenuItem::Separator,
                item("tray-quit", TrayEvent::Quit),
            ]
        }
    }
    match Tray(tx).spawn().await {
        Ok(_handle) => std::future::pending::<()>().await,
        Err(e) => eprintln!("StatusNotifier unavailable: {e}"),
    }
}

#[cfg(target_os = "windows")]
pub async fn tray(tx: async_channel::Sender<TrayEvent>) {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW, MF_SEPARATOR,
        MF_STRING, MSG, RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_APP,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    const TRAY_MSG: u32 = WM_APP + 1;
    const CMD_SHOW: u32 = 1001;
    const CMD_SMART: u32 = 1002;
    const CMD_CUSTOM: u32 = 1003;
    const CMD_SETTINGS: u32 = 1004;
    const CMD_QUIT: u32 = 1005;
    static TRAY_TX: OnceLock<async_channel::Sender<TrayEvent>> = OnceLock::new();
    let _ = TRAY_TX.set(tx);

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == TRAY_MSG {
            let ev = (lparam & 0xffff) as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                if let Some(tx) = TRAY_TX.get() {
                    let _ = tx.try_send(TrayEvent::Show);
                }
                return 0;
            }
            if ev == WM_RBUTTONUP {
                unsafe {
                    let hmenu = CreatePopupMenu();
                    if !hmenu.is_null() {
                        let to_wide = |key: &str| -> Vec<u16> {
                            format!("{}\0", clipx_core::i18n::t(key))
                                .encode_utf16()
                                .collect()
                        };
                        let show_w = to_wide("tray-show");
                        let smart_w = to_wide("action-smart-download");
                        let custom_w = to_wide("action-custom-download");
                        let settings_w = to_wide("nav-settings");
                        let quit_w = to_wide("tray-quit");
                        AppendMenuW(hmenu, MF_STRING, CMD_SHOW as usize, show_w.as_ptr());
                        AppendMenuW(hmenu, MF_STRING, CMD_SMART as usize, smart_w.as_ptr());
                        AppendMenuW(hmenu, MF_STRING, CMD_CUSTOM as usize, custom_w.as_ptr());
                        AppendMenuW(hmenu, MF_STRING, CMD_SETTINGS as usize, settings_w.as_ptr());
                        AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
                        AppendMenuW(hmenu, MF_STRING, CMD_QUIT as usize, quit_w.as_ptr());
                        let mut pt = POINT { x: 0, y: 0 };
                        GetCursorPos(&mut pt);
                        SetForegroundWindow(hwnd);
                        let cmd = TrackPopupMenuEx(
                            hmenu,
                            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            pt.x,
                            pt.y,
                            hwnd,
                            std::ptr::null(),
                        ) as u32;
                        DestroyMenu(hmenu);
                        if let Some(tx) = TRAY_TX.get() {
                            match cmd {
                                CMD_SHOW => {
                                    let _ = tx.try_send(TrayEvent::Show);
                                }
                                CMD_SMART => {
                                    let _ = tx.try_send(TrayEvent::SmartDownload);
                                }
                                CMD_CUSTOM => {
                                    let _ = tx.try_send(TrayEvent::CustomDownload);
                                }
                                CMD_SETTINGS => {
                                    let _ = tx.try_send(TrayEvent::Settings);
                                }
                                CMD_QUIT => {
                                    let _ = tx.try_send(TrayEvent::Quit);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                return 0;
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    std::thread::spawn(move || unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "ClipXTrayWindow\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            eprintln!("Windows tray window creation failed");
            return;
        }
        let mut hicon = LoadIconW(hinstance, std::ptr::without_provenance::<u16>(1));
        if hicon.is_null() {
            hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = TRAY_MSG;
        nid.hIcon = hicon;
        let tip: Vec<u16> = "ClipX\0".encode_utf16().collect();
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);
        if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
            eprintln!("Windows Shell_NotifyIconW(NIM_ADD) failed");
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    });
    std::future::pending::<()>().await;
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

    #[test]
    fn utc_to_local_secs_returns_plausible_offset() {
        let sample = 1_797_897_600_i64; // 2026-12-22 00:00:00 UTC
        let local = utc_to_local_secs(sample);
        // Valid civil timezones on Earth fall within UTC-12..=UTC+14.
        let offset = local - sample;
        assert!(
            (-12 * 3600..=14 * 3600).contains(&offset),
            "Unexpected timezone offset: {offset}s"
        );
    }

    #[test]
    fn detects_bundled_deno_before_other_js_runtimes() {
        let dir = std::env::temp_dir().join(format!("clipx-jsrt-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let node = dir.join(format!("node{}", std::env::consts::EXE_SUFFIX));
        let deno = dir.join(format!("deno{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&node, b"stub").unwrap();
        assert_eq!(detect_js_runtime(&dir).map(|(r, _)| r), Some("node"));
        std::fs::write(&deno, b"stub").unwrap();
        assert_eq!(detect_js_runtime(&dir).map(|(r, _)| r), Some("deno"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
