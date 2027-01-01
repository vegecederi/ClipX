//! Asynchronous background silent updater worker: delayed startup check, periodic
//! check, exponential backoff retry with `Retry-After` support, low-memory streaming
//! HTTPS download with progress/cancel, fail-closed Sigstore provenance verification,
//! persistent offline-revalidated staging, and safe exit-time / restart application.
use crate::github::{
    CheckOutcome, MAX_INSTALLER_BYTES, PlatformTarget, RateLimitError, ReleaseMetadata,
    ReleaseSource, build_http_agent, fetch_attestations_json, fetch_checksums_manifest,
    get_validated_response, hex_lower,
};
use crate::install::{
    InstallMode, STAGING_HEADROOM_BYTES, StagedUpdateManifest, UpdaterLock,
    cleanup_stale_temp_files, clear_staged_dir, disk_space_precheck, is_version_skipped_for_auto,
    load_staged_manifest, revalidate_staged_artifact_in, save_staged_manifest, staged_dir,
    update_temp_dir,
};
use crate::sigstore::{ExpectedProvenance, verify_github_attestations};
use crate::version::ClipxVersion;
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::runtime::Runtime;

pub const DEFAULT_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
pub const STARTUP_CHECK_DELAY: Duration = Duration::from_secs(12);
pub const MIN_AUTO_CHECK_COOLDOWN_SECS: i64 = 5 * 60;
const MAX_AUTO_RETRY_ATTEMPTS: u32 = 4;

/// Computes capped exponential backoff for failed background update checks while
/// respecting any server-provided `Retry-After` duration.
pub fn retry_backoff_delay(attempt: u32, retry_after_secs: Option<u64>) -> Duration {
    let base_secs: u64 = match attempt {
        0 | 1 => 60,
        2 => 5 * 60,
        3 => 15 * 60,
        _ => 60 * 60,
    };
    let secs = retry_after_secs
        .unwrap_or(0)
        .max(base_secs)
        .min(DEFAULT_CHECK_INTERVAL.as_secs());
    Duration::from_secs(secs)
}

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
    StartDownload(Box<ReleaseMetadata>),
    CancelDownload,
    SetPrefs {
        auto_check: bool,
        auto_download: bool,
        auto_install: bool,
    },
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
}

/// Action executed by `clipx-app` after closing SQLite and dropping single-instance guards.
#[derive(Clone, Debug)]
pub struct PendingExitApply {
    pub manifest: StagedUpdateManifest,
    pub relaunch: bool,
}

/// Optional notice emitted at startup if a prior update rolled back or failed to complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupUpdateNotice {
    pub message: String,
}

#[derive(Clone)]
pub struct UpdaterClient {
    pub tx: Sender<UpdaterRequest>,
    pub rx: Receiver<UpdaterEvent>,
    cancel_flag: Arc<AtomicBool>,
    staged_manifest: Arc<Mutex<Option<StagedUpdateManifest>>>,
    pending_exit_apply: Arc<Mutex<Option<PendingExitApply>>>,
    pub install_mode: InstallMode,
    pub installed_version: ClipxVersion,
    pub staging_dir: PathBuf,
}

impl UpdaterClient {
    /// Returns whether the request reached the worker.
    pub fn check_now(&self, manual: bool) -> bool {
        self.tx
            .try_send(UpdaterRequest::CheckNow { manual })
            .is_ok()
    }

    pub fn start_download(&self, meta: ReleaseMetadata) {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let _ = self
            .tx
            .try_send(UpdaterRequest::StartDownload(Box::new(meta)));
    }

    pub fn cancel_download(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.try_send(UpdaterRequest::CancelDownload);
    }

    pub fn set_prefs(&self, auto_check: bool, auto_download: bool, auto_install: bool) {
        let _ = self.tx.try_send(UpdaterRequest::SetPrefs {
            auto_check,
            auto_download,
            auto_install,
        });
    }

    pub fn current_staged_manifest(&self) -> Option<StagedUpdateManifest> {
        self.staged_manifest
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// Requests that `clipx-app` apply the verified staged update once all stores
    /// and window guards have closed cleanly.
    pub fn schedule_apply_on_exit(&self, relaunch: bool) -> bool {
        let Some(manifest) = self.current_staged_manifest() else {
            return false;
        };
        if let Ok(mut slot) = self.pending_exit_apply.lock() {
            *slot = Some(PendingExitApply { manifest, relaunch });
            true
        } else {
            false
        }
    }

    pub fn clear_apply_on_exit(&self) {
        if let Ok(mut slot) = self.pending_exit_apply.lock() {
            *slot = None;
        }
    }

    /// Consumes the scheduled exit-apply request (called by `clipx-app` after shutdown).
    pub fn take_pending_exit_apply(&self) -> Option<PendingExitApply> {
        self.pending_exit_apply
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    pub fn quit(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let _ = self.tx.try_send(UpdaterRequest::Quit);
    }
}

pub struct UpdaterStartConfig {
    pub source: ReleaseSource,
    pub installed_version: ClipxVersion,
    pub install_mode: Option<InstallMode>,
    pub staging_dir: Option<PathBuf>,
    pub auto_check: bool,
    pub auto_download: bool,
    pub auto_install: bool,
    pub last_checked: Option<i64>,
    pub cached_etag: Option<String>,
    pub check_interval: Duration,
    pub startup_delay: Duration,
    pub startup_notice: Option<StartupUpdateNotice>,
}

impl UpdaterStartConfig {
    pub fn production(
        auto_check: bool,
        auto_download: bool,
        auto_install: bool,
        last_checked: Option<i64>,
        cached_etag: Option<String>,
        startup_notice: Option<StartupUpdateNotice>,
    ) -> Self {
        let installed_version = ClipxVersion::parse_stable(clipx_core::APP_VERSION_SEMVER)
            .unwrap_or(ClipxVersion::new(0, 0, 0));
        Self {
            source: ReleaseSource::official(),
            installed_version,
            install_mode: None,
            staging_dir: None,
            auto_check,
            auto_download,
            auto_install,
            last_checked,
            cached_etag,
            check_interval: DEFAULT_CHECK_INTERVAL,
            startup_delay: STARTUP_CHECK_DELAY,
            startup_notice,
        }
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn release_meta_from_manifest(m: &StagedUpdateManifest) -> Option<ReleaseMetadata> {
    let version = ClipxVersion::parse_stable(&m.tag_name)?;
    let sha256_digest = crate::github::parse_sha256_hex(&m.sha256_hex).ok();
    Some(ReleaseMetadata {
        version,
        tag_name: m.tag_name.clone(),
        html_url: m.html_url.clone(),
        asset: crate::github::ReleaseAssetInfo {
            name: m.asset_name.clone(),
            download_url: m.html_url.clone(),
            size: Some(m.size_bytes),
            sha256_digest,
        },
        checksums_url: None,
        etag: None,
    })
}

pub fn start_updater(rt: &Runtime, cfg: UpdaterStartConfig) -> UpdaterClient {
    let (req_tx, req_rx) = async_channel::bounded::<UpdaterRequest>(32);
    let (evt_tx, evt_rx) = async_channel::bounded::<UpdaterEvent>(64);
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let install_mode = cfg.install_mode.unwrap_or_else(InstallMode::detect);
    let installed_version = cfg.installed_version;
    let stage_base = cfg
        .staging_dir
        .or_else(|| update_temp_dir().ok())
        .unwrap_or_else(|| std::env::temp_dir().join("clipx-updates"));
    let _ = fs::create_dir_all(&stage_base);
    cleanup_stale_temp_files(&stage_base);

    let staged_manifest: Arc<Mutex<Option<StagedUpdateManifest>>> = Arc::new(Mutex::new(None));
    let pending_exit_apply: Arc<Mutex<Option<PendingExitApply>>> = Arc::new(Mutex::new(None));

    // Restore any already-verified staged update on disk (or discard obsolete/tampered ones).
    let restored_ready = if let (Some(target), Some(manifest)) =
        (PlatformTarget::current(), load_staged_manifest(&stage_base))
    {
        if revalidate_staged_artifact_in(&stage_base, &manifest, installed_version, target).is_ok()
            && let Some(meta) = release_meta_from_manifest(&manifest)
        {
            if let Ok(mut slot) = staged_manifest.lock() {
                *slot = Some(manifest.clone());
            }
            Some((meta, manifest))
        } else {
            clear_staged_dir(&stage_base);
            None
        }
    } else {
        None
    };

    let worker_cancel = cancel_flag.clone();
    let worker_mode = install_mode.clone();
    let worker_staged_manifest = staged_manifest.clone();
    let worker_stage_base = stage_base.clone();
    let worker_startup_notice = cfg.startup_notice;
    rt.spawn(async move {
        let mut auto_check = cfg.auto_check;
        let mut auto_download = cfg.auto_download;
        let mut _auto_install = cfg.auto_install;
        let mut cached_etag = cfg.cached_etag;
        let mut checking = false;
        let mut downloading = false;
        let mut retry_attempts: u32 = 0;

        if let Some((meta, manifest)) = restored_ready {
            let _ = evt_tx
                .send(UpdaterEvent::StateChanged(UpdateState::ReadyToInstall {
                    meta,
                    staged_path: manifest.payload_path,
                    sha256_hex: manifest.sha256_hex,
                }))
                .await;
        } else if let Some(notice) = worker_startup_notice {
            let _ = evt_tx
                .send(UpdaterEvent::StateChanged(UpdateState::Failed {
                    message: notice.message,
                    manual: true,
                }))
                .await;
        }

        let target = PlatformTarget::current();
        let initial_delay = if auto_check {
            let elapsed = cfg
                .last_checked
                .map(|ts| now_unix_secs().saturating_sub(ts))
                .unwrap_or(i64::MAX);
            if elapsed >= MIN_AUTO_CHECK_COOLDOWN_SECS {
                cfg.startup_delay
            } else {
                let remaining = (MIN_AUTO_CHECK_COOLDOWN_SECS - elapsed).max(30) as u64;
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
                                    retry_attempts = 0;
                                    next_tick = tokio::time::Instant::now() + cfg.check_interval;
                                    if let Some(tag) = meta.etag.clone() {
                                        cached_etag = Some(tag);
                                    }
                                    let _ = evt_tx.send(UpdaterEvent::CheckCompleted {
                                        checked_at: now,
                                        etag: cached_etag.clone(),
                                        new_update: Some(meta.clone()),
                                        manual,
                                    }).await;

                                    let already_staged = worker_staged_manifest
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.as_ref().map(|m| m.tag_name == meta.tag_name))
                                        .unwrap_or(false);
                                    if already_staged {
                                        if let Some(m) = worker_staged_manifest.lock().ok().and_then(|g| g.clone()) {
                                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::ReadyToInstall {
                                                meta,
                                                staged_path: m.payload_path,
                                                sha256_hex: m.sha256_hex,
                                            })).await;
                                        }
                                        continue;
                                    }

                                    let should_auto_dl = auto_download
                                        && worker_mode.can_auto_install()
                                        && !downloading
                                        && !is_version_skipped_for_auto(&worker_stage_base, &meta.tag_name);

                                    if should_auto_dl {
                                        downloading = true;
                                        worker_cancel.store(false, Ordering::SeqCst);
                                        let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Downloading {
                                            meta: meta.clone(),
                                            downloaded: 0,
                                            total: meta.asset.size,
                                            speed_bps: 0,
                                        })).await;
                                        spawn_download_and_verify(
                                            cfg.source.clone(),
                                            meta,
                                            cfg.installed_version,
                                            target,
                                            worker_stage_base.clone(),
                                            worker_cancel.clone(),
                                            internal_tx.clone(),
                                        );
                                    } else {
                                        let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::UpdateAvailable(meta))).await;
                                    }
                                }
                                Ok(CheckOutcome::UpToDate { etag, .. }) => {
                                    retry_attempts = 0;
                                    next_tick = tokio::time::Instant::now() + cfg.check_interval;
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
                                    retry_attempts = 0;
                                    next_tick = tokio::time::Instant::now() + cfg.check_interval;
                                    let _ = evt_tx.send(UpdaterEvent::CheckCompleted {
                                        checked_at: now,
                                        etag: cached_etag.clone(),
                                        new_update: None,
                                        manual,
                                    }).await;
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::UpToDate { checked_at: now })).await;
                                }
                                Err(err) => {
                                    let retry_after = err
                                        .downcast_ref::<RateLimitError>()
                                        .and_then(|e| e.retry_after_secs);
                                    let message = if err.downcast_ref::<RateLimitError>().is_some() {
                                        "rate-limit".to_owned()
                                    } else {
                                        err.to_string()
                                    };
                                    if !manual && auto_check && retry_attempts < MAX_AUTO_RETRY_ATTEMPTS {
                                        retry_attempts += 1;
                                        let delay = retry_backoff_delay(retry_attempts, retry_after);
                                        next_tick = tokio::time::Instant::now() + delay;
                                        tracing::debug!(
                                            error = %message,
                                            attempt = retry_attempts,
                                            backoff_secs = delay.as_secs(),
                                            "Background update check failed; scheduling retry"
                                        );
                                    } else if let Some(secs) = retry_after {
                                        next_tick = tokio::time::Instant::now() + Duration::from_secs(secs.min(cfg.check_interval.as_secs()));
                                    }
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
                            match *res {
                                Ok(ReadyArtifact { meta, manifest }) => {
                                    let staged_path = manifest.payload_path.clone();
                                    let sha256_hex = manifest.sha256_hex.clone();
                                    if let Ok(mut slot) = worker_staged_manifest.lock() {
                                        *slot = Some(manifest);
                                    }
                                    let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::ReadyToInstall {
                                        meta,
                                        staged_path,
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
                            if manual {
                                retry_attempts = 0;
                            }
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
                            let meta = *meta;
                            if downloading {
                                continue; // Prevent duplicate downloads.
                            }
                            if let Some(m) = worker_staged_manifest.lock().ok().and_then(|g| g.clone())
                                && m.tag_name == meta.tag_name
                                && m.payload_path.is_file()
                            {
                                let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::ReadyToInstall {
                                    meta,
                                    staged_path: m.payload_path,
                                    sha256_hex: m.sha256_hex,
                                })).await;
                                continue;
                            }
                            downloading = true;
                            worker_cancel.store(false, Ordering::SeqCst);
                            let _ = evt_tx.send(UpdaterEvent::StateChanged(UpdateState::Downloading {
                                meta: meta.clone(),
                                downloaded: 0,
                                total: meta.asset.size,
                                speed_bps: 0,
                            })).await;
                            spawn_download_and_verify(
                                cfg.source.clone(),
                                meta,
                                cfg.installed_version,
                                target,
                                worker_stage_base.clone(),
                                worker_cancel.clone(),
                                internal_tx.clone(),
                            );
                        }
                        UpdaterRequest::CancelDownload => {
                            worker_cancel.store(true, Ordering::SeqCst);
                        }
                        UpdaterRequest::SetPrefs {
                            auto_check: ac,
                            auto_download: ad,
                            auto_install: ai,
                        } => {
                            auto_check = ac;
                            auto_download = ad;
                            _auto_install = ai;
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
        rx: evt_rx,
        cancel_flag,
        staged_manifest,
        pending_exit_apply,
        install_mode,
        installed_version,
        staging_dir: stage_base,
    }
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
        res: Box<std::result::Result<ReadyArtifact, DownloadError>>,
    },
}

struct ReadyArtifact {
    meta: ReleaseMetadata,
    manifest: StagedUpdateManifest,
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
    installed: ClipxVersion,
    target: Option<PlatformTarget>,
    stage_base: PathBuf,
    cancel: Arc<AtomicBool>,
    out: Sender<InternalMsg>,
) {
    tokio::task::spawn_blocking(move || {
        let res = download_and_verify_sync(
            &source,
            &meta,
            installed,
            target,
            &stage_base,
            &cancel,
            &out,
        );
        let _ = out.send_blocking(InternalMsg::DownloadFinished { res: Box::new(res) });
    });
}

fn download_and_verify_sync(
    source: &ReleaseSource,
    meta: &ReleaseMetadata,
    installed: ClipxVersion,
    target: Option<PlatformTarget>,
    stage_base: &Path,
    cancel: &AtomicBool,
    out: &Sender<InternalMsg>,
) -> std::result::Result<ReadyArtifact, DownloadError> {
    let inner = (|| -> Result<ReadyArtifact> {
        let target = target.context("Unsupported platform/architecture")?;
        ensure!(
            meta.version.is_newer_than(installed),
            "Refusing to download downgrade or duplicate version"
        );
        let _lock = UpdaterLock::try_acquire(stage_base)?;

        // Precheck disk space before streaming to disk.
        let required = meta
            .asset
            .size
            .unwrap_or(0)
            .saturating_mul(2)
            .saturating_add(STAGING_HEADROOM_BYTES);
        disk_space_precheck(stage_base, required)?;

        // 1. Fetch optional SHA256SUMS.txt manifest (never sufficient alone for authenticity!).
        let mut checksums_sha256: Option<[u8; 32]> = None;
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

        // 2. Stream artifact to a unique temp file in ClipX's staging dir (64 KiB buffer).
        fs::create_dir_all(stage_base)?;
        let mut temp = tempfile::Builder::new()
            .prefix(".clipx-dl-")
            .tempfile_in(stage_base)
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
            disk_space_precheck(
                stage_base,
                t.saturating_mul(2).saturating_add(STAGING_HEADROOM_BYTES),
            )?;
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

        // 5. Persist verified payload + raw attestation bundle + manifest for offline revalidation at apply time.
        let sdir = staged_dir(stage_base);
        clear_staged_dir(stage_base);
        fs::create_dir_all(&sdir)?;

        let payload_path = sdir.join(&meta.asset.name);
        temp.persist(&payload_path)
            .map_err(|e| anyhow::anyhow!("Failed to finalize staged update: {}", e.error))?;

        let att_path = sdir.join("attestation.json");
        {
            let mut att_file = tempfile::Builder::new()
                .prefix(".clipx-meta-")
                .suffix(".tmp")
                .tempfile_in(&sdir)?;
            att_file.write_all(&attestations)?;
            att_file.as_file().sync_all()?;
            att_file
                .persist(&att_path)
                .map_err(|e| anyhow::anyhow!("Failed to save attestation bundle: {}", e.error))?;
        }

        let manifest = StagedUpdateManifest {
            tag_name: meta.tag_name.clone(),
            html_url: meta.html_url.clone(),
            asset_name: meta.asset.name.clone(),
            sha256_hex,
            size_bytes: downloaded,
            checksums_sha256_hex: checksums_sha256.as_ref().map(|d| hex_lower(d)),
            platform: target.id().to_owned(),
            installed_from_version: installed.to_tag(),
            signer_uri: verified.signer_uri,
            log_index: verified.log_index,
            payload_path,
            attestation_path: att_path,
        };
        save_staged_manifest(stage_base, &manifest)?;

        Ok(ReadyArtifact {
            meta: meta.clone(),
            manifest,
        })
    })();

    match inner {
        Ok(ready) => Ok(ready),
        Err(err) if err.to_string() == "__CANCELLED__" => Err(DownloadError::Cancelled),
        Err(err) => Err(DownloadError::Failed(err.to_string())),
    }
}
