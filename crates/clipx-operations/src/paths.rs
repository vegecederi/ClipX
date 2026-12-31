//! Which files a remote caller may make ClipX read.

use clipx_core::{Settings, media_ops::MediaError};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

/// The folders ClipX itself writes to, plus the ones the user listed.
fn allowed_folders(settings: &Settings) -> Vec<PathBuf> {
    let mut folders = vec![
        clipx_platform::default_downloads_dir(),
        settings.folder.clone(),
        settings.converter.output_dir.clone(),
        settings.compressor.output_dir.clone(),
        settings.trimmer.output_dir.clone(),
    ];
    folders.extend(settings.api_media_folders.iter().cloned());
    folders
}

/// Windows canonical paths carry a `\\?\` prefix that FFmpeg does not understand.
fn plain(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{share}"))
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        path
    }
}

/// `server\share` of a Windows network path, or `Some("")` for a device path.
fn network_share(path: &Path) -> Option<String> {
    let text = path.to_string_lossy().replace('/', r"\").to_lowercase();
    let rest = text.strip_prefix(r"\\")?;
    let rest = match rest.strip_prefix(r"?\") {
        Some(verbatim) => match verbatim.strip_prefix(r"unc\") {
            Some(share) => share,
            // `\\?\C:\…` is an ordinary drive path.
            None if verbatim.chars().nth(1) == Some(':') => return None,
            None => return Some(String::new()),
        },
        None if rest.starts_with(r".\") => return Some(String::new()),
        None => rest,
    };
    let mut parts = rest.split('\\');
    let (server, share) = (parts.next()?, parts.next().unwrap_or_default());
    Some(format!(r"{server}\{share}"))
}

/// Network paths are only followed to shares the user already chose.
fn is_reachable<'a>(input: &Path, mut known: impl Iterator<Item = &'a PathBuf>) -> bool {
    match network_share(input) {
        None => true,
        Some(share) => {
            !share.is_empty() && known.any(|k| network_share(k).as_ref() == Some(&share))
        }
    }
}

/// Playlists make FFmpeg open other files and addresses, whatever their extension says.
fn is_playlist(path: &Path) -> std::io::Result<bool> {
    let mut head = Vec::new();
    std::fs::File::open(path)?
        .take(512)
        .read_to_end(&mut head)?;
    let text = String::from_utf8_lossy(&head);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    Ok(["#EXTM3U", "ffconcat", "<?xml", "<MPD", "[playlist]"]
        .iter()
        .any(|magic| text.starts_with(magic)))
}

/// Resolves `input` to the real file, which must be an ordinary media file inside an
/// allowed folder or a file ClipX downloaded. Blocking.
///
/// A missing file and a file outside those folders give the same answer, so the API
/// cannot be used to find out which files exist.
pub(crate) fn resolve_input(
    input: &Path,
    settings: &Settings,
    downloaded: &[PathBuf],
) -> Result<PathBuf, MediaError> {
    if !input.is_absolute() {
        return Err(MediaError::InvalidRequest(
            "input must be an absolute path".into(),
        ));
    }
    let allowed = allowed_folders(settings);
    // Merely opening a network or device path can leak the user's Windows credentials,
    // so those are refused before touching the disk.
    if cfg!(windows) && !is_reachable(input, allowed.iter().chain(downloaded)) {
        return Err(MediaError::ForbiddenPath);
    }
    // Both sides are canonical, so `..` and symbolic links cannot escape a folder.
    let real = input
        .canonicalize()
        .map_err(|_| MediaError::ForbiddenPath)?;
    let inside = allowed
        .iter()
        .filter(|folder| folder.is_absolute())
        .filter_map(|folder| folder.canonicalize().ok())
        // A whole drive is never an allowed folder.
        .filter(|folder| folder.parent().is_some())
        .any(|folder| real.starts_with(folder));
    let known = || {
        downloaded
            .iter()
            .filter_map(|file| file.canonicalize().ok())
            .any(|file| file == real)
    };
    if !(inside || known()) || !real.is_file() {
        return Err(MediaError::ForbiddenPath);
    }
    let real = plain(real);
    if clipx_media::check_media_input(&real).is_err() {
        return Err(MediaError::Unprocessable(
            "input is not a supported video or audio file".into(),
        ));
    }
    match is_playlist(&real) {
        Ok(false) => Ok(real),
        Ok(true) => Err(MediaError::Unprocessable(
            "playlists are not accepted as input".into(),
        )),
        Err(_) => Err(MediaError::ForbiddenPath),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_network_and_device_paths_are_not_followed() {
        let known = [PathBuf::from(r"\\nas\media\videos"), PathBuf::from(r"C:\v")];
        let reachable = |path: &str| is_reachable(Path::new(path), known.iter());
        for path in [
            r"C:\v\a.mp4",
            r"\\?\C:\v\a.mp4",
            r"\\NAS\Media\a.mp4",
            r"\\?\UNC\nas\media\a.mp4",
        ] {
            assert!(reachable(path), "{path}");
        }
        for path in [
            r"\\attacker\share\a.mp4",
            "//attacker/share/a.mp4",
            r"\\nas\other\a.mp4",
            r"\\.\pipe\a",
            r"\\?\GLOBALROOT\Device\a",
        ] {
            assert!(!reachable(path), "{path}");
        }
    }

    #[test]
    fn a_filesystem_root_grants_nothing() {
        let file = std::env::temp_dir().join(format!("clipx-root-{}.mp4", std::process::id()));
        std::fs::write(&file, "data").unwrap();
        let root = file.ancestors().last().unwrap().to_path_buf();
        let settings = Settings {
            api_media_folders: vec![root],
            folder: PathBuf::new(),
            ..Default::default()
        };
        // The temporary folder is not among the folders ClipX writes to.
        assert_eq!(
            resolve_input(&file, &settings, &[]),
            Err(MediaError::ForbiddenPath)
        );
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn only_media_inside_allowed_folders_is_readable() {
        let root = std::env::temp_dir().join(format!("clipx-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (allowed, outside) = (root.join("allowed"), root.join("outside"));
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        for (path, content) in [
            (allowed.join("ok.mp4"), "data"),
            (allowed.join("notes.txt"), "data"),
            (allowed.join("list.mp4"), "#EXTM3U\nhttp://127.0.0.1/a.ts"),
            (outside.join("secret.mp4"), "data"),
        ] {
            std::fs::write(path, content).unwrap();
        }
        let settings = Settings {
            api_media_folders: vec![allowed.clone()],
            ..Default::default()
        };
        let check = |path: PathBuf| resolve_input(&path, &settings, &[]);

        assert!(check(allowed.join("ok.mp4")).is_ok());
        for path in [
            outside.join("secret.mp4"),
            allowed.join("../outside/secret.mp4"),
            allowed.join("missing.mp4"),
            allowed.clone(),
        ] {
            assert_eq!(
                check(path.clone()),
                Err(MediaError::ForbiddenPath),
                "{path:?}"
            );
        }
        for name in ["notes.txt", "list.mp4"] {
            assert!(matches!(
                check(allowed.join(name)),
                Err(MediaError::Unprocessable(_))
            ));
        }
        assert!(matches!(
            check(PathBuf::from("ok.mp4")),
            Err(MediaError::InvalidRequest(_))
        ));
        // A downloaded file is readable even from elsewhere.
        let secret = outside.join("secret.mp4");
        assert!(resolve_input(&secret, &settings, std::slice::from_ref(&secret)).is_ok());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, allowed.join("link.mp4")).unwrap();
            assert_eq!(
                check(allowed.join("link.mp4")),
                Err(MediaError::ForbiddenPath)
            );
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
