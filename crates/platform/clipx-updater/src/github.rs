//! Official GitHub Releases client with strict HTTPS/host allowlisting, ETag caching,
//! rate-limit handling, and platform/architecture artifact selection.
use crate::version::ClipxVersion;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::io::Read;
use std::time::Duration;
use url::Url;

pub const OFFICIAL_OWNER: &str = "vegecederi";
pub const OFFICIAL_REPO: &str = "ClipX";
pub const OFFICIAL_REPO_SLUG: &str = "vegecederi/ClipX";
pub const OFFICIAL_REPO_URL: &str = "https://github.com/vegecederi/ClipX";
pub const OFFICIAL_RELEASES_URL: &str = "https://github.com/vegecederi/ClipX/releases";
pub const OFFICIAL_WORKFLOW_PATH: &str = ".github/workflows/release.yml";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";

const MAX_API_JSON_BYTES: u64 = 4 * 1024 * 1024;
const MAX_CHECKSUMS_BYTES: u64 = 128 * 1024;
pub const MAX_ATTESTATION_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_INSTALLER_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformTarget {
    LinuxX86_64,
    WindowsX86_64,
}

impl PlatformTarget {
    /// Detects the current supported ClipX distribution target.
    pub fn current() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Some(Self::LinuxX86_64),
            ("windows", "x86_64") => Some(Self::WindowsX86_64),
            _ => None,
        }
    }

    /// Expected official release asset filename for this target and version.
    pub fn expected_asset_name(self, version: ClipxVersion) -> String {
        let v = version.to_asset_version();
        match self {
            Self::LinuxX86_64 => format!("ClipX-{v}-linux-x86_64.AppImage"),
            Self::WindowsX86_64 => format!("ClipX-{v}-windows-x64-setup.exe"),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LinuxX86_64 => "Linux x86_64 AppImage",
            Self::WindowsX86_64 => "Windows x64 Installer",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::LinuxX86_64 => "linux-x86_64",
            Self::WindowsX86_64 => "windows-x86_64",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAssetInfo {
    pub name: String,
    pub download_url: String,
    pub size: Option<u64>,
    pub sha256_digest: Option<[u8; 32]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseMetadata {
    pub version: ClipxVersion,
    pub tag_name: String,
    pub html_url: String,
    pub asset: ReleaseAssetInfo,
    pub checksums_url: Option<String>,
    pub etag: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    UpToDate {
        current: ClipxVersion,
        etag: Option<String>,
    },
    NotModified,
    UpdateAvailable(ReleaseMetadata),
}

#[derive(Debug, Clone)]
pub struct RateLimitError {
    pub retry_after_secs: Option<u64>,
    pub message: String,
}

impl std::fmt::Display for RateLimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RateLimitError {}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
    digest: Option<String>,
}

/// Endpoint configuration allowing localhost HTTP/HTTPS fixtures in tests while keeping
/// production strictly pinned to `https://api.github.com` and `https://github.com`.
#[derive(Clone, Debug)]
pub struct ReleaseSource {
    pub api_base: String,
    pub allow_insecure_localhost: bool,
    pub repo_slug: String,
}

impl ReleaseSource {
    pub fn official() -> Self {
        Self {
            api_base: "https://api.github.com".to_owned(),
            allow_insecure_localhost: false,
            repo_slug: OFFICIAL_REPO_SLUG.to_owned(),
        }
    }

    pub fn releases_latest_url(&self) -> String {
        format!("{}/repos/{}/releases/latest", self.api_base, self.repo_slug)
    }

    pub fn releases_list_url(&self) -> String {
        format!(
            "{}/repos/{}/releases?per_page=10",
            self.api_base, self.repo_slug
        )
    }

    pub fn attestation_url(&self, sha256_hex: &str) -> String {
        format!(
            "{}/repos/{}/attestations/sha256:{sha256_hex}",
            self.api_base, self.repo_slug
        )
    }

    pub fn validate_release_page_url(&self, raw: &str) -> Result<String> {
        let parsed = Url::parse(raw).context("Invalid release URL")?;
        if self.allow_insecure_localhost && is_loopback_http(&parsed) {
            return Ok(parsed.to_string());
        }
        ensure!(parsed.scheme() == "https", "Release URL must use HTTPS");
        ensure!(
            parsed.host_str() == Some("github.com"),
            "Unexpected release host"
        );
        let prefix = format!("/{}/releases", self.repo_slug);
        ensure!(
            parsed.path().starts_with(&prefix),
            "Release URL is outside the official repository"
        );
        Ok(parsed.to_string())
    }

    pub fn validate_download_url(&self, raw: &str) -> Result<String> {
        let parsed = Url::parse(raw).context("Invalid asset download URL")?;
        if self.allow_insecure_localhost && is_loopback_http(&parsed) {
            return Ok(parsed.to_string());
        }
        ensure!(parsed.scheme() == "https", "Download URL must use HTTPS");
        let host = parsed.host_str().unwrap_or_default();
        if host == "github.com" {
            let prefix = format!("/{}/releases/download/", self.repo_slug);
            ensure!(
                parsed.path().starts_with(&prefix),
                "Download URL is outside official ClipX releases"
            );
            return Ok(parsed.to_string());
        }
        bail!("Refusing untrusted download host: {host}");
    }

    pub fn validate_redirect_url(&self, raw: &str) -> Result<String> {
        let parsed = Url::parse(raw).context("Invalid redirect URL")?;
        if self.allow_insecure_localhost && is_loopback_http(&parsed) {
            return Ok(parsed.to_string());
        }
        ensure!(parsed.scheme() == "https", "Redirect URL must use HTTPS");
        let host = parsed.host_str().unwrap_or_default();
        let allowed_github_cdn = host == "github.com"
            || host == "objects.githubusercontent.com"
            || host == "release-assets.githubusercontent.com"
            || host == "github-releases.githubusercontent.com";
        ensure!(
            allowed_github_cdn,
            "Refusing redirect to untrusted host: {host}"
        );
        if host == "github.com" {
            let prefix = format!("/{}/releases/download/", self.repo_slug);
            ensure!(
                parsed.path().starts_with(&prefix),
                "Redirect URL is outside official ClipX releases"
            );
        }
        Ok(parsed.to_string())
    }
}

fn is_loopback_http(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "::1"))
}

pub fn build_http_agent(source: &ReleaseSource, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!source.allow_insecure_localhost)
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .max_redirects(0)
        .user_agent(format!(
            "ClipX/{} (+{OFFICIAL_REPO_URL})",
            clipx_core::APP_VERSION_SEMVER
        ))
        .build()
        .into()
}

pub fn parse_sha256_hex(hex_str: &str) -> Result<[u8; 32]> {
    let clean = hex_str.trim();
    ensure!(
        clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid SHA-256 hex digest"
    );
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16)?;
    }
    Ok(out)
}

pub fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Checks the official GitHub Releases API for a newer stable release.
/// Falls back to scanning `/releases?per_page=10` only when `/releases/latest` is not applicable,
/// always ignoring drafts, pre-releases, and downgrades.
pub fn check_latest_release(
    source: &ReleaseSource,
    installed: ClipxVersion,
    target: PlatformTarget,
    etag: Option<&str>,
) -> Result<CheckOutcome> {
    let agent = build_http_agent(source, Duration::from_secs(20));
    let mut req = agent
        .get(&source.releases_latest_url())
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(tag) = etag.filter(|s| !s.trim().is_empty()) {
        req = req.header("If-None-Match", tag.trim());
    }
    let mut resp = req
        .call()
        .context("Failed to contact GitHub Releases API")?;
    let status = resp.status().as_u16();
    if status == 304 {
        return Ok(CheckOutcome::NotModified);
    }
    if status == 403 || status == 429 {
        let remaining = resp
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok());
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if status == 429 || remaining == Some("0") {
            return Err(RateLimitError {
                retry_after_secs: retry_after,
                message: "GitHub API rate limit reached".to_owned(),
            }
            .into());
        }
        bail!("GitHub Releases API returned HTTP {status}");
    }
    if status == 404 {
        // Repo might have no published non-prerelease release yet.
        return Ok(CheckOutcome::UpToDate {
            current: installed,
            etag: None,
        });
    }
    ensure!(
        (200..300).contains(&status),
        "GitHub Releases API returned HTTP {status}"
    );
    let new_etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_API_JSON_BYTES)
        .read_to_vec()
        .context("Failed to read GitHub Releases response")?;
    let release: ApiRelease =
        serde_json::from_slice(&bytes).context("Invalid GitHub Releases JSON")?;
    select_release_from_single(source, release, installed, target, new_etag)
}

/// Selects the newest valid stable release from a list (used by tests and fallback inspection).
pub fn select_latest_stable_from_list_json(
    source: &ReleaseSource,
    json_bytes: &[u8],
    installed: ClipxVersion,
    target: PlatformTarget,
) -> Result<CheckOutcome> {
    let releases: Vec<ApiRelease> =
        serde_json::from_slice(json_bytes).context("Invalid GitHub Releases list JSON")?;
    let mut best: Option<ReleaseMetadata> = None;
    for rel in releases {
        if let CheckOutcome::UpdateAvailable(meta) =
            select_release_from_single(source, rel, installed, target, None)?
            && best.as_ref().is_none_or(|b| meta.version > b.version)
        {
            best = Some(meta);
        }
    }
    Ok(match best {
        Some(meta) => CheckOutcome::UpdateAvailable(meta),
        None => CheckOutcome::UpToDate {
            current: installed,
            etag: None,
        },
    })
}

fn select_release_from_single(
    source: &ReleaseSource,
    rel: ApiRelease,
    installed: ClipxVersion,
    target: PlatformTarget,
    etag: Option<String>,
) -> Result<CheckOutcome> {
    if rel.draft || rel.prerelease {
        return Ok(CheckOutcome::UpToDate {
            current: installed,
            etag,
        });
    }
    let Some(version) = ClipxVersion::parse_stable(&rel.tag_name) else {
        return Ok(CheckOutcome::UpToDate {
            current: installed,
            etag,
        });
    };
    if !version.is_newer_than(installed) {
        return Ok(CheckOutcome::UpToDate {
            current: installed,
            etag,
        });
    }
    let html_url = source.validate_release_page_url(&rel.html_url)?;
    let expected_name = target.expected_asset_name(version);
    let mut matches = rel.assets.iter().filter(|a| a.name == expected_name);
    let asset = matches
        .next()
        .with_context(|| format!("Release {} is missing asset {expected_name}", rel.tag_name))?;
    ensure!(
        matches.next().is_none(),
        "Release {} contains duplicate assets named {expected_name}",
        rel.tag_name
    );
    let download_url = source.validate_download_url(&asset.browser_download_url)?;
    let sha256_digest = match asset.digest.as_deref() {
        Some(d) => {
            let hex = d
                .strip_prefix("sha256:")
                .context("Unsupported asset digest algorithm")?;
            Some(parse_sha256_hex(hex)?)
        }
        None => None,
    };
    let checksums_url = rel
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_ASSET_NAME)
        .map(|a| source.validate_download_url(&a.browser_download_url))
        .transpose()?;

    Ok(CheckOutcome::UpdateAvailable(ReleaseMetadata {
        version,
        tag_name: rel.tag_name,
        html_url,
        asset: ReleaseAssetInfo {
            name: asset.name.clone(),
            download_url,
            size: asset.size,
            sha256_digest,
        },
        checksums_url,
        etag,
    }))
}

/// Fetches a URL following strictly validated redirects (up to 5 hops).
pub fn get_validated_response(
    agent: &ureq::Agent,
    source: &ReleaseSource,
    initial_url: &str,
    accept: Option<&str>,
) -> Result<ureq::http::Response<ureq::Body>> {
    let mut current = source.validate_download_url(initial_url)?;
    for _ in 0..5 {
        let mut req = agent.get(&current);
        if let Some(a) = accept {
            req = req.header("Accept", a);
        }
        let resp = req.call().context("Network request failed")?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            let loc = resp
                .headers()
                .get("location")
                .context("Redirect response missing Location header")?
                .to_str()
                .context("Invalid redirect Location header")?;
            let resolved = Url::parse(&current)
                .and_then(|base| base.join(loc))
                .context("Invalid redirect target")?;
            current = source.validate_redirect_url(resolved.as_str())?;
            continue;
        }
        ensure!(
            (200..300).contains(&status),
            "Server returned HTTP {status}"
        );
        return Ok(resp);
    }
    bail!("Too many redirects while downloading update")
}

/// Downloads and parses `SHA256SUMS.txt` returning the raw bytes and exact digest for `asset_name`.
pub fn fetch_checksums_manifest(
    source: &ReleaseSource,
    url: &str,
    asset_name: &str,
) -> Result<(Vec<u8>, [u8; 32])> {
    let agent = build_http_agent(source, Duration::from_secs(20));
    let mut resp = get_validated_response(&agent, source, url, None)?;
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(MAX_CHECKSUMS_BYTES)
        .read_to_vec()
        .context("Failed to read SHA256SUMS.txt")?;
    let expected = parse_checksums_entry(&bytes, asset_name)?;
    Ok((bytes, expected))
}

/// Parses an exact `SHA256SUMS.txt` entry without accepting path-traversal filenames.
pub fn parse_checksums_entry(manifest: &[u8], asset_name: &str) -> Result<[u8; 32]> {
    ensure!(
        !asset_name.is_empty()
            && !asset_name.contains('/')
            && !asset_name.contains('\\')
            && !asset_name.contains(".."),
        "Invalid expected asset name"
    );
    let text = std::str::from_utf8(manifest).context("SHA256SUMS.txt is not valid UTF-8")?;
    let mut matches = text.lines().filter_map(|line| {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let clean_name = name.trim_start().trim_start_matches('*');
        (clean_name == asset_name).then_some(hash)
    });
    let hash = matches
        .next()
        .with_context(|| format!("{asset_name} missing from SHA256SUMS.txt"))?;
    ensure!(
        matches.next().is_none(),
        "Duplicate entry for {asset_name} in SHA256SUMS.txt"
    );
    parse_sha256_hex(hash)
}

/// Fetches the unauthenticated GitHub Artifact Attestations JSON response for `sha256_hex`.
pub fn fetch_attestations_json(source: &ReleaseSource, sha256_hex: &str) -> Result<Vec<u8>> {
    parse_sha256_hex(sha256_hex)?;
    let agent = build_http_agent(source, Duration::from_secs(20));
    let url = source.attestation_url(sha256_hex);
    let mut resp = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .context("Failed to fetch GitHub Artifact Attestations")?;
    let status = resp.status().as_u16();
    if status == 403 || status == 429 {
        return Err(RateLimitError {
            retry_after_secs: None,
            message: "GitHub API rate limit reached while fetching provenance attestations"
                .to_owned(),
        }
        .into());
    }
    ensure!(
        (200..300).contains(&status),
        "GitHub Artifact Attestations API returned HTTP {status}"
    );
    let mut out = Vec::new();
    resp.body_mut()
        .with_config()
        .limit(MAX_ATTESTATION_BYTES)
        .reader()
        .read_to_end(&mut out)
        .context("Failed to read attestation response")?;
    Ok(out)
}
