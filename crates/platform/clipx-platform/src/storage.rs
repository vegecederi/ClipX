//! Cross-platform disk volume inspection and destination writability checks.
//!
//! Never creates directories during passive queries (`query_volume_for_path` /
//! `check_destination_status`) and never fabricates capacity numbers on failure.

use std::path::{Path, PathBuf};

/// Live capacity and identity metadata for a mounted filesystem volume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskVolumeInfo {
    /// Stable deduplication key across paths on the same mounted volume.
    pub volume_id: String,
    /// Human-friendly volume name or mount identifier.
    pub label: String,
    /// Root mount point of this volume (e.g. `/`, `/home`, `/run/media/user/USB`, `D:\`).
    pub mount_point: PathBuf,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub read_only: bool,
}

impl DiskVolumeInfo {
    pub fn used_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }
}

/// Result of inspecting the storage volume backing a destination path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VolumeStatus {
    Available(DiskVolumeInfo),
    DisconnectedOrMissing { path: PathBuf, reason: String },
    Unavailable { path: PathBuf, reason: String },
}

/// Non-mutating validation result for a configured destination path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DestinationPathStatus {
    Ok,
    Empty,
    NotADirectory,
    Disconnected,
    NotWritable,
    Invalid(String),
}

impl DestinationPathStatus {
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

#[cfg(unix)]
fn unescape_proc_mount_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let oct = &raw[i + 1..i + 4];
            if let Ok(val) = u8::from_str_radix(oct, 8) {
                out.push(val as char);
                i += 4;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap_or('\u{FFFD}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(target_os = "linux")]
fn find_linux_mount(target: &Path) -> Option<(String, PathBuf)> {
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let target_str = target.to_string_lossy();
    let mut best: Option<(usize, String, PathBuf)> = None;
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let Some(dev) = fields.next() else { continue };
        let Some(mnt_raw) = fields.next() else {
            continue;
        };
        let mnt_str = unescape_proc_mount_field(mnt_raw);
        let mnt = PathBuf::from(&mnt_str);
        if target == mnt || target.starts_with(&mnt) {
            let len = mnt_str.len();
            if best.as_ref().is_none_or(|(best_len, _, _)| len > *best_len) {
                best = Some((len, unescape_proc_mount_field(dev), mnt));
            }
        } else if mnt_str == "/" && target_str.starts_with('/') && best.is_none() {
            best = Some((1, unescape_proc_mount_field(dev), mnt));
        }
    }
    best.map(|(_, dev, mnt)| (dev, mnt))
}

#[cfg(target_os = "linux")]
fn linux_label_for_device(device: &str, mount_point: &Path) -> String {
    if let Ok(entries) = std::fs::read_dir("/dev/disk/by-label") {
        let target_canon = std::fs::canonicalize(device).ok();
        for entry in entries.flatten() {
            let link_path = entry.path();
            if let Ok(resolved) = std::fs::canonicalize(&link_path)
                && (resolved.to_string_lossy() == device
                    || target_canon.as_ref() == Some(&resolved))
                && let Some(name) = entry.file_name().to_str()
            {
                let decoded = name.replace("\\x20", " ");
                if !decoded.trim().is_empty() {
                    return decoded;
                }
            }
        }
    }
    if mount_point == Path::new("/") {
        return "/".into();
    }
    mount_point
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| mount_point.display().to_string())
}

#[cfg(target_os = "linux")]
fn looks_like_unmounted_external_linux_path(path: &Path) -> bool {
    use std::path::Component;
    let comps: Vec<Component<'_>> = path.components().collect();
    let names: Vec<&str> = comps
        .iter()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    if names.len() >= 3 && names[0] == "run" && names[1] == "media" && names.len() >= 4 {
        let candidate = PathBuf::from("/")
            .join(names[0])
            .join(names[1])
            .join(names[2])
            .join(names[3]);
        return is_unmounted_mount_candidate(&candidate);
    }
    if names.len() >= 2 && names[0] == "media" {
        // Handle both `/media/<label>` and `/media/<user>/<label>`.
        let depth = if names.len() >= 3 { 3 } else { 2 };
        let candidate = names[..depth]
            .iter()
            .fold(PathBuf::from("/"), |acc, p| acc.join(p));
        if is_unmounted_mount_candidate(&candidate) {
            return true;
        }
        if depth == 3 {
            let two = PathBuf::from("/").join(names[0]).join(names[1]);
            if two.exists() && is_exact_mount_point(&two) {
                return false;
            }
        }
        return true;
    }
    if names.len() >= 2 && names[0] == "mnt" {
        let candidate = PathBuf::from("/").join(names[0]).join(names[1]);
        return is_unmounted_mount_candidate(&candidate);
    }
    false
}

#[cfg(target_os = "linux")]
fn is_exact_mount_point(path: &Path) -> bool {
    let Ok(mounts) = std::fs::read_to_string("/proc/mounts") else {
        return path.exists();
    };
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let _ = fields.next();
        if let Some(mnt_raw) = fields.next()
            && PathBuf::from(unescape_proc_mount_field(mnt_raw)) == path
        {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn is_unmounted_mount_candidate(candidate: &Path) -> bool {
    if !candidate.exists() {
        return true;
    }
    !is_exact_mount_point(candidate)
}

#[cfg(unix)]
fn nearest_existing_dir(path: &Path) -> Option<PathBuf> {
    let mut cur = path.to_path_buf();
    loop {
        if cur.exists() {
            return cur.is_dir().then_some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

#[cfg(unix)]
fn statvfs_for_dir(dir: &Path) -> Result<(u64, u64, bool, u64), String> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;

    let meta = std::fs::metadata(dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() {
        return Err("Path is not a directory".into());
    }
    let dev = meta.dev();
    let c_path =
        CString::new(dir.as_os_str().as_bytes()).map_err(|_| "Invalid path".to_string())?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let block_size = if stat.f_frsize > 0 {
        stat.f_frsize as u64
    } else {
        stat.f_bsize as u64
    };
    let total = (stat.f_blocks as u64).saturating_mul(block_size);
    let available = (stat.f_bavail as u64).saturating_mul(block_size);
    let read_only = (stat.f_flag & libc::ST_RDONLY as libc::c_ulong) != 0;
    Ok((total, available, read_only, dev))
}

#[cfg(windows)]
fn to_wide_null(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn windows_drive_missing(path: &Path) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let Some(root) = path.ancestors().last() else {
        return true;
    };
    let root_str = root.to_string_lossy();
    if root_str.is_empty() {
        return true;
    }
    let mut root_buf = root_str.into_owned();
    if !root_buf.ends_with('\\') && !root_buf.ends_with('/') {
        root_buf.push('\\');
    }
    let wide: Vec<u16> = root_buf.encode_utf16().chain(std::iter::once(0)).collect();
    let drive_type = unsafe { GetDriveTypeW(wide.as_ptr()) };
    // DRIVE_NO_ROOT_DIR == 1, DRIVE_UNKNOWN == 0
    drive_type == 1 || drive_type == 0
}

#[cfg(windows)]
fn nearest_existing_dir_win(path: &Path) -> Option<PathBuf> {
    let mut cur = path.to_path_buf();
    loop {
        if cur.exists() {
            return cur.is_dir().then_some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Queries live volume information for the filesystem that backs `path`.
/// Does not create any directories.
pub fn query_volume_for_path(path: &Path) -> VolumeStatus {
    if path.as_os_str().is_empty() {
        return VolumeStatus::Unavailable {
            path: path.to_path_buf(),
            reason: "Path is empty".into(),
        };
    }

    #[cfg(target_os = "linux")]
    {
        if !path.exists() && looks_like_unmounted_external_linux_path(path) {
            return VolumeStatus::DisconnectedOrMissing {
                path: path.to_path_buf(),
                reason: "Volume is not mounted or directory is unavailable".into(),
            };
        }
        if path.exists() && !path.is_dir() {
            return VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason: "Path is not a directory".into(),
            };
        }
        let Some(existing) = nearest_existing_dir(path) else {
            return VolumeStatus::DisconnectedOrMissing {
                path: path.to_path_buf(),
                reason: "Directory is unavailable".into(),
            };
        };
        let canon = std::fs::canonicalize(&existing).unwrap_or_else(|_| existing.clone());
        match statvfs_for_dir(&canon) {
            Ok((total_bytes, available_bytes, read_only, dev)) => {
                let (device, mount_point) =
                    find_linux_mount(&canon).unwrap_or_else(|| (String::new(), PathBuf::from("/")));
                let label = linux_label_for_device(&device, &mount_point);
                let used_bytes = total_bytes.saturating_sub(available_bytes);
                VolumeStatus::Available(DiskVolumeInfo {
                    volume_id: format!("dev:{dev}"),
                    label,
                    mount_point,
                    total_bytes,
                    available_bytes,
                    used_bytes,
                    read_only,
                })
            }
            Err(reason) => VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason,
            },
        }
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    {
        if path.exists() && !path.is_dir() {
            return VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason: "Path is not a directory".into(),
            };
        }
        let Some(existing) = nearest_existing_dir(path) else {
            return VolumeStatus::DisconnectedOrMissing {
                path: path.to_path_buf(),
                reason: "Directory is unavailable".into(),
            };
        };
        match statvfs_for_dir(&existing) {
            Ok((total_bytes, available_bytes, read_only, dev)) => {
                let label = existing
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("/")
                    .to_string();
                let used_bytes = total_bytes.saturating_sub(available_bytes);
                VolumeStatus::Available(DiskVolumeInfo {
                    volume_id: format!("dev:{dev}"),
                    label,
                    mount_point: existing,
                    total_bytes,
                    available_bytes,
                    used_bytes,
                    read_only,
                })
            }
            Err(reason) => VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason,
            },
        }
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetVolumeInformationW, GetVolumeNameForVolumeMountPointW,
            GetVolumePathNameW,
        };
        if windows_drive_missing(path) {
            return VolumeStatus::DisconnectedOrMissing {
                path: path.to_path_buf(),
                reason: "Drive is disconnected or unavailable".into(),
            };
        }
        if path.exists() && !path.is_dir() {
            return VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason: "Path is not a directory".into(),
            };
        }
        let Some(existing) = nearest_existing_dir_win(path) else {
            return VolumeStatus::DisconnectedOrMissing {
                path: path.to_path_buf(),
                reason: "Directory is unavailable".into(),
            };
        };
        let wide_existing = to_wide_null(&existing);
        let mut mount_buf = vec![0u16; 260];
        let mount_path = if unsafe {
            GetVolumePathNameW(
                wide_existing.as_ptr(),
                mount_buf.as_mut_ptr(),
                mount_buf.len() as u32,
            )
        } != 0
        {
            let len = mount_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mount_buf.len());
            PathBuf::from(String::from_utf16_lossy(&mount_buf[..len]))
        } else {
            existing
                .ancestors()
                .last()
                .map(PathBuf::from)
                .unwrap_or_else(|| existing.clone())
        };
        let wide_mount = to_wide_null(&mount_path);
        let mut free_caller = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide_mount.as_ptr(),
                &mut free_caller,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok == 0 {
            return VolumeStatus::Unavailable {
                path: path.to_path_buf(),
                reason: std::io::Error::last_os_error().to_string(),
            };
        }
        let mut guid_buf = vec![0u16; 128];
        let volume_id = if unsafe {
            GetVolumeNameForVolumeMountPointW(
                wide_mount.as_ptr(),
                guid_buf.as_mut_ptr(),
                guid_buf.len() as u32,
            )
        } != 0
        {
            let len = guid_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(guid_buf.len());
            String::from_utf16_lossy(&guid_buf[..len]).to_ascii_lowercase()
        } else {
            mount_path.display().to_string().to_ascii_lowercase()
        };
        let mut name_buf = vec![0u16; 260];
        let mut fs_flags = 0u32;
        let info_ok = unsafe {
            GetVolumeInformationW(
                wide_mount.as_ptr(),
                name_buf.as_mut_ptr(),
                name_buf.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut fs_flags,
                std::ptr::null_mut(),
                0,
            )
        };
        let label = if info_ok != 0 {
            let len = name_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(name_buf.len());
            let vol_name = String::from_utf16_lossy(&name_buf[..len]);
            let trimmed = vol_name.trim();
            if trimmed.is_empty() {
                mount_path.display().to_string()
            } else {
                format!("{trimmed} ({})", mount_path.display())
            }
        } else {
            mount_path.display().to_string()
        };
        const FILE_READ_ONLY_VOLUME: u32 = 0x0008_0000;
        let read_only = info_ok != 0 && (fs_flags & FILE_READ_ONLY_VOLUME) != 0;
        let used_bytes = total_bytes.saturating_sub(free_caller);
        VolumeStatus::Available(DiskVolumeInfo {
            volume_id,
            label,
            mount_point: mount_path,
            total_bytes,
            available_bytes: free_caller,
            used_bytes,
            read_only,
        })
    }

    #[cfg(not(any(unix, windows)))]
    {
        VolumeStatus::Unavailable {
            path: path.to_path_buf(),
            reason: "Unsupported platform".into(),
        }
    }
}

/// Non-mutating check indicating whether `path` is usable as a download destination.
/// Never creates directories or probe files.
pub fn check_destination_status(path: &Path) -> DestinationPathStatus {
    if path.as_os_str().is_empty() {
        return DestinationPathStatus::Empty;
    }
    #[cfg(target_os = "linux")]
    {
        if !path.exists() && looks_like_unmounted_external_linux_path(path) {
            return DestinationPathStatus::Disconnected;
        }
        if path.exists() && !path.is_dir() {
            return DestinationPathStatus::NotADirectory;
        }
        let Some(existing) = nearest_existing_dir(path) else {
            return DestinationPathStatus::Disconnected;
        };
        if let Ok((_, _, read_only, _)) = statvfs_for_dir(&existing)
            && read_only
        {
            return DestinationPathStatus::NotWritable;
        }
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let Ok(c_path) = CString::new(existing.as_os_str().as_bytes()) else {
            return DestinationPathStatus::Invalid("Invalid path".into());
        };
        let rc = unsafe { libc::access(c_path.as_ptr(), libc::W_OK | libc::X_OK) };
        if rc != 0 {
            return DestinationPathStatus::NotWritable;
        }
        DestinationPathStatus::Ok
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        if path.exists() && !path.is_dir() {
            return DestinationPathStatus::NotADirectory;
        }
        let Some(existing) = nearest_existing_dir(path) else {
            return DestinationPathStatus::Disconnected;
        };
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let Ok(c_path) = CString::new(existing.as_os_str().as_bytes()) else {
            return DestinationPathStatus::Invalid("Invalid path".into());
        };
        let rc = unsafe { libc::access(c_path.as_ptr(), libc::W_OK | libc::X_OK) };
        if rc != 0 {
            return DestinationPathStatus::NotWritable;
        }
        DestinationPathStatus::Ok
    }
    #[cfg(windows)]
    {
        if windows_drive_missing(path) {
            return DestinationPathStatus::Disconnected;
        }
        if path.exists() && !path.is_dir() {
            return DestinationPathStatus::NotADirectory;
        }
        match query_volume_for_path(path) {
            VolumeStatus::Available(info) if info.read_only => DestinationPathStatus::NotWritable,
            VolumeStatus::Available(_) => DestinationPathStatus::Ok,
            VolumeStatus::DisconnectedOrMissing { .. } => DestinationPathStatus::Disconnected,
            VolumeStatus::Unavailable { reason, .. } => DestinationPathStatus::Invalid(reason),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        DestinationPathStatus::Ok
    }
}

/// Validates writability and creates `path` only right before starting a real download.
/// Performs an atomic probe file write-and-delete so read-only ACLs are caught cleanly.
pub fn ensure_writable_dir(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Destination folder is empty".into());
    }
    match check_destination_status(path) {
        DestinationPathStatus::Empty => return Err("Destination folder is empty".into()),
        DestinationPathStatus::NotADirectory => {
            return Err(format!(
                "Destination path is not a folder: {}",
                path.display()
            ));
        }
        DestinationPathStatus::Disconnected => {
            return Err(format!(
                "Destination volume is disconnected or unavailable: {}",
                path.display()
            ));
        }
        DestinationPathStatus::NotWritable => {
            return Err(format!(
                "Destination folder is not writable: {}",
                path.display()
            ));
        }
        DestinationPathStatus::Invalid(msg) => return Err(msg),
        DestinationPathStatus::Ok => {}
    }
    std::fs::create_dir_all(path)
        .map_err(|e| format!("Cannot create destination folder '{}': {e}", path.display()))?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = path.join(format!(".clipx-write-probe-{}-{nanos}", std::process::id()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|e| {
            format!(
                "Destination folder '{}' is not writable: {e}",
                path.display()
            )
        })?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_real_volume_without_creating_missing_subfolder() {
        let base =
            std::env::temp_dir().join(format!("clipx-vol-test-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let nested = base.join("unicode pasta ação").join("sub");
        let status = query_volume_for_path(&nested);
        assert!(
            matches!(status, VolumeStatus::Available(ref info) if info.total_bytes > 0),
            "expected real volume info, got {status:?}"
        );
        assert!(
            !base.exists(),
            "passive volume query must not create folders"
        );
    }

    #[test]
    fn detects_file_path_as_not_a_directory() {
        let f = std::env::temp_dir().join(format!("clipx-not-dir-{}", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        assert_eq!(
            check_destination_status(&f),
            DestinationPathStatus::NotADirectory
        );
        assert!(ensure_writable_dir(&f).is_err());
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn ensure_writable_dir_creates_unicode_folder_and_leaves_no_probe() {
        let base = std::env::temp_dir().join(format!("clipx-write-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("Músicas & Vídeos");
        assert!(ensure_writable_dir(&target).is_ok());
        assert!(target.is_dir());
        let entries: Vec<_> = std::fs::read_dir(&target).unwrap().collect();
        assert!(entries.is_empty(), "write probe file must be removed");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn detects_unmounted_external_linux_paths() {
        let fake = Path::new("/run/media/nonexistent_user_clipx/DisconnectedDrive999/Videos");
        assert!(looks_like_unmounted_external_linux_path(fake));
        assert_eq!(
            check_destination_status(fake),
            DestinationPathStatus::Disconnected
        );
        assert!(matches!(
            query_volume_for_path(fake),
            VolumeStatus::DisconnectedOrMissing { .. }
        ));
    }
}
