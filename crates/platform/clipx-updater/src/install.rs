//! Platform installation detection, persistent staging manifest, single-instance
//! updater lock, offline cryptographic revalidation, safe atomic replacement,
//! Windows silent Inno Setup handoff, and startup confirmation / rollback recovery.
//!
//! - Linux AppImage: detects real `APPIMAGE` path (never `/tmp/.mount_*`), checks
//!   writability and excludes package-manager paths, preserves executable bits,
//!   keeps a `.bak` backup until startup confirmation, atomically replaces via
//!   same-volume sibling temp + `rename`, and supports rollback on spawn/startup failure.
//! - Windows (Inno Setup): launches the verified installer silently with official
//!   Inno Setup flags (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`),
//!   preserves install dir/shortcuts/privileges, respects UAC/SmartScreen, logs output
//!   to `updates/inno-update.log`, and relaunches only when `/CLIPX_RELAUNCH=1`.
//! - Development builds (`target/debug`, `target/release`, Cargo runs): check-only,
//!   auto-install explicitly disabled.
use crate::github::{
    MAX_ATTESTATION_BYTES, MAX_INSTALLER_BYTES, PlatformTarget, hex_lower, parse_sha256_hex,
};
use crate::sigstore::{ExpectedProvenance, VerifiedProvenance, verify_github_attestations};
use crate::version::ClipxVersion;
use anyhow::{Context, Result, bail, ensure};
use clipx_platform::storage::{VolumeStatus, query_volume_for_path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const STAGING_HEADROOM_BYTES: u64 = 64 * 1024 * 1024;
const STAGED_DIR_NAME: &str = "staged";
const MANIFEST_FILE_NAME: &str = "manifest.json";
const PENDING_FILE_NAME: &str = "pending-launch.json";
const SKIPPED_FILE_NAME: &str = "skipped-auto-versions.json";
const LOCK_FILE_NAME: &str = ".clipx-updater.lock";
const INNO_LOG_FILE_NAME: &str = "inno-update.log";
const MAX_PENDING_ATTEMPTS: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallMode {
    /// Running from a Linux AppImage at the given real path on disk.
    LinuxAppImage {
        appimage_path: PathBuf,
        writable: bool,
    },
    /// Installed Windows desktop build updated through the official Inno Setup installer.
    WindowsInstaller,
    /// Cargo / `target/debug` / `target/release` or unsupported package layout.
    Development,
}

impl InstallMode {
    /// Detects how the currently running ClipX binary was installed.
    pub fn detect() -> Self {
        let exe = std::env::current_exe().ok();
        let appimage_env = std::env::var_os("APPIMAGE").map(PathBuf::from);
        Self::detect_from(
            std::env::consts::OS,
            exe.as_deref(),
            appimage_env.as_deref(),
        )
    }

    /// Testable detector that does not depend on process globals.
    pub fn detect_from(os: &str, exe: Option<&Path>, appimage_env: Option<&Path>) -> Self {
        if let Some(exe_path) = exe
            && is_dev_executable_path(exe_path)
        {
            return Self::Development;
        }
        if os == "linux"
            && let Some(appimage) = appimage_env
        {
            let real = fs::canonicalize(appimage).unwrap_or_else(|_| appimage.to_path_buf());
            // Reject symlinks to non-files, mounted AppImage FUSE paths, and system package paths.
            if real.is_file()
                && !is_appimage_mount_path(&real)
                && !is_package_manager_managed(&real)
            {
                let writable = is_parent_dir_writable(&real);
                return Self::LinuxAppImage {
                    appimage_path: real,
                    writable,
                };
            }
        }
        if os == "windows" {
            return Self::WindowsInstaller;
        }
        Self::Development
    }

    pub fn can_auto_install(&self) -> bool {
        match self {
            Self::LinuxAppImage { writable, .. } => *writable,
            Self::WindowsInstaller => true,
            Self::Development => false,
        }
    }
}

/// Snapshot metadata of user data backed up before applying an update.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateDbSnapshot {
    pub dir: PathBuf,
    pub sqlite_path: PathBuf,
    pub settings_path: Option<PathBuf>,
    pub schema_version: u32,
}

/// Persistent metadata describing a cryptographically verified update staged on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedUpdateManifest {
    pub tag_name: String,
    pub html_url: String,
    pub asset_name: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub checksums_sha256_hex: Option<String>,
    pub platform: String,
    pub installed_from_version: String,
    pub signer_uri: String,
    pub log_index: String,
    pub payload_path: PathBuf,
    pub attestation_path: PathBuf,
}

/// Tracks an update that has been applied (or handed off to Inno Setup) and awaits
/// startup health confirmation before removing rollback backups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingLaunchRecord {
    pub from_version: String,
    pub target_version: String,
    pub platform: String,
    pub target_path: Option<PathBuf>,
    pub backup_path: Option<PathBuf>,
    pub db_backup: Option<UpdateDbSnapshot>,
    pub inno_log_path: Option<PathBuf>,
    pub attempts: u32,
    pub created_at: i64,
    pub relaunch: bool,
}

/// Result of inspecting `pending-launch.json` at application startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupUpdateOutcome {
    None,
    /// Installed binary matches `target_version`; caller should confirm after DB opens,
    /// or call `rollback_after_startup_failure_in` if opening the DB fails.
    AwaitingConfirmation {
        target_version: String,
        record: Box<PendingLaunchRecord>,
    },
    /// Previous update crashed repeatedly and was automatically rolled back.
    RolledBack {
        target_version: String,
        from_version: String,
        reason: String,
        db_restored: bool,
    },
    /// Update was launched but the installed version did not advance (e.g. Inno Setup failed/canceled).
    Failed {
        target_version: String,
        reason: String,
    },
}

/// Non-blocking OS-level exclusive lock preventing concurrent updater operations.
/// Released automatically by the kernel when dropped or if the process terminates.
pub struct UpdaterLock {
    _file: File,
}

impl UpdaterLock {
    pub fn try_acquire(updates_dir: &Path) -> Result<Self> {
        fs::create_dir_all(updates_dir).context("Failed to create updates directory")?;
        let lock_path = updates_dir.join(LOCK_FILE_NAME);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
            .context("Failed to open updater lock file")?;
        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(std::fs::TryLockError::WouldBlock) => {
                bail!("Another ClipX update operation is already running")
            }
            Err(std::fs::TryLockError::Error(err)) => {
                Err(err).context("Failed to acquire updater lock")
            }
        }
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path.parent().context("Target JSON path has no parent")?;
    fs::create_dir_all(parent)?;
    let bytes = serde_json::to_vec_pretty(value)?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".clipx-meta-")
        .suffix(".tmp")
        .tempfile_in(parent)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| {
        anyhow::anyhow!("Failed to atomically write {}: {}", path.display(), e.error)
    })?;
    Ok(())
}

fn is_dev_executable_path(path: &Path) -> bool {
    let s = path.to_string_lossy().replace('\\', "/");
    s.contains("/target/debug/") || s.contains("/target/release/")
}

fn is_appimage_mount_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with("/tmp/.mount_")
}

/// Refuses to overwrite binaries belonging to OS package managers even if writable.
pub fn is_package_manager_managed(path: &Path) -> bool {
    let s = path.to_string_lossy().replace('\\', "/");
    [
        "/usr/",
        "/nix/store/",
        "/snap/",
        "/var/lib/flatpak/",
        "/opt/homebrew/",
    ]
    .iter()
    .any(|prefix| s.starts_with(prefix))
}

/// Checks if the directory containing `target` permits creating a temp file for atomic rename.
pub fn is_parent_dir_writable(target: &Path) -> bool {
    let Some(parent) = target.parent() else {
        return false;
    };
    if !parent.is_dir() {
        return false;
    }
    tempfile::NamedTempFile::new_in(parent).is_ok()
}

/// Checks available disk space on the volume backing `dir` before downloading or replacing.
/// Returns `Ok(())` when free space cannot be queried (e.g. virtual filesystem), while failing
/// closed whenever a real volume reports insufficient capacity.
pub fn disk_space_precheck(dir: &Path, required_bytes: u64) -> Result<()> {
    if required_bytes == 0 {
        return Ok(());
    }
    let check_path = if dir.exists() {
        dir
    } else {
        dir.parent().unwrap_or(dir)
    };
    if let VolumeStatus::Available(info) = query_volume_for_path(check_path) {
        ensure!(
            info.available_bytes >= required_bytes,
            "Insufficient disk space on {} (need {} MiB, {} MiB available)",
            info.label,
            required_bytes.div_ceil(1024 * 1024),
            info.available_bytes / (1024 * 1024)
        );
    }
    Ok(())
}

/// Directory holding verified staged update artifacts (`payload`, `attestation.json`, `manifest.json`).
pub fn staged_dir(updates_dir: &Path) -> PathBuf {
    updates_dir.join(STAGED_DIR_NAME)
}

pub fn manifest_path(updates_dir: &Path) -> PathBuf {
    staged_dir(updates_dir).join(MANIFEST_FILE_NAME)
}

pub fn pending_launch_path(updates_dir: &Path) -> PathBuf {
    updates_dir.join(PENDING_FILE_NAME)
}

pub fn inno_log_path(updates_dir: &Path) -> PathBuf {
    updates_dir.join(INNO_LOG_FILE_NAME)
}

pub fn save_staged_manifest(updates_dir: &Path, manifest: &StagedUpdateManifest) -> Result<()> {
    write_json_atomic(&manifest_path(updates_dir), manifest)
}

pub fn load_staged_manifest(updates_dir: &Path) -> Option<StagedUpdateManifest> {
    let path = manifest_path(updates_dir);
    let meta = fs::symlink_metadata(&path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn clear_staged_dir(updates_dir: &Path) {
    let dir = staged_dir(updates_dir);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}

fn skipped_versions_path(updates_dir: &Path) -> PathBuf {
    updates_dir.join(SKIPPED_FILE_NAME)
}

/// Returns `true` if automatic download/install should skip `tag` because a previous
/// launch of that version crashed and triggered rollback.
pub fn is_version_skipped_for_auto(updates_dir: &Path, tag: &str) -> bool {
    let Ok(bytes) = fs::read(skipped_versions_path(updates_dir)) else {
        return false;
    };
    let Ok(list) = serde_json::from_slice::<Vec<String>>(&bytes) else {
        return false;
    };
    list.iter().any(|v| v == tag)
}

pub fn mark_version_skipped_for_auto(updates_dir: &Path, tag: &str) -> Result<()> {
    let path = skipped_versions_path(updates_dir);
    let mut list: Vec<String> = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if !list.iter().any(|v| v == tag) {
        list.push(tag.to_owned());
    }
    write_json_atomic(&path, &list)
}

fn ensure_regular_file_inside(root: &Path, path: &Path, label: &str) -> Result<u64> {
    let meta = fs::symlink_metadata(path).with_context(|| format!("Cannot inspect {label}"))?;
    ensure!(
        !meta.file_type().is_symlink(),
        "Refusing symlink for {label}"
    );
    ensure!(meta.is_file(), "{label} is not a regular file");
    let canon_root = fs::canonicalize(root).context("Cannot resolve staging root")?;
    let canon_file = fs::canonicalize(path).with_context(|| format!("Cannot resolve {label}"))?;
    ensure!(
        canon_file.starts_with(&canon_root),
        "{label} escapes ClipX staging directory"
    );
    Ok(meta.len())
}

fn hash_file_streaming(path: &Path, max_bytes: u64) -> Result<(u64, [u8; 32])> {
    let mut file = File::open(path).context("Failed to open staged file for verification")?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total = total
            .checked_add(n as u64)
            .context("File size overflow during verification")?;
        ensure!(total <= max_bytes, "Staged file exceeds maximum size limit");
        hasher.update(&buf[..n]);
    }
    Ok((total, hasher.finalize().into()))
}

/// Offline fail-closed revalidation of a staged update before applying it.
///
/// Enforces: target platform/arch match, strict anti-downgrade, expected filename,
/// symlink/path-escape rejection, exact size + SHA-256 recomputation, and offline
/// Sigstore v0.3 GitHub Artifact Attestation verification against pinned roots.
pub fn revalidate_staged_artifact_in(
    updates_dir: &Path,
    manifest: &StagedUpdateManifest,
    installed_version: ClipxVersion,
    target: PlatformTarget,
) -> Result<VerifiedProvenance> {
    ensure!(
        manifest.platform == target.id(),
        "Staged update platform {} does not match {}",
        manifest.platform,
        target.id()
    );
    let target_ver = ClipxVersion::parse_stable(&manifest.tag_name)
        .context("Staged update tag is not a valid stable version")?;
    ensure!(
        target_ver.is_newer_than(installed_version),
        "Refusing downgrade or duplicate install ({} <= {})",
        target_ver,
        installed_version
    );
    let expected_name = target.expected_asset_name(target_ver);
    ensure!(
        manifest.asset_name == expected_name,
        "Staged asset filename {} does not match expected {expected_name}",
        manifest.asset_name
    );

    let stage_root = staged_dir(updates_dir);
    let payload_len =
        ensure_regular_file_inside(&stage_root, &manifest.payload_path, "staged update payload")?;
    ensure!(
        payload_len <= MAX_INSTALLER_BYTES,
        "Staged update exceeds maximum allowed size"
    );
    ensure!(
        payload_len == manifest.size_bytes,
        "Staged update size changed on disk ({payload_len} != {})",
        manifest.size_bytes
    );

    let att_len = ensure_regular_file_inside(
        &stage_root,
        &manifest.attestation_path,
        "staged attestation bundle",
    )?;
    ensure!(
        att_len <= MAX_ATTESTATION_BYTES,
        "Staged attestation bundle exceeds maximum allowed size"
    );

    let expected_sha = parse_sha256_hex(&manifest.sha256_hex)?;
    let (_, actual_sha) = hash_file_streaming(&manifest.payload_path, MAX_INSTALLER_BYTES)?;
    ensure!(
        actual_sha == expected_sha,
        "Staged update SHA-256 verification failed"
    );

    let checksums_sha = manifest
        .checksums_sha256_hex
        .as_deref()
        .map(parse_sha256_hex)
        .transpose()?;
    let att_bytes =
        fs::read(&manifest.attestation_path).context("Failed to read staged attestation bundle")?;
    let expected_prov = ExpectedProvenance::official(
        &manifest.tag_name,
        &manifest.asset_name,
        actual_sha,
        checksums_sha,
    );
    let verified = verify_github_attestations(&att_bytes, &expected_prov)?;
    ensure!(
        hex_lower(&actual_sha) == manifest.sha256_hex.to_ascii_lowercase(),
        "Digest normalization mismatch"
    );
    Ok(verified)
}

/// Atomically replaces `target` AppImage with the verified `staged` file, keeping
/// a backup sibling for rollback if rename, permission setup, or startup fails.
///
/// Returns the backup path so the caller can confirm and remove it or restore it on failure.
pub fn replace_appimage_atomic(staged: &Path, target: &Path) -> Result<PathBuf> {
    ensure!(staged.is_file(), "Staged AppImage does not exist");
    ensure!(
        !is_appimage_mount_path(target),
        "Refusing to modify mounted AppImage filesystem"
    );
    ensure!(
        !is_package_manager_managed(target),
        "Refusing to modify package-manager-owned executable"
    );
    let target_meta = fs::symlink_metadata(target).context("Cannot inspect target AppImage")?;
    ensure!(
        !target_meta.file_type().is_symlink(),
        "Refusing to replace symlink target AppImage"
    );
    let staged_meta = fs::symlink_metadata(staged).context("Cannot inspect staged AppImage")?;
    ensure!(
        !staged_meta.file_type().is_symlink(),
        "Refusing to install from symlink file"
    );
    let parent = target
        .parent()
        .context("Target AppImage has no parent directory")?;
    let file_name = target
        .file_name()
        .context("Target AppImage has no filename")?
        .to_string_lossy();

    // Ensure executable permissions before replacing.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let orig_mode = target_meta.permissions().mode() & 0o777;
        let new_mode = orig_mode | 0o111;
        fs::set_permissions(staged, fs::Permissions::from_mode(new_mode))
            .context("Failed to set executable permissions on new AppImage")?;
    }

    // Copy to a sibling temp file on the same filesystem so `rename` is guaranteed atomic.
    let mut sibling = tempfile::Builder::new()
        .prefix(".clipx-update-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .context("Target AppImage directory is not writable")?;
    {
        let mut src = fs::File::open(staged).context("Failed to open staged AppImage")?;
        std::io::copy(&mut src, &mut sibling)
            .context("Failed to stage AppImage on target volume")?;
        sibling.as_file().sync_all()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let orig_mode = target_meta.permissions().mode() & 0o777;
        sibling
            .as_file()
            .set_permissions(fs::Permissions::from_mode(orig_mode | 0o111))?;
    }
    let staged_sibling = sibling.into_temp_path();

    // Preserve previous version as backup for rollback.
    let backup = parent.join(format!(".{file_name}.bak"));
    if let Ok(bm) = fs::symlink_metadata(&backup) {
        ensure!(
            !bm.file_type().is_symlink(),
            "Refusing to overwrite symlink backup file"
        );
        let _ = fs::remove_file(&backup);
    }
    fs::hard_link(target, &backup)
        .or_else(|_| fs::copy(target, &backup).map(|_| ()))
        .context("Failed to create rollback backup of current AppImage")?;

    if let Err(err) = fs::rename(&staged_sibling, target) {
        // Attempt rollback if target somehow moved.
        if !target.exists() && backup.exists() {
            let _ = fs::rename(&backup, target);
        }
        bail!("Atomic AppImage replacement failed: {err}");
    }

    Ok(backup)
}

/// Restores the backup AppImage created by `replace_appimage_atomic`.
pub fn rollback_appimage(backup: &Path, target: &Path) -> Result<()> {
    let bm = fs::symlink_metadata(backup).context("Rollback backup file is missing")?;
    ensure!(
        !bm.file_type().is_symlink() && bm.is_file(),
        "Rollback backup is not a regular file"
    );
    ensure!(
        !is_appimage_mount_path(target) && !is_package_manager_managed(target),
        "Refusing to rollback onto protected path"
    );
    if let Ok(tm) = fs::symlink_metadata(target) {
        ensure!(
            !tm.file_type().is_symlink(),
            "Refusing to rollback onto symlink target"
        );
    }
    fs::rename(backup, target).context("Failed to restore previous AppImage from backup")?;
    Ok(())
}

/// Spawns the newly installed AppImage detached so ClipX can exit cleanly.
pub fn relaunch_appimage(target: &Path) -> Result<()> {
    ensure!(target.is_file(), "Updated AppImage does not exist");
    let mut cmd = std::process::Command::new(target);
    cmd.env("CLIPX_AFTER_UPDATE", "400")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Detach into its own process group so exiting ClipX does not terminate the relaunched AppImage.
        cmd.process_group(0);
    }
    cmd.spawn().context("Failed to launch updated AppImage")?;
    Ok(())
}

/// Builds official silent Inno Setup arguments safely as discrete argv tokens (no shell).
pub fn windows_installer_args(relaunch: bool, log_path: Option<&Path>) -> Result<Vec<String>> {
    let mut args = vec![
        "/VERYSILENT".to_owned(),
        "/SUPPRESSMSGBOXES".to_owned(),
        "/NORESTART".to_owned(),
        "/CLOSEAPPLICATIONS".to_owned(),
    ];
    if relaunch {
        args.push("/RESTARTAPPLICATIONS".to_owned());
        args.push("/CLIPX_RELAUNCH=1".to_owned());
    }
    if let Some(log) = log_path {
        let s = log.to_string_lossy();
        ensure!(
            !s.is_empty() && !s.chars().any(|c| c.is_control()),
            "Unsafe characters in installer log path"
        );
        args.push(format!("/LOG={s}"));
    }
    Ok(args)
}

/// Launches the verified Windows Inno Setup installer silently without a console window,
/// preserving the existing directory, shortcuts, and user privilege mode, and respecting
/// UAC / SmartScreen.
pub fn launch_windows_installer(
    installer_path: &Path,
    relaunch: bool,
    log_path: Option<&Path>,
) -> Result<()> {
    ensure!(
        installer_path.is_file(),
        "Verified Windows installer file is missing"
    );
    let meta = fs::symlink_metadata(installer_path)?;
    ensure!(
        !meta.file_type().is_symlink(),
        "Refusing to execute symlinked installer"
    );
    let args = windows_installer_args(relaunch, log_path)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new(installer_path);
        cmd.args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.spawn().context("Failed to launch Windows installer")?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = args;
        bail!("Windows installer launch is only supported on Windows");
    }
}

/// Transactionally applies a verified staged update after acquiring the exclusive lock.
///
/// - Linux AppImage: revalidates offline, checks disk space, atomically replaces target
///   keeping `.bak` + `pending-launch.json` until startup confirmation, and relaunches
///   only when `relaunch` is `true` (rolls back immediately if spawn fails).
/// - Windows Inno Setup: revalidates offline, checks disk space, writes `pending-launch.json`,
///   and spawns the official silent installer detached (removes pending marker if spawn fails).
pub fn apply_prepared_update_in(
    updates_dir: &Path,
    mode: &InstallMode,
    manifest: &StagedUpdateManifest,
    installed_version: ClipxVersion,
    target: PlatformTarget,
    db_backup: Option<UpdateDbSnapshot>,
    relaunch: bool,
) -> Result<()> {
    let _lock = UpdaterLock::try_acquire(updates_dir)?;
    let _verified =
        revalidate_staged_artifact_in(updates_dir, manifest, installed_version, target)?;

    match mode {
        InstallMode::LinuxAppImage {
            appimage_path,
            writable,
        } => {
            ensure!(
                *writable,
                "AppImage directory is not writable; download the update manually"
            );
            ensure!(
                !is_package_manager_managed(appimage_path),
                "Cannot automatically overwrite package-manager-managed installation"
            );
            // Reserve space for sibling temp copy + rollback backup + headroom.
            let needed = manifest
                .size_bytes
                .saturating_mul(2)
                .saturating_add(STAGING_HEADROOM_BYTES);
            disk_space_precheck(appimage_path.parent().unwrap_or(updates_dir), needed)?;

            let backup = replace_appimage_atomic(&manifest.payload_path, appimage_path)?;
            let pending = PendingLaunchRecord {
                from_version: installed_version.to_tag(),
                target_version: manifest.tag_name.clone(),
                platform: target.id().to_owned(),
                target_path: Some(appimage_path.clone()),
                backup_path: Some(backup.clone()),
                db_backup,
                inno_log_path: None,
                attempts: 0,
                created_at: now_unix_secs(),
                relaunch,
            };
            if let Err(err) = write_json_atomic(&pending_launch_path(updates_dir), &pending) {
                let _ = rollback_appimage(&backup, appimage_path);
                return Err(err);
            }
            if relaunch && let Err(err) = relaunch_appimage(appimage_path) {
                let _ = rollback_appimage(&backup, appimage_path);
                let _ = fs::remove_file(pending_launch_path(updates_dir));
                return Err(err);
            }
            Ok(())
        }
        InstallMode::WindowsInstaller => {
            let needed = manifest.size_bytes.saturating_add(STAGING_HEADROOM_BYTES);
            disk_space_precheck(updates_dir, needed)?;
            let log = inno_log_path(updates_dir);
            let pending = PendingLaunchRecord {
                from_version: installed_version.to_tag(),
                target_version: manifest.tag_name.clone(),
                platform: target.id().to_owned(),
                target_path: None,
                backup_path: None,
                db_backup,
                inno_log_path: Some(log.clone()),
                attempts: 0,
                created_at: now_unix_secs(),
                relaunch,
            };
            write_json_atomic(&pending_launch_path(updates_dir), &pending)?;
            if let Err(err) = launch_windows_installer(&manifest.payload_path, relaunch, Some(&log))
            {
                let _ = fs::remove_file(pending_launch_path(updates_dir));
                return Err(err);
            }
            Ok(())
        }
        InstallMode::Development => {
            bail!("Automatic installation is unavailable in development builds")
        }
    }
}

fn read_log_tail_summary(log_path: &Path) -> Option<String> {
    let mut file = File::open(log_path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(2048);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    text.lines()
        .rev()
        .find(|line| {
            let l = line.to_ascii_lowercase();
            l.contains("error")
                || l.contains("exception")
                || l.contains("aborted")
                || l.contains("cancelled")
        })
        .map(|s| s.trim().chars().take(160).collect::<String>())
}

fn restore_db_backup_if_incompatible(
    record: &PendingLaunchRecord,
    data_dir: &Path,
    read_live_schema: impl Fn(&Path) -> Result<u32>,
) -> bool {
    let Some(ref backup) = record.db_backup else {
        return false;
    };
    if !backup.sqlite_path.is_file() {
        return false;
    }
    let live_db = data_dir.join("history.sqlite");
    let should_restore = if !live_db.is_file() {
        true
    } else {
        match read_live_schema(&live_db) {
            // Only restore pre-update DB snapshot if the live DB has a strictly newer
            // (incompatible) schema or cannot be read at all. Never overwrite compatible
            // newer user favorites/history/downloads with an older backup!
            Ok(live_ver) => live_ver > backup.schema_version,
            Err(_) => true,
        }
    };
    if !should_restore {
        return false;
    }
    let ts = now_unix_secs();
    if live_db.is_file() {
        let quarantined = data_dir.join(format!("history.sqlite.pre-rollback-{ts}"));
        let _ = fs::rename(&live_db, &quarantined);
    }
    for suffix in ["-wal", "-shm"] {
        let side = data_dir.join(format!("history.sqlite{suffix}"));
        if side.is_file() {
            let _ = fs::remove_file(&side);
        }
    }
    if fs::copy(&backup.sqlite_path, &live_db).is_err() {
        return false;
    }
    if let Some(ref settings_bak) = backup.settings_path {
        let live_settings = data_dir.join("settings.toml");
        if !live_settings.is_file() && settings_bak.is_file() {
            let _ = fs::copy(settings_bak, &live_settings);
        }
    }
    true
}

/// Performs rollback of a pending update after repeated startup crash or DB initialization failure.
pub fn rollback_pending_update_in(
    updates_dir: &Path,
    record: &PendingLaunchRecord,
    data_dir: &Path,
    reason: &str,
    read_live_schema: impl Fn(&Path) -> Result<u32>,
) -> StartupUpdateOutcome {
    let mut appimage_restored = false;
    if let (Some(backup), Some(target)) = (&record.backup_path, &record.target_path)
        && backup.is_file()
        && rollback_appimage(backup, target).is_ok()
    {
        appimage_restored = true;
    }
    let db_restored = restore_db_backup_if_incompatible(record, data_dir, read_live_schema);
    let _ = mark_version_skipped_for_auto(updates_dir, &record.target_version);
    let _ = fs::remove_file(pending_launch_path(updates_dir));
    clear_staged_dir(updates_dir);
    let full_reason = if appimage_restored {
        format!("{reason} (previous AppImage restored)")
    } else {
        reason.to_owned()
    };
    StartupUpdateOutcome::RolledBack {
        target_version: record.target_version.clone(),
        from_version: record.from_version.clone(),
        reason: full_reason,
        db_restored,
    }
}

/// Inspects `pending-launch.json` at startup before opening the UI.
///
/// - If `installed_version == target_version` and `attempts >= MAX_PENDING_ATTEMPTS`,
///   assumes the updated binary crashed repeatedly before confirming and rolls back.
/// - If `installed_version == target_version`, increments `attempts` and returns
///   `AwaitingConfirmation` so the caller confirms once DB & settings open cleanly.
/// - If `installed_version < target_version`, cleans up the marker and surfaces `Failed`.
pub fn inspect_pending_on_startup_in(
    updates_dir: &Path,
    installed_version: ClipxVersion,
    data_dir: &Path,
    read_live_schema: impl Fn(&Path) -> Result<u32>,
) -> StartupUpdateOutcome {
    let path = pending_launch_path(updates_dir);
    let Ok(bytes) = fs::read(&path) else {
        cleanup_stale_temp_files(updates_dir);
        return StartupUpdateOutcome::None;
    };
    let Ok(mut record) = serde_json::from_slice::<PendingLaunchRecord>(&bytes) else {
        let _ = fs::remove_file(&path);
        cleanup_stale_temp_files(updates_dir);
        return StartupUpdateOutcome::None;
    };
    let Some(target_ver) = ClipxVersion::parse_stable(&record.target_version) else {
        let _ = fs::remove_file(&path);
        return StartupUpdateOutcome::None;
    };

    if installed_version == target_ver {
        if record.attempts >= MAX_PENDING_ATTEMPTS {
            return rollback_pending_update_in(
                updates_dir,
                &record,
                data_dir,
                "Updated version failed to complete startup",
                read_live_schema,
            );
        }
        record.attempts = record.attempts.saturating_add(1);
        let _ = write_json_atomic(&path, &record);
        return StartupUpdateOutcome::AwaitingConfirmation {
            target_version: record.target_version.clone(),
            record: Box::new(record),
        };
    }

    // Running version did not reach target_version (e.g., installer canceled, UAC declined, or failed).
    let reason = record
        .inno_log_path
        .as_deref()
        .and_then(read_log_tail_summary)
        .unwrap_or_else(|| format!("Update to {} did not complete", record.target_version));
    let _ = fs::remove_file(&path);
    cleanup_stale_temp_files(updates_dir);
    StartupUpdateOutcome::Failed {
        target_version: record.target_version,
        reason,
    }
}

/// Confirms that the newly installed version opened storage & settings cleanly,
/// removing rollback backups, pre-update DB snapshots, and staged payloads.
pub fn confirm_pending_update_in(updates_dir: &Path, record: &PendingLaunchRecord) {
    if let Some(ref backup) = record.backup_path
        && backup.is_file()
    {
        let _ = fs::remove_file(backup);
    }
    if let Some(ref db_bak) = record.db_backup
        && db_bak.dir.starts_with(updates_dir)
    {
        let _ = fs::remove_dir_all(&db_bak.dir);
    }
    let _ = fs::remove_file(pending_launch_path(updates_dir));
    clear_staged_dir(updates_dir);
    cleanup_stale_temp_files(updates_dir);
}

/// Returns the user-writable directory used for staging verified update downloads.
pub fn update_temp_dir() -> Result<PathBuf> {
    let dir = clipx_platform::directories().0.join("updates");
    fs::create_dir_all(&dir).context("Failed to create ClipX updates staging directory")?;
    Ok(dir)
}

/// Cleans up leftover temporary update files from previous interrupted sessions
/// while preserving valid `staged/`, `pending-launch.json`, and rollback backups.
pub fn cleanup_stale_temp_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with(".clipx-dl-")
            || s.starts_with(".clipx-update-")
            || s.starts_with(".clipx-meta-")
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}
