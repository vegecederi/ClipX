//! Accurate, deduplicated ClipX storage accounting.
//!
//! Uses persistent `Job` records so personal unmanaged files inside shared folders are
//! never counted as ClipX storage, skips symlinks to avoid unsafe traversal, never creates
//! missing directories, and deduplicates by inode/device (Unix) or normalized path (Windows).

use clipx_core::{Job, MediaKind};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StorageUsageReport {
    pub videos_bytes: u64,
    pub audio_bytes: u64,
    pub playlists_bytes: u64,
    pub other_bytes: u64,
    pub cache_bytes: u64,
    pub temp_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum FileIdentity {
    #[cfg(unix)]
    Inode(u64, u64),
    #[cfg(not(unix))]
    Path(PathBuf),
}

fn record_file(path: &Path, seen: &mut HashSet<FileIdentity>) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return 0;
    }
    #[cfg(unix)]
    let id = {
        use std::os::unix::fs::MetadataExt;
        FileIdentity::Inode(meta.dev(), meta.ino())
    };
    #[cfg(not(unix))]
    let id = FileIdentity::Path(
        fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_ascii_lowercase()
            .into(),
    );
    if seen.insert(id) { meta.len() } else { 0 }
}

/// Iteratively sums regular non-symlink files inside a ClipX-owned directory tree.
fn sum_owned_dir(root: &Path, seen: &mut HashSet<FileIdentity>) -> u64 {
    let Ok(root_meta) = fs::symlink_metadata(root) else {
        return 0;
    };
    if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                total = total.saturating_add(record_file(&path, seen));
            } else if meta.is_dir() {
                stack.push(path);
            }
        }
    }
    total
}

/// Computes ClipX's managed storage usage without scanning personal files, creating folders,
/// following symlinks, or double-counting hardlinked/repeated entries.
///
/// `extra_temp_roots` lists configured download roots (global + custom profiles) checked
/// strictly at depth 1 for ClipX-owned `.clipx-*` staging directories.
pub fn calculate_storage_usage(
    data_dir: &Path,
    jobs: &[Job],
    extra_temp_roots: &[PathBuf],
) -> StorageUsageReport {
    let mut seen: HashSet<FileIdentity> = HashSet::new();
    let mut report = StorageUsageReport::default();
    let mut staging_parents: HashSet<PathBuf> = HashSet::new();

    for root in extra_temp_roots {
        if !root.as_os_str().is_empty() {
            staging_parents.insert(root.clone());
        }
    }

    for job in jobs {
        if !job.folder.as_os_str().is_empty() {
            staging_parents.insert(job.folder.clone());
        }
        if job.playlist {
            for item in &job.playlist_files {
                if !item.file.as_os_str().is_empty() {
                    report.playlists_bytes = report
                        .playlists_bytes
                        .saturating_add(record_file(&item.file, &mut seen));
                }
            }
            if !job.file.as_os_str().is_empty() {
                report.playlists_bytes = report
                    .playlists_bytes
                    .saturating_add(record_file(&job.file, &mut seen));
            }
        } else if !job.file.as_os_str().is_empty() {
            let bytes = record_file(&job.file, &mut seen);
            match job.media_kind() {
                MediaKind::Video => report.videos_bytes = report.videos_bytes.saturating_add(bytes),
                MediaKind::Audio => report.audio_bytes = report.audio_bytes.saturating_add(bytes),
                MediaKind::Other => report.other_bytes = report.other_bytes.saturating_add(bytes),
            }
        }
    }

    let cache_dir = data_dir.join("cache");
    report.cache_bytes = sum_owned_dir(&cache_dir, &mut seen);

    let data_tmp = data_dir.join("tmp");
    report.temp_bytes = sum_owned_dir(&data_tmp, &mut seen);

    // Shallow scan only for ClipX-owned `.clipx-*` staging directories/files.
    for parent in &staging_parents {
        let Ok(meta) = fs::symlink_metadata(parent) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(parent) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if !name_str.starts_with(".clipx-") {
                continue;
            }
            let path = entry.path();
            let Ok(emeta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if emeta.file_type().is_symlink() {
                continue;
            }
            if emeta.is_dir() {
                report.temp_bytes = report
                    .temp_bytes
                    .saturating_add(sum_owned_dir(&path, &mut seen));
            } else if emeta.is_file() {
                report.temp_bytes = report
                    .temp_bytes
                    .saturating_add(record_file(&path, &mut seen));
            }
        }
    }

    report.total_bytes = report
        .videos_bytes
        .saturating_add(report.audio_bytes)
        .saturating_add(report.playlists_bytes)
        .saturating_add(report.other_bytes)
        .saturating_add(report.cache_bytes)
        .saturating_add(report.temp_bytes);
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipx_core::{Format, PlaylistDownloadedItem};

    #[test]
    fn counts_only_managed_files_deduplicates_and_ignores_personal_and_symlinks() {
        let root = std::env::temp_dir().join(format!("clipx-usage-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let data_dir = root.join("data");
        let shared_dir = root.join("shared");
        let custom_dir = root.join("custom");
        let cache_dir = data_dir.join("cache");
        let staging_dir = custom_dir.join(".clipx-abc123");
        fs::create_dir_all(&shared_dir).unwrap();
        fs::create_dir_all(&cache_dir).unwrap();
        fs::create_dir_all(&staging_dir).unwrap();

        let video_file = shared_dir.join("movie.mp4");
        let personal_file = shared_dir.join("personal_tax_return.pdf");
        let audio_file = custom_dir.join("track.mp3");
        let pl_file = custom_dir.join("ep1.mp4");
        let other_file = shared_dir.join("archive.bin");
        let cache_file = cache_dir.join("thumb.jpg");
        let temp_file = staging_dir.join("partial.part");

        fs::write(&video_file, vec![0u8; 100]).unwrap();
        fs::write(&personal_file, vec![0u8; 9999]).unwrap();
        fs::write(&audio_file, vec![0u8; 200]).unwrap();
        fs::write(&pl_file, vec![0u8; 300]).unwrap();
        fs::write(&other_file, vec![0u8; 50]).unwrap();
        fs::write(&cache_file, vec![0u8; 75]).unwrap();
        fs::write(&temp_file, vec![0u8; 25]).unwrap();

        #[cfg(unix)]
        {
            let _ = std::os::unix::fs::symlink(&personal_file, cache_dir.join("evil_link"));
        }

        let jobs = vec![
            Job {
                id: 1,
                folder: shared_dir.clone(),
                file: video_file.clone(),
                output: "mp4".into(),
                ..Default::default()
            },
            // Duplicate record referencing the exact same file must not double-count.
            Job {
                id: 2,
                folder: shared_dir.clone(),
                file: video_file,
                output: "mp4".into(),
                ..Default::default()
            },
            Job {
                id: 3,
                folder: custom_dir.clone(),
                file: audio_file,
                output: "mp3".into(),
                format: Format {
                    audio: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            Job {
                id: 4,
                folder: custom_dir.clone(),
                playlist: true,
                playlist_files: vec![
                    PlaylistDownloadedItem {
                        index: 1,
                        title: "Ep 1".into(),
                        duration: 10,
                        file: pl_file.clone(),
                        audio: false,
                    },
                    PlaylistDownloadedItem {
                        index: 2,
                        title: "Dup Ep 1".into(),
                        duration: 10,
                        file: pl_file,
                        audio: false,
                    },
                ],
                ..Default::default()
            },
            Job {
                id: 5,
                folder: shared_dir.clone(),
                file: other_file,
                output: "bin".into(),
                ..Default::default()
            },
        ];

        let missing_dir = root.join("never-created");
        let report = calculate_storage_usage(
            &data_dir,
            &jobs,
            &[shared_dir, custom_dir, missing_dir.clone()],
        );
        assert_eq!(report.videos_bytes, 100);
        assert_eq!(report.audio_bytes, 200);
        assert_eq!(report.playlists_bytes, 300);
        assert_eq!(report.other_bytes, 50);
        assert_eq!(report.cache_bytes, 75);
        assert_eq!(report.temp_bytes, 25);
        assert_eq!(report.total_bytes, 750);
        assert!(!missing_dir.exists(), "must not create nonexistent folders");
        assert!(
            !data_dir.join("tmp").exists(),
            "must not create missing tmp dir"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
