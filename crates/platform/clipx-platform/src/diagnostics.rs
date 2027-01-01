//! Startup diagnostics that survive a GUI process without a console.
//!
//! Release builds for Windows have no stderr, so panics and startup progress are also
//! written to `<local data>/clipx/logs`: `%LOCALAPPDATA%\clipx\logs` on Windows and
//! `~/.local/share/clipx/logs` on Linux.

use std::{
    backtrace::Backtrace,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_LOG_BYTES: u64 = 256 * 1024;
const STARTUP_LOG: &str = "startup.log";
const PANIC_LOG: &str = "panic.log";

static STAGE: Mutex<&'static str> = Mutex::new("process start");

fn log_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("clipx").join("logs"))
}

/// Appends one entry, keeping a single previous generation of an oversized file.
/// Failures are ignored: diagnostics must never take the process down.
fn append(dir: &Path, name: &str, text: &str) {
    let _ = fs::create_dir_all(dir);
    let path = dir.join(name);
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
        let _ = fs::rename(&path, dir.join(format!("{name}.old")));
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{text}");
    }
}

/// UTC seconds since the Unix epoch plus the process id, to tell launches apart.
fn prefix() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("[{seconds} pid {}]", std::process::id())
}

/// Writes a diagnostic line to `startup.log` and stderr.
pub fn note(message: &str) {
    eprintln!("ClipX: {message}");
    if let Some(dir) = log_dir() {
        append(&dir, STARTUP_LOG, &format!("{} {message}", prefix()));
    }
}

/// Records the initialization step being entered; a later panic reports it.
pub fn set_stage(stage: &'static str) {
    if let Ok(mut current) = STAGE.lock() {
        *current = stage;
    }
    note(&format!("stage: {stage}"));
}

/// Records message, location, thread, stage and backtrace of every panic in
/// `panic.log`, then runs the previously installed hook.
pub fn install_panic_hook(version: &'static str) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = log_dir() {
            let message = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-text panic payload");
            let location = info.location().map_or_else(
                || "unknown location".to_owned(),
                |l| format!("{}:{}:{}", l.file(), l.line(), l.column()),
            );
            // `try_lock` so a panic while the stage is being written cannot deadlock.
            let stage = STAGE.try_lock().map_or("unknown", |s| *s);
            append(
                &dir,
                PANIC_LOG,
                &format!(
                    "{} {version} ({} {})\nthread: {}\nstage: {stage}\nlocation: {location}\nmessage: {message}\nbacktrace:\n{}\n",
                    prefix(),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    std::thread::current().name().unwrap_or("unnamed"),
                    Backtrace::force_capture(),
                ),
            );
        }
        previous(info);
    }));
}
