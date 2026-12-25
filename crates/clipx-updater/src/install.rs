//! Platform installation detection and safe replacement / relaunch logic.
//!
//! - Linux AppImage: detects `APPIMAGE`, verifies target directory is writable,
//!   preserves executable permissions, backs up previous AppImage for rollback,
//!   atomically replaces it, and relaunches the new AppImage.
//! - Windows (Inno Setup): launches the verified installer without a console
//!   window while preserving the install dir and user data, respecting UAC/SmartScreen.
//! - Development builds (`target/debug`, `target/release`, Cargo runs): check-only,
//!   auto-install explicitly disabled.
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::path::{Path, PathBuf};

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
            // Reject symlinks that resolve to non-files or mounted AppImage FUSE paths.
            if real.is_file() && !is_appimage_mount_path(&real) {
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

fn is_dev_executable_path(path: &Path) -> bool {
    let s = path.to_string_lossy().replace('\\', "/");
    s.contains("/target/debug/") || s.contains("/target/release/")
}

fn is_appimage_mount_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.starts_with("/tmp/.mount_")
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

/// Atomically replaces `target` AppImage with the verified `staged` file, keeping
/// a backup sibling for rollback if rename or permission setup fails.
///
/// Returns the backup path so the caller can clean it up or restore it on failure.
pub fn replace_appimage_atomic(staged: &Path, target: &Path) -> Result<PathBuf> {
    ensure!(staged.is_file(), "Staged AppImage does not exist");
    ensure!(
        !is_appimage_mount_path(target),
        "Refusing to modify mounted AppImage filesystem"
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
    if backup.exists() {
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
    ensure!(backup.is_file(), "Rollback backup file is missing");
    fs::rename(backup, target).context("Failed to restore previous AppImage from backup")?;
    Ok(())
}

/// Spawns the newly installed AppImage detached so ClipX can exit cleanly.
pub fn relaunch_appimage(target: &Path) -> Result<()> {
    ensure!(target.is_file(), "Updated AppImage does not exist");
    let mut cmd = std::process::Command::new(target);
    cmd.env("CLIPX_AFTER_UPDATE", "800")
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

/// Launches the verified Windows Inno Setup installer in interactive/passive update mode,
/// preserving the existing directory and user data, respecting UAC/SmartScreen, and
/// avoiding console windows.
pub fn launch_windows_installer(installer_path: &Path) -> Result<()> {
    ensure!(
        installer_path.is_file(),
        "Verified Windows installer file is missing"
    );
    let meta = fs::symlink_metadata(installer_path)?;
    ensure!(
        !meta.file_type().is_symlink(),
        "Refusing to execute symlinked installer"
    );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = std::process::Command::new(installer_path);
        // Official Inno Setup flags: keep wizard responsive, no forced kill, allow UAC prompt.
        cmd.args(["/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.spawn().context("Failed to launch Windows installer")?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        bail!("Windows installer launch is only supported on Windows");
    }
}

/// Returns the user-writable temp directory used for staging verified update downloads.
pub fn update_temp_dir() -> Result<PathBuf> {
    let dir = clipx_platform::directories().0.join("updates");
    fs::create_dir_all(&dir).context("Failed to create ClipX updates staging directory")?;
    Ok(dir)
}

/// Cleans up leftover temporary update files from previous interrupted sessions.
pub fn cleanup_stale_temp_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with(".clipx-dl-") || s.starts_with(".clipx-update-") {
            let _ = fs::remove_file(entry.path());
        }
    }
}
