#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    clipx_platform::init_platform();
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V")
    {
        println!("{}", clipx_core::app_version_cli());
        return Ok(());
    }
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
