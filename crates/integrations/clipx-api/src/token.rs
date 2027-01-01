//! The access token: random, kept in a file only the user can read.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// File inside the ClipX data directory. Deleting it issues a new token on next start.
pub const TOKEN_FILE: &str = "api-token";

const TOKEN_BYTES: usize = 32;

/// The interface and the server read and replace the file from different threads; a
/// half-written token must never be taken for a damaged one.
static FILE: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    FILE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(TOKEN_FILE)
}

/// Discards the stored token and returns a new one.
pub fn regenerate(data_dir: &Path) -> io::Result<String> {
    let _guard = lock();
    match fs::remove_file(path(data_dir)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => read_or_create(data_dir),
    }
}

/// Returns the stored token, creating one if there is none or it is too short to trust.
pub fn load_or_create(data_dir: &Path) -> io::Result<String> {
    let _guard = lock();
    read_or_create(data_dir)
}

fn read_or_create(data_dir: &Path) -> io::Result<String> {
    let path = path(data_dir);
    match fs::read_to_string(&path) {
        Ok(text) if text.trim().len() >= TOKEN_BYTES * 2 => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if fs::metadata(&path)?.permissions().mode() & 0o077 != 0 {
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
                }
            }
            return Ok(text.trim().to_owned());
        }
        Ok(_) => fs::remove_file(&path)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    fs::create_dir_all(data_dir)?;
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    // On Windows the file inherits the per-user permissions of the data directory.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&path)?.write_all(token.as_bytes())?;
    Ok(token)
}
