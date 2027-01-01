#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use clipx_updater::{
    ClipxVersion, InstallMode, StartupUpdateNotice, StartupUpdateOutcome, UpdateDbSnapshot,
    UpdaterStartConfig,
    install::{
        apply_prepared_update_in, confirm_pending_update_in, inspect_pending_on_startup_in,
        rollback_pending_update_in, update_temp_dir,
    },
};
use std::io::{self, Write};

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    Run,
    Version,
    Help,
}

fn parse_cli_args(args: impl IntoIterator<Item = String>) -> CliAction {
    for arg in args {
        match arg.as_str() {
            "--" => break,
            "-h" | "--help" => return CliAction::Help,
            "-V" | "--version" => return CliAction::Version,
            _ => {}
        }
    }
    CliAction::Run
}

fn format_help_text() -> String {
    format!(
        "{}\nModern media download manager powered by Rust, GPUI and yt-dlp\n\nUsage:\n  clipx-app [OPTIONS]\n\nOptions:\n  -h, --help     Print this help message and exit\n  -V, --version  Print version information and exit",
        clipx_core::app_version_cli(),
    )
}

fn write_stdout_line(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{text}") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

/// Creates the local REST API controller and records in `startup.log` what it does, since
/// release builds have no console.
fn start_api(
    rt: &tokio::runtime::Runtime,
    prefs: clipx_core::ApiPrefs,
    data_dir: &std::path::Path,
    downloads: clipx_downloader::DownloadService,
    media: clipx_operations::MediaHub,
) -> clipx_api::ApiController {
    use clipx_api::ApiStatus;
    use clipx_platform::diagnostics::note;
    let api = clipx_api::ApiController::spawn(
        rt.handle(),
        data_dir.to_owned(),
        std::sync::Arc::new(downloads),
        std::sync::Arc::new(media),
    );
    if !prefs.enabled {
        note(&format!(
            "API disabled in {}",
            data_dir.join("settings.toml").display()
        ));
    }
    let mut status = api.subscribe();
    rt.spawn(async move {
        while status.changed().await.is_ok() {
            match &*status.borrow_and_update() {
                ApiStatus::Running(address) => note(&format!("API listening on http://{address}/")),
                ApiStatus::Failed(failure) => note(&format!("API not running: {failure:?}")),
                ApiStatus::Disabled | ApiStatus::Starting => {}
            }
        }
    });
    api.apply(prefs);
    api
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // First, so that a panic anywhere during startup leaves a record on disk.
    clipx_platform::diagnostics::install_panic_hook(clipx_core::APP_VERSION_SEMVER);
    let result = run();
    if let Err(ref err) = result {
        clipx_platform::diagnostics::note(&format!("exiting with an error: {err}"));
    }
    result
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    use clipx_platform::diagnostics::{note, set_stage};
    // Handle headless CLI flags before any platform, graphics, runtime, IPC, DB, or service init.
    match parse_cli_args(std::env::args().skip(1)) {
        CliAction::Version => {
            write_stdout_line(&clipx_core::app_version_cli())?;
            return Ok(());
        }
        CliAction::Help => {
            write_stdout_line(&format_help_text())?;
            return Ok(());
        }
        CliAction::Run => {}
    }
    set_stage("platform init");
    clipx_platform::init_platform();
    tracing_subscriber::fmt::init();
    if let Ok(wait_ms) = std::env::var("CLIPX_AFTER_UPDATE") {
        // Brief grace wait so the previous instance flushes SQLite and releases IPC before relaunch.
        let ms = wait_ms.parse::<u64>().unwrap_or(400).min(5_000);
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    let data_dir = clipx_platform::directories().0;
    let installed_version = ClipxVersion::parse_stable(clipx_core::APP_VERSION_SEMVER)
        .unwrap_or(ClipxVersion::new(0, 0, 0));
    let install_mode = InstallMode::detect();
    let updates_dir = update_temp_dir().unwrap_or_else(|_| data_dir.join("updates"));

    set_stage("pending update inspection");
    // Inspect any pending update before touching SQLite or opening the UI.
    let mut pending_to_confirm = None;
    let mut startup_notice: Option<StartupUpdateNotice> = None;
    match inspect_pending_on_startup_in(
        &updates_dir,
        installed_version,
        &data_dir,
        clipx_storage::read_sqlite_user_version,
    ) {
        StartupUpdateOutcome::AwaitingConfirmation { record, .. } => {
            pending_to_confirm = Some(*record);
        }
        StartupUpdateOutcome::RolledBack {
            target_version,
            reason,
            db_restored,
            ..
        } => {
            eprintln!(
                "ClipX updater: rolled back {target_version} (db_restored={db_restored}): {reason}"
            );
            startup_notice = Some(StartupUpdateNotice {
                message: if db_restored {
                    format!("{target_version}: {reason} (database snapshot restored)")
                } else {
                    format!("{target_version}: {reason}")
                },
            });
        }
        StartupUpdateOutcome::Failed {
            target_version,
            reason,
        } => {
            eprintln!(
                "ClipX updater: previous update to {target_version} did not complete: {reason}"
            );
            startup_notice = Some(StartupUpdateNotice {
                message: format!("{target_version}: {reason}"),
            });
        }
        StartupUpdateOutcome::None => {}
    }

    set_stage("runtime, storage, single instance and tray");
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let session = match clipx_downloader::start(&rt) {
        Ok(Some(s)) => s,
        Ok(None) => {
            note("another instance is already running; exiting");
            return Ok(());
        }
        Err(err) => {
            if let Some(ref record) = pending_to_confirm {
                let outcome = rollback_pending_update_in(
                    &updates_dir,
                    record,
                    &data_dir,
                    &format!("Database initialization failed: {err}"),
                    clipx_storage::read_sqlite_user_version,
                );
                eprintln!(
                    "ClipX updater: rolled back failed update after storage error: {outcome:?}"
                );
            }
            return Err(err.to_string().into());
        }
    };
    if let Some(ref record) = pending_to_confirm {
        eprintln!(
            "ClipX updater: update to {} confirmed healthy after startup",
            record.target_version
        );
        confirm_pending_update_in(&updates_dir, record);
    }

    set_stage("media engines and updater");
    let tx = session.client.tx.clone();
    let converter = clipx_converter::start(&rt, session.client.settings.clone(), data_dir.clone());
    let conv_tx = converter.tx.clone();
    let compressor =
        clipx_compressor::start_compressor(&rt, session.client.settings.clone(), data_dir.clone());
    let cmp_tx = compressor.tx.clone();
    let (settings, downloads) = (session.downloads.clone(), session.downloads.clone());
    let (media, converter, compressor) = clipx_operations::MediaHub::attach(
        rt.handle(),
        converter,
        compressor,
        move || settings.settings(),
        move || downloads.completed_files(),
    );
    // A failing API is reported but never keeps the desktop application from opening.
    let api = start_api(
        &rt,
        session.client.settings.api.clone(),
        &data_dir,
        session.downloads.clone(),
        media.clone(),
    );
    let (tool_watch_tx, tool_watch_rx) =
        rt.block_on(async { clipx_downloader::monitor::start_paths() });
    let updater = clipx_updater::start_updater(
        &rt,
        UpdaterStartConfig::production(
            session.client.settings.updates.auto_check,
            session.client.settings.updates.auto_download,
            session.client.settings.updates.auto_install,
            session.client.settings.updates.last_checked,
            session.client.settings.updates.etag.clone(),
            startup_notice,
        ),
    );
    let updater_exit = updater.clone();
    set_stage("user interface launch");
    clipx_ui::run(
        session.client,
        converter,
        compressor,
        updater,
        tool_watch_tx,
        tool_watch_rx,
        api.clone(),
        std::sync::Arc::new(media.clone()),
        std::sync::Arc::new(session.downloads.clone()),
        rt.handle().clone(),
    );
    set_stage("shutdown");
    rt.block_on(api.shutdown());
    rt.block_on(media.shutdown());
    updater_exit.quit();
    let _ = cmp_tx.try_send(clipx_compressor::CompressorRequest::Quit);
    let _ = conv_tx.try_send(clipx_converter::ConverterRequest::Quit);
    let _ = tx.try_send(clipx_downloader::Request::Quit);
    rt.block_on(session.worker)?;
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    drop(session.instance_guard);

    // Apply any verified prepared update only after SQLite, workers, and single-instance
    // locks have been completely released.
    if let Some(pending) = updater_exit.take_pending_exit_apply()
        && let Some(target) = clipx_updater::PlatformTarget::current()
    {
        let db_backup =
            match clipx_storage::backup_data_for_update(&data_dir, &installed_version.to_tag()) {
                Ok(Some(b)) => Some(UpdateDbSnapshot {
                    dir: b.dir,
                    sqlite_path: b.sqlite_path,
                    settings_path: b.settings_path,
                    schema_version: b.schema_version,
                }),
                Ok(None) => None,
                Err(err) => {
                    eprintln!("ClipX updater: failed to create pre-update database backup: {err}");
                    None
                }
            };
        if let Err(err) = apply_prepared_update_in(
            &updates_dir,
            &install_mode,
            &pending.manifest,
            installed_version,
            target,
            db_backup,
            pending.relaunch,
        ) {
            eprintln!("ClipX updater: failed to apply prepared update on exit: {err}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn cli_args_select_help_version_or_run() {
        assert_eq!(parse_cli_args(args(&[])), CliAction::Run);
        assert_eq!(parse_cli_args(args(&["--version"])), CliAction::Version);
        assert_eq!(parse_cli_args(args(&["-V"])), CliAction::Version);
        assert_eq!(parse_cli_args(args(&["--help"])), CliAction::Help);
        assert_eq!(parse_cli_args(args(&["-h"])), CliAction::Help);
        assert_eq!(parse_cli_args(args(&["--", "--version"])), CliAction::Run);
        assert_eq!(
            parse_cli_args(args(&["--unknown", "--help"])),
            CliAction::Help
        );
    }

    #[test]
    fn help_text_uses_official_version_and_only_supported_flags() {
        let help = format_help_text();
        assert!(help.starts_with(&clipx_core::app_version_cli()));
        assert!(help.contains("\n  -h, --help"));
        assert!(help.contains("\n  -V, --version"));
    }
}
