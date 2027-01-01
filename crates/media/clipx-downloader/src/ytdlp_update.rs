//! Authenticate official yt-dlp releases before atomically installing an update.
use anyhow::{Context, Result, ensure};
use clipx_core::Settings;
use clipx_platform::{
    bundled_ytdlp_update_path, command_with_override, is_system_managed_binary,
    resolve_executable_path,
};
use pgp::{
    composed::{Deserializable, DetachedSignature, SignedPublicKey},
    crypto::hash::HashAlgorithm,
    types::KeyDetails,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tempfile::{Builder, TempPath};

const SIGNING_KEY: &str = include_str!("yt-dlp-signing-key.asc");
const SIGNING_FINGERPRINT: &str = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";
const MAX_EXECUTABLE_BYTES: u64 = 256 * 1024 * 1024;
static UPDATE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, PartialEq, Eq)]
struct Installation {
    version: String,
    repository: &'static str,
    asset: &'static str,
    has_ejs: bool,
}

fn version_parts(version: &str) -> Result<Vec<u32>> {
    let parts = version.split('.').collect::<Vec<_>>();
    ensure!(
        (3..=4).contains(&parts.len())
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|c| c.is_ascii_digit())),
        "Unrecognized yt-dlp version: {version}"
    );
    Ok(parts
        .iter()
        .map(|p| p.parse())
        .collect::<std::result::Result<_, _>>()?)
}

/// yt-dlp's upstream debug output identifies the official channel and binary
/// variant, avoiding replacement of a pip launcher or an unpackaged executable.
fn parse_installation(debug: &str) -> Result<Installation> {
    let description = debug
        .lines()
        .find_map(|line| line.strip_prefix("[debug] yt-dlp version "))
        .context("Could not identify the yt-dlp installation")?;
    let (label, origin) = description
        .split_once(" from ")
        .context("Unknown yt-dlp origin")?;
    let (channel, version) = label
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .split_once('@')
        .context("Unknown yt-dlp release channel")?;
    let (repository, variant) = origin.rsplit_once(" (").context("Unknown yt-dlp variant")?;
    let repository = match (
        channel,
        repository.split_whitespace().next().unwrap_or_default(),
    ) {
        ("stable", "yt-dlp/yt-dlp") => "yt-dlp/yt-dlp",
        ("nightly", "yt-dlp/yt-dlp-nightly-builds") => "yt-dlp/yt-dlp-nightly-builds",
        ("master", "yt-dlp/yt-dlp-master-builds") => "yt-dlp/yt-dlp-master-builds",
        _ => anyhow::bail!("Only official yt-dlp release channels can be updated"),
    };
    let asset = match variant.strip_suffix(')').unwrap_or_default() {
        #[cfg(unix)]
        "zip" => "yt-dlp",
        #[cfg(target_os = "linux")]
        "linux_exe" => "yt-dlp_linux",
        #[cfg(target_os = "linux")]
        "linux_aarch64_exe" => "yt-dlp_linux_aarch64",
        #[cfg(target_os = "linux")]
        "musllinux_exe" => "yt-dlp_musllinux",
        #[cfg(target_os = "linux")]
        "musllinux_aarch64_exe" => "yt-dlp_musllinux_aarch64",
        #[cfg(windows)]
        "win_exe" => "yt-dlp.exe",
        #[cfg(windows)]
        "win_x86_exe" => "yt-dlp_x86.exe",
        #[cfg(windows)]
        "win_arm64_exe" => "yt-dlp_arm64.exe",
        _ => anyhow::bail!("Update this yt-dlp installation with its package manager or installer"),
    };
    version_parts(version)?;
    Ok(Installation {
        version: version.to_owned(),
        repository,
        asset,
        has_ejs: debug.lines().any(|line| {
            line.starts_with("[debug] Optional libraries:") && line.contains("yt_dlp_ejs-")
        }),
    })
}

async fn probe(path: &Path) -> Result<Installation> {
    // No URL is supplied, so yt-dlp reports diagnostics without downloading media.
    let output = tokio::time::timeout(
        Duration::from_secs(20),
        command_with_override(Path::new(""), path, "yt-dlp")
            .args([
                "--ignore-config",
                "--no-plugin-dirs",
                "--no-colors",
                "--verbose",
                "--simulate",
            ])
            .output(),
    )
    .await
    .context("yt-dlp diagnostics timed out")??;
    parse_installation(&String::from_utf8_lossy(&output.stderr))
}

fn signed_checksum(manifest: &[u8], signature: &[u8], asset: &str) -> Result<[u8; 32]> {
    let (key, _) = SignedPublicKey::from_armor_single(SIGNING_KEY.as_bytes())
        .context("Invalid embedded yt-dlp signing key")?;
    ensure!(
        format!("{:X}", key.fingerprint()) == SIGNING_FINGERPRINT,
        "Unexpected yt-dlp signing-key fingerprint"
    );
    let signature = DetachedSignature::from_bytes(signature)
        .context("Missing or invalid yt-dlp release signature")?;
    ensure!(
        matches!(
            signature.signature.hash_alg(),
            Some(
                HashAlgorithm::Sha256
                    | HashAlgorithm::Sha384
                    | HashAlgorithm::Sha512
                    | HashAlgorithm::Sha3_256
                    | HashAlgorithm::Sha3_512
            )
        ),
        "Unsupported yt-dlp signature hash algorithm"
    );
    signature
        .verify(&key, manifest)
        .context("yt-dlp release signature verification failed")?;

    let mut matches = std::str::from_utf8(manifest)?.lines().filter_map(|line| {
        let (hash, filename) = line.split_once(char::is_whitespace)?;
        (filename.trim_start().trim_start_matches('*') == asset).then_some(hash)
    });
    let checksum = matches
        .next()
        .context("Executable missing from signed checksum manifest")?;
    ensure!(
        matches.next().is_none()
            && checksum.len() == 64
            && checksum.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid or ambiguous executable checksum"
    );
    let mut bytes = [0; 32];
    let (pairs, _) = checksum.as_bytes().as_chunks::<2>();
    for (slot, pair) in bytes.iter_mut().zip(pairs) {
        *slot = u8::from_str_radix(std::str::from_utf8(pair)?, 16)?;
    }
    Ok(bytes)
}

fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>> {
    Ok(agent
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

struct PreparedUpdate {
    path: TempPath,
    version: String,
    checksum: [u8; 32],
}

fn prepare_update(
    installed: &Installation,
    destination: &Path,
    source: &Path,
) -> Result<Option<PreparedUpdate>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    // Resolve the official latest-release redirect without the rate-limited
    // GitHub API. Require the redirect to stay in the same official repository.
    let response = agent
        .head(&format!(
            "https://github.com/{}/releases/latest",
            installed.repository
        ))
        .config()
        .max_redirects(0)
        .build()
        .call()?;
    ensure!(
        response.status().is_redirection(),
        "Could not resolve the latest yt-dlp release"
    );
    let prefix = format!("https://github.com/{}/releases/tag/", installed.repository);
    let location = response
        .headers()
        .get("location")
        .context("Missing release redirect")?
        .to_str()?;
    let version = location
        .strip_prefix(&prefix)
        .context("Unexpected yt-dlp release redirect")?;
    let latest = version_parts(version)?;
    let current = version_parts(&installed.version)?;
    ensure!(
        latest >= current,
        "Refusing to downgrade yt-dlp from {} to {version}",
        installed.version
    );
    if latest == current {
        return Ok(None);
    }

    // Only versioned URLs in the official repository are used after resolving
    // the channel. The release signature authenticates the executable checksum.
    let base = format!(
        "https://github.com/{}/releases/download/{version}",
        installed.repository
    );
    let manifest = fetch(&agent, &format!("{base}/SHA2-256SUMS"), 128 * 1024)?;
    let signature = fetch(&agent, &format!("{base}/SHA2-256SUMS.sig"), 64 * 1024)?;
    let checksum = signed_checksum(&manifest, &signature, installed.asset)?;

    let parent = destination
        .parent()
        .context("Missing yt-dlp update directory")?;
    fs::create_dir_all(parent)?;
    let mut temp = Builder::new()
        .prefix(".yt-dlp-update-")
        .suffix(std::env::consts::EXE_SUFFIX)
        .tempfile_in(parent)?;
    let mut response = agent.get(&format!("{base}/{}", installed.asset)).call()?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(MAX_EXECUTABLE_BYTES)
        .reader();
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        temp.write_all(&buffer[..count])?;
    }
    ensure!(
        hasher.finalize()[..] == checksum,
        "yt-dlp executable SHA-256 mismatch"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(source)?.permissions().mode() & 0o777;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(mode | 0o100))?;
    }
    #[cfg(not(unix))]
    let _ = source;
    temp.as_file().sync_all()?;
    // Close the write handle before executing the candidate (required on Windows).
    Ok(Some(PreparedUpdate {
        path: temp.into_temp_path(),
        version: version.to_owned(),
        checksum,
    }))
}

fn install_verified(update: PreparedUpdate, destination: &Path) -> Result<()> {
    // Recheck after the candidate's version/EJS probe and before the atomic move.
    let mut file = fs::File::open(&update.path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    ensure!(
        digest.finalize()[..] == update.checksum,
        "Staged yt-dlp changed"
    );
    drop(file);
    update
        .path
        .persist(destination)
        .map_err(|e| e.error)
        .context("Could not atomically replace yt-dlp; the previous executable was preserved")?;
    Ok(())
}

pub async fn update(settings: &Settings) -> Result<String> {
    let _guard = UPDATE_LOCK
        .try_lock()
        .context("A yt-dlp update is already running")?;
    let source = resolve_executable_path(&settings.binaries, &settings.ytdlp_path, "yt-dlp")
        .context("yt-dlp executable not found")?
        .canonicalize()?;
    ensure!(
        !is_system_managed_binary(&source),
        "yt-dlp at {} is managed by the system package manager",
        source.display()
    );
    let destination = bundled_ytdlp_update_path(&settings.binaries, &settings.ytdlp_path)
        .unwrap_or_else(|| source.clone());
    let installed = probe(&source).await?;
    let source_copy = source.clone();
    let destination_copy = destination.clone();
    let repository = installed.repository;
    let asset = installed.asset;
    let version = installed.version.clone();
    let Some(prepared) = tokio::task::spawn_blocking(move || {
        prepare_update(&installed, &destination_copy, &source_copy)
    })
    .await??
    else {
        return Ok(format!("yt-dlp {version} is up to date"));
    };

    // Only a candidate with a valid signed checksum can be executed here.
    let candidate = probe(&prepared.path).await?;
    ensure!(
        candidate.repository == repository
            && candidate.asset == asset
            && candidate.version == prepared.version
            && candidate.has_ejs,
        "Verified yt-dlp candidate did not report the expected version, variant and bundled EJS"
    );
    let output = tokio::time::timeout(
        Duration::from_secs(20),
        command_with_override(Path::new(""), &prepared.path, "yt-dlp")
            .args(["--ignore-config", "--version"])
            .output(),
    )
    .await
    .context("New yt-dlp version check timed out")??;
    ensure!(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout).trim() == prepared.version,
        "New yt-dlp failed its version check"
    );

    // No action after persistence can report installation failure. Until this
    // point the previous executable (or immutable application bundle) is intact.
    let new_version = prepared.version.clone();
    tokio::task::spawn_blocking(move || install_verified(prepared, &destination)).await??;
    Ok(format!(
        "Updated yt-dlp from {version} to {new_version} (signature and SHA-256 verified)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &[u8] = include_bytes!("../tests/fixtures/SHA2-256SUMS");
    const SIGNATURE: &[u8] = include_bytes!("../tests/fixtures/SHA2-256SUMS.sig");

    #[test]
    fn upstream_signature_and_checksum_are_verified() -> Result<()> {
        for asset in ["yt-dlp_linux", "yt-dlp.exe", "yt-dlp"] {
            let checksum = signed_checksum(MANIFEST, SIGNATURE, asset)?;
            let official_line = std::str::from_utf8(MANIFEST)?
                .lines()
                .find(|line| line.ends_with(&format!("  {asset}")))
                .unwrap();
            let hex: String = checksum.iter().map(|byte| format!("{byte:02x}")).collect();
            assert_eq!(hex, &official_line[..64]);
        }
        let inventory: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../packaging/external-components.json"
        ))?;
        for (platform, asset) in [("linux", "yt-dlp_linux"), ("windows", "yt-dlp.exe")] {
            let entry = inventory[platform]
                .as_array()
                .unwrap()
                .iter()
                .find(|tool| tool["name"] == "yt-dlp")
                .unwrap();
            let checksum = signed_checksum(MANIFEST, SIGNATURE, asset)?;
            let hex: String = checksum.iter().map(|byte| format!("{byte:02x}")).collect();
            assert_eq!(entry["sha256"].as_str(), Some(hex.as_str()));
        }
        let mut manifest = MANIFEST.to_vec();
        manifest[0] ^= 1;
        assert!(signed_checksum(&manifest, SIGNATURE, "yt-dlp.exe").is_err());
        let mut signature = SIGNATURE.to_vec();
        *signature.last_mut().unwrap() ^= 1;
        assert!(signed_checksum(MANIFEST, &signature, "yt-dlp.exe").is_err());
        assert!(signed_checksum(MANIFEST, b"", "yt-dlp.exe").is_err());
        assert!(signed_checksum(MANIFEST, SIGNATURE, "unlisted.exe").is_err());
        Ok(())
    }

    #[test]
    fn rejects_unofficial_and_package_managed_variants() {
        let variant = if cfg!(windows) {
            "win_exe"
        } else {
            "linux_exe"
        };
        let debug = format!(
            "[debug] yt-dlp version stable@2026.12.12 from yt-dlp/yt-dlp ({variant})\n[debug] Optional libraries: yt_dlp_ejs-0.9.0"
        );
        let parsed = parse_installation(&debug).unwrap();
        assert!(parsed.has_ejs);
        assert_eq!(parsed.repository, "yt-dlp/yt-dlp");
        assert!(parse_installation(&debug.replace(variant, "unknown")).is_err());
        assert!(parse_installation(&debug.replace("yt-dlp/yt-dlp", "other/repo")).is_err());
        assert!(version_parts("../other").is_err());
        assert!(version_parts("2026.12.12").unwrap() > version_parts("2026.12.06").unwrap());
    }

    #[test]
    fn modified_candidate_leaves_previous_executable_untouched() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let destination = directory.path().join("yt-dlp");
        fs::write(&destination, b"previous version")?;
        let mut file = Builder::new().tempfile_in(directory.path())?;
        file.write_all(b"tampered candidate")?;
        let update = PreparedUpdate {
            path: file.into_temp_path(),
            version: "2026.12.12".into(),
            checksum: Sha256::digest(b"verified candidate").into(),
        };
        assert!(install_verified(update, &destination).is_err());
        assert_eq!(fs::read(&destination)?, b"previous version");
        let mut file = Builder::new().tempfile_in(directory.path())?;
        file.write_all(b"verified candidate")?;
        let update = PreparedUpdate {
            path: file.into_temp_path(),
            version: "2026.12.12".into(),
            checksum: Sha256::digest(b"verified candidate").into(),
        };
        install_verified(update, &destination)?;
        assert_eq!(fs::read(&destination)?, b"verified candidate");
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires official GitHub release downloads and CLIPX_TEST_OLD_YTDLP pointing to a disposable old official executable"]
    async fn updates_official_executable() -> Result<()> {
        let input = std::env::var_os("CLIPX_TEST_OLD_YTDLP")
            .context("Provide an older official yt-dlp binary")?;
        let directory = tempfile::tempdir()?;
        let binary = directory
            .path()
            .join(format!("yt-dlp{}", std::env::consts::EXE_SUFFIX));
        fs::copy(input, &binary)?;
        let original = probe(&binary).await?;
        let settings = Settings {
            ytdlp_path: binary.clone(),
            ..Default::default()
        };
        let result = update(&settings).await?;
        let upgraded = probe(&binary).await?;
        println!("{result}");
        assert!(version_parts(&upgraded.version)? > version_parts(&original.version)?);
        assert!(upgraded.has_ejs);
        Ok(())
    }
}
