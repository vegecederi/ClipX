fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let (client, worker) = clipx_downloader::start(&rt).map_err(|e| e.to_string())?;
    let tx = client.tx.clone();
    clipx_ui::run(client);
    let _ = tx.try_send(clipx_downloader::Request::Quit);
    rt.block_on(worker)?;
    rt.shutdown_timeout(std::time::Duration::from_secs(1));
    Ok(())
}
