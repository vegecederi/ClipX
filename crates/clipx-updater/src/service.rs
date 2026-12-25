//! Asynchronous background updater worker: delayed startup check, 24h periodic
//! check, streaming HTTPS download with progress/speed/cancel, cryptographic
//! verification, temp-file cleanup, and state machine transitions.
use crate::github::{
    CheckOutcome, MAX_INSTALLER_BYTES, PlatformTarget, RateLimitError, ReleaseMetadata,
    ReleaseSource, build_http_agent, fetch_attestations_json, fetch_checksums_manifest,
    get_validated_response, hex_lower,
};
use crate::install::{
    InstallMode, cleanup_stale_temp_files, launch_windows_installer, relaunch_appimage,
    replace_appimage_atomic, rollback_appimage, update_temp_dir,
};
use crate::sigstore::{ExpectedProvenance, verify_github_attestations};
use crate::version::ClipxVersion;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tempfile::TempPath;
use tokio::runtime::Runtime;

pub const DEFAULT_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
pub const STARTUP_CHECK_DELAY: Duration = Duration::from_secs(12);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking {
        manual: bool,
    },
    UpToDate {
        checked_at: i64,
    },
    UpdateAvailable(ReleaseMetadata),
    Downloading {
        meta: ReleaseMetadata,
        downloaded: u64,
        total: Option<u64>,
        speed_bps: u64,
    },
    Verifying {
        meta: ReleaseMetadata,
    },
    ReadyToInstall {
        meta: ReleaseMetadata,
        staged_path: PathBuf,
        sha256_hex: String,
    },
    Installing {
        meta: ReleaseMetadata,
    },
    Failed {
        message: String,
        manual: bool,
    },
    Cancelled,
}

#[derive(Clone, Debug)]
pub enum UpdaterRequest {
    CheckNow {
        manual: bool,
    },
    StartDownload(ReleaseMetadata),
    CancelDownload,
    InstallReady {
        meta: ReleaseMetadata,
        staged_path: PathBuf,
    },
    SetAutoCheck(bool),
    Quit,
}

#[derive(Clone, Debug)]
pub enum UpdaterEvent {
    StateChanged(UpdateState),
    CheckCompleted {
        checked_at: i64,
        etag: Option<String>,
        new_update: Option<ReleaseMetadata>,
        manual: bool,
    },
    InstallLaunched,
    InstallFailed(String),
}

#[derive(Clone)]
pub struct UpdaterClient {
    pub tx: Sender<UpdaterRequest>,
    pub rx: Receiver<UpdaterEvent>,
    cancel_flag: Arc<AtomicBool>,
    pub install_mode: InstallMode,
    pub installed_version: ClipxVersion,
}

impl UpdaterClient {
    pub fn check_now(&self, manual: bool) {
        let _ = self.tx.try_send(UpdaterRequest::CheckNow { manual });
    }

    pub fn start_download(&self, meta: ReleaseMetadata) {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let _ = self.tx.try_send(UpdaterRequest::StartDownload(meta));
    }

    pub fn cancel_download(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.try_send(UpdaterRequest::CancelDownload);
    }

    pub fn install_ready(&self, meta: ReleaseMetadata, staged_path: PathBuf) {
        let _ = self
            .tx
            .try_send(UpdaterRequest::InstallReady { meta, staged_path });
    }

    pub fn set_auto_check(&self, enabled: bool) {
        let _ = self.tx.try_send(UpdaterRequest::SetAutoCheck(enabled));
    }

    pub fn quit(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.try_send(UpdaterRequest::Quit);
    }
}

pub struct UpdaterStartConfig {
    pub source: ReleaseSource,
    pub installed_version: ClipxVersion,
    pub auto_check: bool,
    pub last_checked: Option<i64>,
    pub cached_etag: Option<String>,
    pub check_interval: Duration,
    pub startup_delay: Duration,
}

impl UpdaterStartConfig {
    pub fn production(
        auto_check: bool,
        last_checked: Option<i64>,
        cached_etag: Option<String>,
    ) -> Self {
        let installed_version = ClipxVersion::parse_stable(clipx_core::APP_VERSION_SEMVER)
            .unwrap_or(ClipxVersion::new(0, 0, 0));
        Self {
            source: ReleaseSource::official(),
            installed_version,
            auto_check,
            last_checked,
            cached_etag,
            check_interval: DEFAULT_CHECK_INTERVAL,
            startup_delay: STARTUP_CHECK_DELAY,
        }
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn start_updater(rt: &Runtime, cfg: UpdaterStartConfig) -> UpdaterClient {
    let (req_tx, req_rx) = async_channel::bounded::<UpdaterRequest>(32);
    let (evt_tx, evt_rx) = async_channel::bounded::<UpdaterEvent>(64);
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let install_mode = InstallMode::detect();
    let installed_version = cfg.installed_version;

    if let Ok(dir) = update_temp_dir() {
        cleanup_stale_temp_files(&dir);
    }

    let worker_cancel = cancel_flag.clone();
    let worker_mode = install_mode.clone();
    rt.spawn(async move {
        let mut auto_check = cfg.auto_check;
        let mut cached_etag = cfg.cached_etag;
        let last_checked = cfg.last_checked;
        let mut checking = false;
        let mut downloading = false;
        let mut _active_staged: Option<TempPath> = None;

        let target = PlatformTarget::current();
        let initial_delay = if auto_check {
            let now = now_unix_secs();
            let elapsed = last_checked.map(|ts| now.saturating_sub(ts)).unwrap_or(i64::MAX);
            if elapsed >= cfg.check_interval.as_secs() as i64 {
                cfg.startup_delay
            } else {
                let remaining = (cfg.check_interval.as_secs() as i64 - elapsed).max(60) as u64;
                Duration::from_secs(remaining)
            }
        } else {
            cfg.check_interval
        };

        let mut next_tick = tokio::time::Instant::now() + initial_delay;

        let (internal_tx, internal_rx) = async_channel::bounded::<InternalMsg>(64);

        loop {
            tokio::select! {
                _ = tokio::time::sleep_until(next_tick) => {
                    next_tick = tokio::time::Instant::now() + cfg.check_interval;
                    if auto_check && !checking && !downloading && let Some(tgt) = target {
                        checking = true;
                        let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Checking { manual: false })).await;
                        spawn_check(
                            cfg.source.clone(),
                            cfg.installed_version,
                            tgt,
                            cached_etag.clone(),
                            false,
                            internal_tx.clone(),
                        );
                    }
                }
                Ok(msg) = internal_rx.recv() => {
                    match msg {
                        InternalMsg::CheckFinished { res, manual } => {
                            checking = false;
                            let now = now_unix_secs();
                            match res {
                                Ok(CheckOutcome::UpdateAvailable(meta)) => {
                                    if let Some(tag) = meta.etag.clone() {
                                        cached_etag = Some(tag);
                                    }
                                    let _ = evt_tx.send(UpdaterEvent::CheckCompleted {
                                        checked_at: now,
                                        etag: cached_etag.clone(),
                                        new_update: Some(meta.clone()),
                                        manual,
                                    }).await;
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::UpdateAvailable(meta))).await;
                                }
                                Ok(CheckOutcome::UpToDate { etag, .. }) => {
                                    if let Some(tag) = etag {
                                        cached_etag = Some(tag);
                                    }
                                    let _ = evt_tx.send(UpdaterEvent::CheckCompleted {
                                        checked_at: now,
                                        etag: cached_etag.clone(),
                                        new_update: None,
                                        manual,
                                    }).await;
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::UpToDate { checked_at: now })).await;
                                }
                                Ok(CheckOutcome::NotModified) => {
                                    let _ = evt_tx.send(UpdaterEvent::CheckCompleted {
                                        checked_at: now,
                                        etag: cached_etag.clone(),
                                        new_update: None,
                                        manual,
                                    }).await;
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::UpToDate { checked_at: now })).await;
                                }
                                Err(err) => {
                                    let message = if err.downcast_ref::<RateLimitError>().is_some() {
                                        "rate-limit".to_owned()
                                    } else {
                                        err.to_string()
                                    };
                                    tracing::debug!(error = %message, manual, "Update check failed");
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Failed { message, manual })).await;
                                }
                            }
                        }
                        InternalMsg::DownloadProgress { meta, downloaded, total, speed_bps } => {
                            let _ = evt_tx.try_send(UpdaterEvent::StateChanged(UpdateState::Downloading {
                                meta,
                                downloaded,
                                total,
                                speed_bps,
                            }));
                        }
                        InternalMsg::Verifying { meta } => {
                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Verifying { meta })).await;
                        }
                        InternalMsg::DownloadFinished { res } => {
                            downloading = false;
                            match res {
                                Ok(ReadyArtifact { meta, temp_path, sha256_hex }) => {
                                    let path = temp_path.to_path_buf();
                                    _active_staged = Some(temp_path);
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::ReadyToInstall {
                                        meta,
                                        staged_path: path,
                                        sha256_hex,
                                    })).await;
                                }
                                Err(DownloadError::Cancelled) => {
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Cancelled)).await;
                                }
                                Err(DownloadError::Failed(message)) => {
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Failed {
                                        message,
                                        manual: true,
                                    })).await;
                                }
                            }
                        }
                    }
                }
                req = req_rx.recv() => {
                    let Ok(req) = req else { break };
                    match req {
                        UpdaterRequest::CheckNow { manual } => {
                            if checking || downloading {
                                continue;
                            }
                            let Some(tgt) = target else {
                                let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Failed {
                                    message: "Unsupported platform/architecture".to_owned(),
                                    manual,
                                })).await;
                                continue;
                            };
                            checking = true;
                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Checking { manual })).await;
                            // Manual checks skip ETag so the user always gets a fresh verification.
                            let etag_arg = if manual { None } else { cached_etag.clone() };
                            spawn_check(
                                cfg.source.clone(),
                                cfg.installed_version,
                                tgt,
                                etag_arg,
                                manual,
                                internal_tx.clone(),
                            );
                        }
                        UpdaterRequest::StartDownload(meta) => {
                            if downloading {
                                continue; // Prevent duplicate downloads.
                            }
                            downloading = true;
                            worker_cancel.store(false, Ordering::SeqCst);
                            _active_staged = None;
                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Downloading {
                                meta: meta.clone(),
                                downloaded: 0,
                                total: meta.asset.size,
                                speed_bps: 0,
                            })).await;
                            spawn_download_and_verify(
                                cfg.source.clone(),
                                meta,
                                worker_cancel.clone(),
                                internal_tx.clone(),
                            );
                        }
                        UpdaterRequest::CancelDownload => {
                            worker_cancel.store(true, Ordering::SeqCst);
                        }
                        UpdaterRequest::InstallReady { meta, staged_path } => {
                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Installing {
                                meta: meta.clone(),
                            })).await;
                            let mode = worker_mode.clone();
                            let res = tokio::task::spawn_blocking(move || execute_install(&mode, &staged_path)).await;
                            match res {
                                Ok(Ok(())) => {
                                    let _ = evt_tx.send(UpdaterEvent::InstallLaunched).await;
                                }
                                Ok(Err(err)) => {
                                    let _ = evt_tx.send(UpdaterEvent::InstallFailed(err.to_string())).await;
                                }
                                Err(err) => {
                                    let _ = evt_tx.send(UpdaterEvent::InstallFailed(err.to_string())).await;
                                }
                            }
                        }
                        UpdaterRequest::SetAutoCheck(enabled) => {
                            auto_check = enabled;
                        }
                        UpdaterRequest::Quit => {
                            worker_cancel.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                }
            }
        }
    });

    UpdaterClient {
        tx: req_tx,
        rx: evt_tx_dummy(evt_rx),
        cancel_flag,
        install_mode,
        installed_version,
    }
}

fn evt_tx_dummy(rx: Receiver<UpdaterEvent>) -> Receiver<UpdaterEvent> {
    rx
}

enum InternalMsg {
    CheckFinished {
        res: Result<CheckOutcome>,
        manual: bool,
    },
    DownloadProgress {
        meta: ReleaseMetadata,
        downloaded: u64,
        total: Option<u64>,
        speed_bps: u64,
    },
    Verifying {
        meta: ReleaseMetadata,
    },
    DownloadFinished {
        res: std::result::Result<ReadyArtifact, DownloadError>,
    },
}

struct ReadyArtifact {
    meta: ReleaseMetadata,
    temp_path: TempPath,
    sha256_hex: String,
}

enum DownloadError {
    Cancelled,
    Failed(String),
}

fn spawn_check(
    source: ReleaseSource,
    installed: ClipxVersion,
    target: PlatformTarget,
    etag: Option<String>,
    manual: bool,
    out: Sender<InternalMsg>,
) {
    tokio::task::spawn_blocking(move || {
        let res = crate::github::check_latest_release(&source, installed, target, etag.as_deref());
        let _ = out.send_blocking(InternalMsg::CheckFinished { res, manual });
    });
}

fn spawn_download_and_verify(
    source: ReleaseSource,
    meta: ReleaseMetadata,
    cancel: Arc<AtomicBool>,
    out: Sender<InternalMsg>,
) {
    tokio::task::spawn_blocking(move || {
        let res = download_and_verify_sync(&source, &meta, &cancel, &out);
        let _ = out.send_blocking(InternalMsg::DownloadFinished { res });
    });
}

fn download_and_verify_sync(
    source: &ReleaseSource,
    meta: &ReleaseMetadata,
    cancel: &AtomicBool,
    out: &Sender<InternalMsg>,
) -> std::result::Result<ReadyArtifact, DownloadError> {
    let inner = (|| -> Result<ReadyArtifact> {
        // 1. Fetch optional SHA256SUMS.txt manifest (never sufficient alone for authenticity!).
        let mut checksums_sha256 = None;
        let mut expected_sha256 = meta.asset.sha256_digest;
        if let Some(sums_url) = meta.checksums_url.as_deref() {
            let (raw_sums, entry_digest) =
                fetch_checksums_manifest(source, sums_url, &meta.asset.name)?;
            if let Some(api_digest) = expected_sha256 {
                ensure!(
                    api_digest == entry_digest,
                    "Release API digest does not match SHA256SUMS.txt"
                );
            }
            expected_sha256 = Some(entry_digest);
            checksums_sha256 = Some(Sha256::digest(&raw_sums).into());
        }

        // 2. Stream artifact to a unique temp file in ClipX's staging dir.
        let stage_dir = update_temp_dir()?;
        let mut temp = tempfile::Builder::new()
            .prefix(".clipx-dl-")
            .tempfile_in(&stage_dir)
            .context("Failed to create temporary download file")?;

        let agent = build_http_agent(source, Duration::from_secs(600));
        let mut resp = get_validated_response(&agent, source, &meta.asset.download_url, None)?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .or(meta.asset.size);

        if let Some(t) = total {
            ensure!(
                t <= MAX_INSTALLER_BYTES,
                "Update package exceeds maximum allowed size"
            );
        }

        let mut reader = resp
            .body_mut()
            .with_config()
            .limit(MAX_INSTALLER_BYTES)
            .reader();
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut downloaded: u64 = 0;
        let started = Instant::now();
        let mut last_emit = Instant::now();

        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(anyhow::anyhow!("__CANCELLED__"));
            }
            let n = reader
                .read(&mut buf)
                .context("Update download interrupted")?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            temp.write_all(&buf[..n])
                .context("Failed to write update file to disk")?;
            downloaded += n as u64;
            if last_emit.elapsed() >= Duration::from_millis(120) {
                let secs = started.elapsed().as_secs_f64().max(0.05);
                let speed_bps = (downloaded as f64 / secs) as u64;
                let _ = out.try_send(InternalMsg::DownloadProgress {
                    meta: meta.clone(),
                    downloaded,
                    total,
                    speed_bps,
                });
                last_emit = Instant::now();
            }
        }
        temp.as_file().sync_all()?;

        if let Some(t) = total {
            ensure!(
                downloaded == t,
                "Downloaded file is incomplete ({downloaded} of {t} bytes)"
            );
        }

        // 3. Verify SHA-256 digest before anything else.
        let _ = out.send_blocking(InternalMsg::Verifying { meta: meta.clone() });
        let actual_digest: [u8; 32] = hasher.finalize().into();
        if let Some(expected) = expected_sha256 {
            ensure!(
                actual_digest == expected,
                "SHA-256 checksum mismatch for {}",
                meta.asset.name
            );
        }
        let sha256_hex = hex_lower(&actual_digest);

        // 4. Cryptographically verify authenticity & provenance via GitHub Artifact Attestations.
        // Never allow installation based solely on a co-located SHA256SUMS.txt!
        let attestations = fetch_attestations_json(source, &sha256_hex)?;
        let expected_prov = ExpectedProvenance::official(
            &meta.tag_name,
            &meta.asset.name,
            actual_digest,
            checksums_sha256,
        );
        let verified = verify_github_attestations(&attestations, &expected_prov)?;
        tracing::info!(
            version = %meta.tag_name,
            signer = %verified.signer_uri,
            log_index = %verified.log_index,
            "ClipX update authenticity and provenance verified"
        );

        let temp_path = temp.into_temp_path();
        Ok(ReadyArtifact {
            meta: meta.clone(),
            temp_path,
            sha256_hex,
        })
    })();

    match inner {
        Ok(ready) => Ok(ready),
        Err(err) if err.to_string() == "__CANCELLED__" => Err(DownloadError::Cancelled),
        Err(err) => Err(DownloadError::Failed(err.to_string())),
    }
}

fn execute_install(mode: &InstallMode, staged_path: &Path) -> Result<()> {
    match mode {
        InstallMode::LinuxAppImage {
            appimage_path,
            writable,
        } => {
            ensure!(
                *writable,
                "AppImage directory is not writable; download the update manually"
            );
            let backup = replace_appimage_atomic(staged_path, appimage_path)?;
            if let Err(err) = relaunch_appimage(appimage_path) {
                let _ = rollback_appimage(&backup, appimage_path);
                return Err(err);
            }
            // Keep backup file removed only after successful spawn (if spawn fails we rolled back above).
            let _ = fs::remove_file(&backup);
            Ok(())
        }
        InstallMode::WindowsInstaller => launch_windows_installer(staged_path),
        InstallMode::Development => {
            anyhow::bail!("Automatic installation is unavailable in development builds")
        }
    }
}
