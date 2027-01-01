pub mod audio;
mod clipboard;
pub mod diagnostics;
pub mod secrets;
pub mod storage;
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
/// Converts a `0xRRGGBB` color into Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn rgb_u32_to_colorref(rgb_u32: u32) -> u32 {
    let r = (rgb_u32 >> 16) & 0xff;
    let g = (rgb_u32 >> 8) & 0xff;
    let b = rgb_u32 & 0xff;
    (b << 16) | (g << 8) | r
}

/// Syncs the Windows 11 DWM outer frame border color (`DWMWA_BORDER_COLOR`,
/// build 22000+) to match the active Theme Engine palette. Caches the result
/// per `(window_id, hwnd)` so redundant DWM calls are avoided and stale `HWND`
/// reuse never skips a fresh window. Safely returns `false` on Windows 10 and
/// non-Windows platforms.
#[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
pub fn set_window_border_color(window_key: u64, hwnd_raw: isize, rgb_u32: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DwmSetWindowAttribute};

        if hwnd_raw == 0 {
            return false;
        }
        let colorref = rgb_u32_to_colorref(rgb_u32);
        let key = (window_key, hwnd_raw);
        type BorderColorCache = HashMap<(u64, isize), Option<u32>>;
        static CACHE: OnceLock<Mutex<BorderColorCache>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock()
            && let Some(prev) = guard.get(&key)
        {
            match prev {
                None => return false,
                Some(c) if *c == colorref => return true,
                Some(_) => {}
            }
        }
        let hr = unsafe {
            DwmSetWindowAttribute(
                hwnd_raw as _,
                DWMWA_BORDER_COLOR as u32,
                &colorref as *const u32 as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        if let Ok(mut guard) = cache.lock() {
            guard.insert(key, (hr == 0).then_some(colorref));
        }
        hr == 0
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

/// Resolves the default trimmed media folder (`Documents/ClipX/Trimmer`) without I/O.
pub fn default_trimmed_dir() -> PathBuf {
    default_downloads_dir().join("Trimmer")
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
/// Moves one file to the system trash. Unlike [`move_to_trash`] it never deletes for
/// good: where there is no trash to move it to, this fails and the file stays.
pub fn trash_only(path: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let unavailable = || Error::new(ErrorKind::Unsupported, "the system trash is not available");
    if !std::fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(Error::new(ErrorKind::InvalidInput, "not a regular file"));
    }
    #[cfg(target_os = "linux")]
    {
        let run = |program: &str, before: &[&str], after: &[&str]| {
            std::process::Command::new(program)
                .args(before)
                .arg(path)
                .args(after)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        };
        if (run("gio", &["trash"], &[]) || run("kioclient", &["move"], &["trash:/"]))
            && !path.exists()
        {
            return Ok(());
        }
        Err(unavailable())
    }
    #[cfg(target_os = "windows")]
    {
        windows_recycle(path)?;
        if path.exists() {
            return Err(unavailable());
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Err(unavailable())
}
/// Sends a file to the Recycle Bin of a fixed drive. Network and removable drives are
/// refused, as Windows destroys what is deleted there.
#[cfg(target_os = "windows")]
fn windows_recycle(path: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Storage::FileSystem::GetDriveTypeW,
        UI::Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW, SHQUERYRBINFO,
            SHQueryRecycleBinW,
        },
    };
    const DRIVE_FIXED: u32 = 3;
    let unavailable = || Error::new(ErrorKind::Unsupported, "the Recycle Bin is not available");
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    // The shell does not take the verbatim form that canonicalizing gives.
    let verbatim: Vec<u16> = "\\\\?\\".encode_utf16().collect();
    if wide.starts_with(&verbatim) {
        wide.drain(..verbatim.len());
    }
    let (colon, slash) = (u16::from(b':'), u16::from(b'\\'));
    let wild = [u16::from(b'*'), u16::from(b'?'), 0];
    if wide.get(1) != Some(&colon) || wide.iter().any(|c| wild.contains(c)) {
        return Err(unavailable());
    }
    let root = [wide[0], colon, slash, 0];
    let mut bin = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY: `root` is NUL terminated and `bin` has its size set.
    let usable = unsafe {
        GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED
            && SHQueryRecycleBinW(root.as_ptr(), &mut bin) >= 0
    };
    if !usable {
        return Err(unavailable());
    }
    // The list of names ends with an empty one.
    wide.extend([0, 0]);
    // SAFETY: a zeroed structure is valid, and `wide` outlives the call.
    let (code, aborted) = unsafe {
        let mut operation: SHFILEOPSTRUCTW = std::mem::zeroed();
        operation.wFunc = FO_DELETE;
        operation.pFrom = wide.as_ptr();
        // Should Windows be about to destroy the file instead, it says so and waits.
        operation.fFlags =
            (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING)
                as u16;
        let code = SHFileOperationW(&mut operation);
        (code, operation.fAnyOperationsAborted != 0)
    };
    if code != 0 || aborted {
        return Err(unavailable());
    }
    Ok(())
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
/// Opens an external HTTPS URL using the system's default browser handler.
pub fn open_url(url: String) {
    if !url.starts_with("https://") {
        tracing::warn!(%url, "Refused to open non-HTTPS external URL");
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = open::that(url) {
            tracing::warn!(%e, "Failed to open external URL");
        }
    });
}
/// Opens a media source page in the default browser. Unlike [`open_url`], plain HTTP is
/// accepted because user-supplied source URLs may use it; other schemes are refused.
pub fn open_web_url(url: String) {
    let lower = url.trim().to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        tracing::warn!(%url, "Refused to open non-web source URL");
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = open::that(url) {
            tracing::warn!(%e, "Failed to open source URL");
        }
    });
}
/// Single entry point for playing a local media file.
/// Currently delegates to the OS default player; structured as a single hook
/// so a future built-in ClipX player can replace or supplement it cleanly.
pub fn play_media(path: PathBuf) {
    open(path);
}

/// Opens a local media file synchronously and returns the real launch result.
/// Call off the UI render thread so callers can surface pending/error state cleanly.
pub fn play_media_blocking(path: PathBuf) -> Result<(), String> {
    if path.as_os_str().is_empty() || !path.exists() {
        return Err("File not found".to_string());
    }
    open::that(path).map_err(|e| e.to_string())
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
#[derive(Debug, Clone)]
pub enum TrayEvent {
    Show,
    ToggleWindow,
    BatchDownload,
    Converter,
    Compressor,
    Trimmer,
    OpenDownloads,
    CheckUpdates,
    SmartDownload,
    CustomDownload,
    SmartDownloadUrl(String),
    CustomDownloadUrl(String),
    Settings,
    Quit,
}
/// One entry of the tray menu; labels are translation keys.
#[cfg(any(target_os = "linux", target_os = "windows"))]
enum TrayEntry {
    Item(&'static str, TrayEvent),
    Submenu(&'static str, Vec<TrayEntry>),
    Separator,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn tray_entries() -> Vec<TrayEntry> {
    use TrayEntry::{Item, Separator, Submenu};
    vec![
        Item("tray-toggle", TrayEvent::ToggleWindow),
        Separator,
        Item("action-smart-download", TrayEvent::SmartDownload),
        Item("action-custom-download", TrayEvent::CustomDownload),
        Item("action-batch-download", TrayEvent::BatchDownload),
        Separator,
        Submenu(
            "nav-section-tools",
            vec![
                Item("nav-converter", TrayEvent::Converter),
                Item("nav-compressor", TrayEvent::Compressor),
                Item("nav-trimmer", TrayEvent::Trimmer),
            ],
        ),
        Separator,
        Item("tray-open-downloads", TrayEvent::OpenDownloads),
        Item("nav-settings", TrayEvent::Settings),
        Item("menu-check-updates", TrayEvent::CheckUpdates),
        Separator,
        Item("tray-quit", TrayEvent::Quit),
    ]
}

#[cfg(target_os = "linux")]
pub async fn tray(tx: async_channel::Sender<TrayEvent>) {
    use ksni::{
        TrayMethods,
        menu::{StandardItem, SubMenu},
    };
    struct Tray(async_channel::Sender<TrayEvent>);
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "clipx".into()
        }
        fn title(&self) -> String {
            "ClipX".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // Monochrome bitmaps of simple.svg; StatusNotifier expects ARGB.
            let sizes: [(i32, &[u8]); 2] = [
                (32, include_bytes!("../../../../assets/tray.rgba")),
                (64, include_bytes!("../../../../assets/tray-64.rgba")),
            ];
            sizes
                .into_iter()
                .map(|(size, rgba)| {
                    let mut data = rgba.to_vec();
                    for pixel in data.as_chunks_mut::<4>().0 {
                        pixel.rotate_right(1)
                    }
                    ksni::Icon {
                        width: size,
                        height: size,
                        data,
                    }
                })
                .collect()
        }
        fn activate(&mut self, _: i32, _: i32) {
            let _ = self.0.try_send(TrayEvent::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            fn build(entries: Vec<TrayEntry>) -> Vec<ksni::MenuItem<Tray>> {
                entries
                    .into_iter()
                    .map(|entry| match entry {
                        TrayEntry::Item(key, event) => StandardItem {
                            label: clipx_core::i18n::t(key),
                            activate: Box::new(move |t: &mut Tray| {
                                let _ = t.0.try_send(event.clone());
                            }),
                            ..Default::default()
                        }
                        .into(),
                        TrayEntry::Submenu(key, children) => SubMenu {
                            label: clipx_core::i18n::t(key),
                            submenu: build(children),
                            ..Default::default()
                        }
                        .into(),
                        TrayEntry::Separator => ksni::MenuItem::Separator,
                    })
                    .collect()
            }
            build(tray_entries())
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
        DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, HMENU, IDI_APPLICATION,
        IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG,
        RegisterClassW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_APP,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    const TRAY_MSG: u32 = WM_APP + 1;
    static TRAY_TX: OnceLock<async_channel::Sender<TrayEvent>> = OnceLock::new();
    let _ = TRAY_TX.set(tx);

    /// # Safety
    /// `menu` must be a valid menu handle.
    unsafe fn append(menu: HMENU, entries: Vec<TrayEntry>, events: &mut Vec<TrayEvent>) {
        let to_wide = |key: &str| -> Vec<u16> {
            format!("{}\0", clipx_core::i18n::t(key))
                .encode_utf16()
                .collect()
        };
        for entry in entries {
            // SAFETY: the labels are NUL terminated and copied by AppendMenuW.
            unsafe {
                match entry {
                    TrayEntry::Item(key, event) => {
                        events.push(event);
                        AppendMenuW(menu, MF_STRING, events.len(), to_wide(key).as_ptr());
                    }
                    TrayEntry::Submenu(key, children) => {
                        let submenu = CreatePopupMenu();
                        if !submenu.is_null() {
                            append(submenu, children, events);
                            AppendMenuW(menu, MF_POPUP, submenu as usize, to_wide(key).as_ptr());
                        }
                    }
                    TrayEntry::Separator => {
                        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                    }
                }
            }
        }
    }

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
                        // Command ids are positions in `events`, starting at 1.
                        let mut events = Vec::new();
                        append(hmenu, tray_entries(), &mut events);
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
                        // Submenus are destroyed with their parent.
                        DestroyMenu(hmenu);
                        if let Some(tx) = TRAY_TX.get()
                            && let Some(event) = (cmd as usize)
                                .checked_sub(1)
                                .and_then(|index| events.get(index))
                        {
                            let _ = tx.try_send(event.clone());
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
        // Resource 2 is the tray glyph (see clipx-app/build.rs), loaded at the exact
        // small-icon size for the current DPI.
        let mut hicon = LoadImageW(
            hinstance,
            std::ptr::without_provenance::<u16>(2),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        );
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
    #[cfg(unix)]
    path: PathBuf,
    #[cfg(not(unix))]
    _path: PathBuf,
}
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        #[cfg(unix)]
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

/// Errors returned when communicating with the local ClipX desktop IPC endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    NotRunning,
    Disconnected(String),
    Timeout,
    Protocol(String),
    Io(String),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => write!(f, "ClipX desktop is not running"),
            Self::Disconnected(msg) => write!(f, "IPC connection closed unexpectedly: {msg}"),
            Self::Timeout => write!(f, "Timed out waiting for ClipX desktop response"),
            Self::Protocol(msg) => write!(f, "IPC protocol error: {msg}"),
            Self::Io(msg) => write!(f, "IPC I/O error: {msg}"),
        }
    }
}

impl std::error::Error for IpcError {}

static LIVE_THEME: std::sync::OnceLock<std::sync::RwLock<clipx_core::native_ipc::ThemeSnapshot>> =
    std::sync::OnceLock::new();

fn live_theme_lock() -> &'static std::sync::RwLock<clipx_core::native_ipc::ThemeSnapshot> {
    LIVE_THEME.get_or_init(|| {
        std::sync::RwLock::new(clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
            clipx_core::theme::ThemeId::DefaultDark,
            None,
            false,
        ))
    })
}

/// Publishes the active desktop theme snapshot so the local IPC listener can
/// answer `get_theme` immediately without blocking the GPUI main thread.
pub fn set_live_theme_snapshot(snapshot: clipx_core::native_ipc::ThemeSnapshot) {
    if let Ok(mut guard) = live_theme_lock().write() {
        *guard = snapshot;
    }
}

/// Returns the latest theme snapshot published by ClipX Desktop.
pub fn get_live_theme_snapshot() -> clipx_core::native_ipc::ThemeSnapshot {
    live_theme_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| {
            clipx_core::native_ipc::ThemeSnapshot::from_theme_id(
                clipx_core::theme::ThemeId::DefaultDark,
                None,
                false,
            )
        })
}

/// Resolves the local IPC endpoint path (Unix domain socket on Unix, Named Pipe on Windows).
pub fn ipc_endpoint_path(data_dir: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR")
            && !runtime_dir.is_empty()
        {
            return PathBuf::from(runtime_dir).join("clipx.sock");
        }
        data_dir.join("clipx.sock")
    }
    #[cfg(windows)]
    {
        let _ = data_dir;
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
        let safe_user: String = user
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        PathBuf::from(format!(r"\\.\pipe\clipx-ipc-{safe_user}"))
    }
    #[cfg(not(any(unix, windows)))]
    {
        data_dir.join("clipx.sock")
    }
}

/// Tracks recently accepted mutating IPC request IDs so retries or
/// reconnections never trigger duplicate downloads.
#[derive(Default)]
struct IpcDedupe {
    order: std::collections::VecDeque<String>,
    set: std::collections::HashSet<String>,
}

impl IpcDedupe {
    const MAX_ENTRIES: usize = 64;

    /// Returns `true` if `id` has not been seen recently and records it.
    fn record_if_new(&mut self, id: &str) -> bool {
        if id.is_empty() {
            return true;
        }
        if self.set.contains(id) {
            return false;
        }
        if self.order.len() >= Self::MAX_ENTRIES
            && let Some(old) = self.order.pop_front()
        {
            self.set.remove(&old);
        }
        let owned = id.to_string();
        self.order.push_back(owned.clone());
        self.set.insert(owned);
        true
    }
}

fn handle_ipc_line(
    raw: &[u8],
    tx: &async_channel::Sender<TrayEvent>,
    dedupe: &std::sync::Mutex<IpcDedupe>,
) -> Option<clipx_core::native_ipc::NativeResponse> {
    use clipx_core::native_ipc::{
        AppInfoSnapshot, MAX_NATIVE_MESSAGE_BYTES, NATIVE_PROTOCOL_VERSION, NativeOp,
        NativeRequest, NativeResponse, validate_http_url,
    };
    let trimmed = raw
        .iter()
        .copied()
        .take_while(|&b| b != b'\n' && b != b'\r')
        .collect::<Vec<u8>>();
    if trimmed.is_empty() {
        return None;
    }
    // Preserve backward compatibility with simple single-instance activation.
    if trimmed == b"SHOW" || trimmed == b"CLIPX_SHOW" {
        let _ = tx.try_send(TrayEvent::Show);
        return None;
    }
    if trimmed.len() > MAX_NATIVE_MESSAGE_BYTES {
        return Some(NativeResponse::err(
            "",
            "message_too_large",
            "Request exceeds maximum allowed size",
        ));
    }
    let req: NativeRequest = match serde_json::from_slice(&trimmed) {
        Ok(r) => r,
        Err(e) => {
            return Some(NativeResponse::err(
                "",
                "invalid_json",
                format!("Invalid IPC request: {e}"),
            ));
        }
    };
    if req.protocol_version != NATIVE_PROTOCOL_VERSION {
        return Some(NativeResponse::err(
            req.id,
            "protocol_mismatch",
            format!(
                "Unsupported protocol version {}; expected {}",
                req.protocol_version, NATIVE_PROTOCOL_VERSION
            ),
        ));
    }
    let is_new = |id: &str| {
        dedupe
            .lock()
            .map(|mut d| d.record_if_new(id))
            .unwrap_or(true)
    };
    let resp = match req.action {
        NativeOp::Ping | NativeOp::GetAppInfo => {
            NativeResponse::ok_app_info(req.id, AppInfoSnapshot::current(true))
        }
        NativeOp::GetTheme => NativeResponse::ok_theme(req.id, get_live_theme_snapshot()),
        NativeOp::OpenApp => {
            if is_new(&req.id) {
                let _ = tx.try_send(TrayEvent::Show);
            }
            NativeResponse::ok_status(req.id, "opened")
        }
        NativeOp::SmartDownload { url } => match validate_http_url(&url) {
            Some(clean) => {
                if is_new(&req.id) {
                    let _ = tx.try_send(TrayEvent::SmartDownloadUrl(clean));
                    NativeResponse::ok_status(req.id, "accepted")
                } else {
                    NativeResponse::ok_status(req.id, "duplicate_ignored")
                }
            }
            None => NativeResponse::err(
                req.id,
                "invalid_url",
                "Only valid HTTP and HTTPS URLs are accepted",
            ),
        },
        NativeOp::CustomDownload { url } => match validate_http_url(&url) {
            Some(clean) => {
                if is_new(&req.id) {
                    let _ = tx.try_send(TrayEvent::CustomDownloadUrl(clean));
                    NativeResponse::ok_status(req.id, "accepted")
                } else {
                    NativeResponse::ok_status(req.id, "duplicate_ignored")
                }
            }
            None => NativeResponse::err(
                req.id,
                "invalid_url",
                "Only valid HTTP and HTTPS URLs are accepted",
            ),
        },
    };
    Some(resp)
}

async fn read_ipc_line_bounded<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::with_capacity(256);
    let mut chunk = [0u8; 1024];
    loop {
        let n = reader.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        if let Some(pos) = chunk[..n].iter().position(|&b| b == b'\n') {
            if buf.len() + pos > max_bytes {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "IPC message exceeded maximum length",
                ));
            }
            buf.extend_from_slice(&chunk[..pos]);
            break;
        }
        if buf.len() + n > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "IPC message exceeded maximum length",
            ));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(buf)
}

fn map_ipc_io_error(e: std::io::Error) -> IpcError {
    match e.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => {
            IpcError::NotRunning
        }
        std::io::ErrorKind::ConnectionReset
        | std::io::ErrorKind::ConnectionAborted
        | std::io::ErrorKind::BrokenPipe
        | std::io::ErrorKind::UnexpectedEof => IpcError::Disconnected(e.to_string()),
        _ => IpcError::Io(e.to_string()),
    }
}

/// Sends a structured request to the running ClipX desktop instance over local IPC.
pub async fn send_ipc_request(
    data_dir: &Path,
    req: &clipx_core::native_ipc::NativeRequest,
    timeout: std::time::Duration,
) -> Result<clipx_core::native_ipc::NativeResponse, IpcError> {
    let endpoint = ipc_endpoint_path(data_dir);
    send_ipc_request_at(&endpoint, req, timeout).await
}

pub async fn send_ipc_request_at(
    endpoint: &Path,
    req: &clipx_core::native_ipc::NativeRequest,
    timeout: std::time::Duration,
) -> Result<clipx_core::native_ipc::NativeResponse, IpcError> {
    use clipx_core::native_ipc::{MAX_NATIVE_RESPONSE_BYTES, NativeResponse};
    use tokio::io::AsyncWriteExt;

    let mut payload =
        serde_json::to_vec(req).map_err(|e| IpcError::Protocol(format!("serialize: {e}")))?;
    payload.push(b'\n');

    tokio::time::timeout(timeout, async move {
        #[cfg(unix)]
        {
            let mut stream = tokio::net::UnixStream::connect(endpoint)
                .await
                .map_err(map_ipc_io_error)?;
            stream.write_all(&payload).await.map_err(map_ipc_io_error)?;
            stream.flush().await.map_err(map_ipc_io_error)?;
            let line = read_ipc_line_bounded(&mut stream, MAX_NATIVE_RESPONSE_BYTES)
                .await
                .map_err(map_ipc_io_error)?;
            if line.is_empty() {
                return Err(IpcError::Disconnected("Empty response from desktop".into()));
            }
            serde_json::from_slice::<NativeResponse>(&line)
                .map_err(|e| IpcError::Protocol(format!("Invalid response JSON: {e}")))
        }
        #[cfg(windows)]
        {
            let name = endpoint.to_string_lossy().to_string();
            let mut client = tokio::net::windows::named_pipe::ClientOptions::new()
                .open(&name)
                .map_err(map_ipc_io_error)?;
            client.write_all(&payload).await.map_err(map_ipc_io_error)?;
            client.flush().await.map_err(map_ipc_io_error)?;
            let line = read_ipc_line_bounded(&mut client, MAX_NATIVE_RESPONSE_BYTES)
                .await
                .map_err(map_ipc_io_error)?;
            if line.is_empty() {
                return Err(IpcError::Disconnected("Empty response from desktop".into()));
            }
            serde_json::from_slice::<NativeResponse>(&line)
                .map_err(|e| IpcError::Protocol(format!("Invalid response JSON: {e}")))
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = endpoint;
            let _ = payload;
            Err(IpcError::NotRunning)
        }
    })
    .await
    .map_err(|_| IpcError::Timeout)?
}

/// Acquires single-instance ownership or signals an existing instance to present its window.
pub fn acquire_single_instance(
    rt: &tokio::runtime::Runtime,
    data_dir: &Path,
) -> std::io::Result<SingleInstance> {
    let _ = std::fs::create_dir_all(data_dir);
    let path = ipc_endpoint_path(data_dir);
    acquire_single_instance_at(rt, path)
}

pub fn acquire_single_instance_at(
    rt: &tokio::runtime::Runtime,
    path: PathBuf,
) -> std::io::Result<SingleInstance> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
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
        // Restrict socket access strictly to the owning user.
        if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
            tracing::warn!(%e, "Could not restrict IPC socket permissions to 0600");
        }
        let (tx, rx) = async_channel::unbounded();
        let dedupe = std::sync::Arc::new(std::sync::Mutex::new(IpcDedupe::default()));
        rt.spawn(async move {
            use tokio::io::AsyncWriteExt;
            loop {
                let (mut stream, _) = match listener.accept().await {
                    Ok(pair) => pair,
                    Err(e) => {
                        tracing::warn!(%e, "Transient IPC accept error; keeping listener alive");
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let tx = tx.clone();
                let dedupe = dedupe.clone();
                tokio::spawn(async move {
                    let max = clipx_core::native_ipc::MAX_NATIVE_MESSAGE_BYTES;
                    let raw = match tokio::time::timeout(
                        std::time::Duration::from_secs(3),
                        read_ipc_line_bounded(&mut stream, max),
                    )
                    .await
                    {
                        Ok(Ok(buf)) => buf,
                        Ok(Err(e)) => {
                            let resp = clipx_core::native_ipc::NativeResponse::err(
                                "",
                                "invalid_request",
                                format!("IPC read error: {e}"),
                            );
                            if let Ok(mut bytes) = serde_json::to_vec(&resp) {
                                bytes.push(b'\n');
                                let _ = stream.write_all(&bytes).await;
                                let _ = stream.flush().await;
                            }
                            let _ = stream.shutdown().await;
                            return;
                        }
                        Err(_) => {
                            let _ = stream.shutdown().await;
                            return;
                        }
                    };
                    if let Some(resp) = handle_ipc_line(&raw, &tx, &dedupe)
                        && let Ok(mut bytes) = serde_json::to_vec(&resp)
                    {
                        bytes.push(b'\n');
                        let _ = stream.write_all(&bytes).await;
                        let _ = stream.flush().await;
                    }
                    // Graceful half-close prevents Linux from emitting RST (os error 104).
                    let _ = stream.shutdown().await;
                });
            }
        });
        Ok(SingleInstance::Primary {
            guard: InstanceGuard { path },
            rx,
        })
    }
    #[cfg(windows)]
    {
        use std::io::Write;
        use std::os::windows::fs::OpenOptionsExt;
        use tokio::io::AsyncWriteExt;
        use tokio::net::windows::named_pipe::ServerOptions;
        let pipe_name = path.to_string_lossy().to_string();
        if !pipe_name.starts_with(r"\\.\pipe\") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Windows IPC endpoint must be a named pipe path",
            ));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(0)
            .open(&pipe_name)
            && f.write_all(b"SHOW\n").is_ok()
        {
            let _ = f.flush();
            return Ok(SingleInstance::ActivatedExisting);
        }
        let first_server = {
            let _enter = rt.enter();
            ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create(&pipe_name)?
        };
        let (tx, rx) = async_channel::unbounded();
        let dedupe = std::sync::Arc::new(std::sync::Mutex::new(IpcDedupe::default()));
        rt.spawn(async move {
            let mut server = first_server;
            loop {
                if let Err(e) = server.connect().await {
                    tracing::warn!(%e, "Transient named pipe connect error; retrying");
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    continue;
                }
                let connected = server;
                match ServerOptions::new()
                    .reject_remote_clients(true)
                    .create(&pipe_name)
                {
                    Ok(next) => server = next,
                    Err(e) => {
                        tracing::error!(%e, "Failed to recreate named pipe instance");
                        break;
                    }
                }
                let tx = tx.clone();
                let dedupe = dedupe.clone();
                tokio::spawn(async move {
                    let mut pipe = connected;
                    let max = clipx_core::native_ipc::MAX_NATIVE_MESSAGE_BYTES;
                    let raw = match tokio::time::timeout(
                        std::time::Duration::from_secs(3),
                        read_ipc_line_bounded(&mut pipe, max),
                    )
                    .await
                    {
                        Ok(Ok(buf)) => buf,
                        _ => return,
                    };
                    if let Some(resp) = handle_ipc_line(&raw, &tx, &dedupe)
                        && let Ok(mut bytes) = serde_json::to_vec(&resp)
                    {
                        bytes.push(b'\n');
                        let _ = pipe.write_all(&bytes).await;
                        let _ = pipe.flush().await;
                    }
                });
            }
        });
        Ok(SingleInstance::Primary {
            guard: InstanceGuard { _path: path },
            rx,
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = rt;
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "IPC not supported on this platform",
        ))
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
        #[cfg(unix)]
        let sock = {
            let _ = std::fs::create_dir_all(&dir);
            let sock = dir.join("test.sock");
            // Stale file before first start should be recovered cleanly.
            std::fs::write(&sock, b"stale").unwrap();
            sock
        };
        #[cfg(windows)]
        let sock = {
            let _ = &dir;
            PathBuf::from(format!(r"\\.\pipe\clipx-ipc-test-{}", std::process::id()))
        };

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

    #[test]
    fn rgb_u32_to_colorref_swaps_red_and_blue() {
        assert_eq!(rgb_u32_to_colorref(0x112233), 0x00332211);
        assert_eq!(rgb_u32_to_colorref(0x2c2e34), 0x00342e2c);
        assert_eq!(rgb_u32_to_colorref(0xffffff), 0x00ffffff);
        assert_eq!(rgb_u32_to_colorref(0x000000), 0x00000000);
    }

    #[test]
    fn play_media_blocking_rejects_empty_and_missing_paths() {
        assert_eq!(
            play_media_blocking(PathBuf::new()),
            Err("File not found".into())
        );
        let missing = std::env::temp_dir().join(format!(
            "clipx-nonexistent-play-test-{}.mp4",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        assert_eq!(play_media_blocking(missing), Err("File not found".into()));
    }
}
