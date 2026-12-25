#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    clipx_platform::init_platform();
    tracing_subscriber::fmt::init();
    if let Ok(wait_ms) = std::env::var("CLIPX_AFTER_UPDATE") {
        // Brief grace wait so the previous instance flushes SQLite and releases IPC before relaunch.
        let ms = wait_ms.parse::<u64>().unwrap_or(500).min(5_000);
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let Some(session) = clipx_downloader::start(&rt).map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let tx = session.client.tx.clone();
    let converter = clipx_converter::start(
        &rt,
        session.client.settings.clone(),
        clipx_platform::directories().0,
    );
    let conv_tx = converter.tx.clone();
    let compressor = clipx_compressor::start_compressor(
        &rt,
        session.client.settings.clone(),
        clipx_platform::directories().0,
    );
    let cmp_tx = compressor.tx.clone();
    let (tool_watch_tx, tool_watch_rx) =
        rt.block_on(async { clipx_downloader::monitor::start_paths() });
    let updater = clipx_updater::start_updater(
        &rt,
        clipx_updater::UpdaterStartConfig::production(
            session.client.settings.updates.auto_check,
            session.client.settings.updates.last_checked,
            session.client.settings.updates.etag.clone(),
        ),
    );
    let updater_quit = updater.clone();
    clipx_ui::run(
        session.client,
        converter,
        compressor,
        updater,
        tool_watch_tx,
        tool_watch_rx,
    );
    updater_quit.quit();
    let _ = cmp_tx.try_send(clipx_compressor::CompressorRequest::Quit);
    let _ = conv_tx.try_send(clipx_converter::ConverterRequest::Quit);
    let _ = tx.try_send(clipx_downloader::Request::Quit);
    rt.block_on(session.worker)?;
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    drop(session.instance_guard);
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
