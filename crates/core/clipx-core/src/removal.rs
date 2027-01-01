//! Removing media from the library, or moving its files to the trash. Only library
//! records are named, by id. What the person is shown is what runs: the plan notes each
//! file as it was, and it is all checked again just before anything changes.

use crate::{Job, State};
use std::{
    fmt, fs,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

/// The most records one request may name.
pub const MAX_ITEMS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    /// Forget the record; its files are not touched.
    Record,
    /// Move the files to the system trash, then forget the record.
    File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovalError {
    NotFound,
    Busy,
    NoFile,
    Unsafe,
    Changed,
    Trash,
    /// Some files reached the trash before one could not; the record was kept.
    Partial {
        trashed: usize,
    },
    Record,
    Unavailable,
}

impl fmt::Display for RemovalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotFound => "there is no such media in the library",
            Self::Busy => "it is still queued or being downloaded",
            Self::NoFile => {
                "there is no finished file to delete; it can only be removed from the library"
            }
            Self::Unsafe => {
                "its file is a link, a folder or outside the download folder, so it was left alone"
            }
            Self::Changed => "it changed since it was shown to the user, so nothing was done",
            Self::Trash => "the system trash is not available for it, so nothing was deleted",
            Self::Partial { trashed } => {
                return write!(
                    f,
                    "{trashed} file(s) were moved to the trash, then one could not be; \
                     the library record was kept"
                );
            }
            Self::Record => "the library record could not be removed",
            Self::Unavailable => "removal is not available",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
    #[cfg(unix)]
    node: (u64, u64),
}

impl Stamp {
    fn of(meta: &fs::Metadata) -> Self {
        Self {
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            #[cfg(unix)]
            node: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino())
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedFile {
    pub path: PathBuf,
    pub size: u64,
    stamp: Stamp,
}

/// One record as it stood when the plan was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedItem {
    pub id: i64,
    pub name: String,
    /// The paths the record holds.
    registered: Vec<PathBuf>,
    /// Those of them that are there.
    pub files: Vec<PlannedFile>,
}

fn registered(job: &Job) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = if job.playlist && !job.playlist_files.is_empty() {
        job.playlist_files.iter().map(|i| i.file.clone()).collect()
    } else {
        vec![job.file.clone()]
    };
    paths.retain(|p| !p.as_os_str().is_empty());
    paths.sort();
    paths.dedup();
    paths
}

/// A regular file, not a link, inside the folder it was downloaded to. Gives the path
/// with every link on the way resolved.
fn deletable(path: &Path, meta: &fs::Metadata, folder: &Path) -> Result<PathBuf, RemovalError> {
    let plain = path.is_absolute()
        && !path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir));
    if !plain || !meta.file_type().is_file() {
        return Err(RemovalError::Unsafe);
    }
    let real = fs::canonicalize(path).map_err(|_| RemovalError::Unsafe)?;
    let root = fs::canonicalize(folder).map_err(|_| RemovalError::Unsafe)?;
    if !real.starts_with(&root) || real.file_name() != path.file_name() {
        return Err(RemovalError::Unsafe);
    }
    Ok(real)
}

impl PlannedItem {
    pub fn new(job: &Job, removal: Removal) -> Result<Self, RemovalError> {
        if job.state == State::Queued || job.state.running() || job.retry_in_secs.is_some() {
            return Err(RemovalError::Busy);
        }
        if removal == Removal::File && job.state != State::Completed {
            return Err(RemovalError::NoFile);
        }
        let registered = registered(job);
        let mut files = Vec::new();
        for path in &registered {
            let meta = match fs::symlink_metadata(path) {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                // A record can be forgotten whatever became of its files.
                Err(_) if removal == Removal::Record => continue,
                Err(_) => return Err(RemovalError::Unsafe),
            };
            let path = match removal {
                Removal::File => deletable(path, &meta, &job.folder)?,
                Removal::Record => path.clone(),
            };
            files.push(PlannedFile {
                path,
                size: meta.len(),
                stamp: Stamp::of(&meta),
            });
        }
        if removal == Removal::File && files.is_empty() {
            return Err(RemovalError::NoFile);
        }
        Ok(Self {
            id: job.id,
            name: job.name.clone(),
            registered,
            files,
        })
    }

    /// Whether everything is still as it was planned.
    pub fn check(&self, job: &Job, removal: Removal) -> Result<(), RemovalError> {
        let now = Self::new(job, removal)?;
        let same = now.id == self.id
            && now.registered == self.registered
            && (removal == Removal::Record || now.files == self.files);
        same.then_some(()).ok_or(RemovalError::Changed)
    }
}
