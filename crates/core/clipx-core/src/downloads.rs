//! The contract between the download engine and its remote callers, plus the rules a
//! URL must satisfy before a remote caller may make ClipX fetch it.

use crate::removal::{PlannedItem, Removal, RemovalError};
use crate::{
    DownloadPriority, Job, MediaKind, Progress,
    library::{Collection, FilterState},
    profiles::DownloadProfile,
};
use std::{
    future::Future,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    pin::Pin,
};

pub const MAX_URL_LENGTH: usize = 2048;

/// What a caller may choose. Destinations, file names and yt-dlp arguments are
/// deliberately absent: they come from the user's download profiles.
#[derive(Debug, Clone, Default)]
pub struct NewDownload {
    pub url: String,
    pub profile_id: Option<String>,
    pub kind: Option<MediaKind>,
    pub max_height: Option<u32>,
    /// Container or audio format, from the profile's format options.
    pub format: Option<String>,
    /// Preferred among the streams the site offers; not a re-encode.
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    /// In kbit/s, for lossy audio.
    pub audio_bitrate: Option<u32>,
    pub fps_limit: Option<u32>,
    pub priority: Option<DownloadPriority>,
    /// Required to download every item of a playlist.
    pub playlist: bool,
}

/// The user's download profiles, to be read and chosen from but not changed.
#[derive(Debug, Clone, Default)]
pub struct Profiles {
    pub list: Vec<DownloadProfile>,
    /// The id used when none is named.
    pub active: String,
}

/// A job as the engine currently sees it.
#[derive(Debug, Clone)]
pub struct Download {
    pub job: Job,
    /// Only present while data is being transferred.
    pub progress: Option<Progress>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    InvalidRequest(String),
    ForbiddenDestination,
    NotFound,
    Conflict(String),
    Unprocessable(String),
    Busy,
    TimedOut,
    Unavailable,
}

/// What happened to a download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadEventKind {
    Created,
    Progress,
    /// Any state change other than the three below.
    StateChanged,
    Completed,
    Cancelled,
    Failed,
    /// Removed from the list.
    Removed,
    FavoriteAdded,
    FavoriteRemoved,
    /// Hidden from the history; the record stays in the library.
    HistoryRemoved,
    /// The name, the file or its availability changed.
    Updated,
}

#[derive(Debug, Clone)]
pub struct DownloadEvent {
    pub kind: DownloadEventKind,
    pub id: i64,
    /// The download right after the change; absent once removed.
    pub download: Option<Download>,
    /// Unix time in milliseconds.
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub enum Delivery {
    Event(Box<DownloadEvent>),
    /// The subscriber fell behind and this many events were discarded.
    Missed(u64),
}

/// One subscription to the engine's events. Reading slowly never delays the engine.
pub trait DownloadEvents: Send {
    /// `None` once the engine is gone.
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<Delivery>> + Send + '_>>;
}

pub type RemovalFuture = Pin<Box<dyn Future<Output = Result<(), RemovalError>> + Send>>;

pub type DownloadFuture = Pin<Box<dyn Future<Output = Result<Download, DownloadError>> + Send>>;

impl std::borrow::Borrow<Job> for Download {
    fn borrow(&self) -> &Job {
        &self.job
    }
}

/// Applies the library rules to `downloads`; see [`crate::library::select`].
pub fn search_downloads(
    downloads: Vec<Download>,
    collection: Collection,
    filter: &FilterState,
    query: &str,
    now: i64,
    to_local: impl Fn(i64) -> i64,
) -> Vec<Download> {
    let order = crate::library::select(&downloads, collection, filter, query, now, to_local);
    let mut slots: Vec<Option<Download>> = downloads.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// The download engine, as seen by the API.
pub trait Downloads: Send + Sync + 'static {
    /// Newest first.
    fn list(&self) -> Vec<Download>;
    fn get(&self, id: i64) -> Option<Download>;
    fn profiles(&self) -> Profiles {
        Profiles::default()
    }
    fn start(&self, request: NewDownload) -> DownloadFuture;
    fn cancel(&self, id: i64) -> DownloadFuture;
    fn retry(&self, id: i64) -> DownloadFuture;
    /// The records of one library view; `query` is a lowercase part of the name.
    fn search(&self, collection: Collection, filter: &FilterState, query: &str) -> Vec<Download>;
    fn set_favorite(&self, id: i64, favorite: bool) -> DownloadFuture;
    /// Keeps the record and its file; only the history stops listing it.
    fn remove_from_history(&self, id: i64) -> DownloadFuture;
    /// Forgets a record or trashes its files, if all is still as `item` says.
    fn remove_media(&self, item: PlannedItem, removal: Removal) -> RemovalFuture {
        let _ = (item, removal);
        Box::pin(async { Err(RemovalError::Unavailable) })
    }
    /// Receives every change from now on.
    fn subscribe(&self) -> Box<dyn DownloadEvents>;
}

/// Checks a URL's shape and returns its host name. The caller must still resolve the
/// name and require every address to pass [`is_public_ip`].
pub fn check_remote_url(url: &str) -> Result<String, DownloadError> {
    let invalid = |why: &str| DownloadError::InvalidRequest(why.into());
    if url.len() > MAX_URL_LENGTH {
        return Err(invalid("url is too long"));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) || url.contains('\\') {
        return Err(invalid("url contains characters that are not allowed"));
    }
    let parsed = url::Url::parse(url).map_err(|_| invalid("url is not a valid URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(invalid("url must use http or https"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(invalid("url must not contain credentials"));
    }
    // `port()` is `None` when the scheme's default port is used.
    if parsed.port().is_some() {
        return Err(DownloadError::ForbiddenDestination);
    }
    match parsed.host() {
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            let local = !name.contains('.')
                || [".localhost", ".local", ".internal", ".lan", ".home.arpa"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix));
            if local {
                Err(DownloadError::ForbiddenDestination)
            } else {
                Ok(name)
            }
        }
        Some(url::Host::Ipv4(ip)) if is_public_ip(ip.into()) => Ok(ip.to_string()),
        Some(url::Host::Ipv6(ip)) if is_public_ip(ip.into()) => Ok(ip.to_string()),
        Some(_) => Err(DownloadError::ForbiddenDestination),
        None => Err(invalid("url has no host")),
    }
}

/// Whether an address belongs to the public internet.
pub fn is_public_ip(ip: IpAddr) -> bool {
    fn v4(ip: Ipv4Addr) -> bool {
        let [a, b, c, _] = ip.octets();
        !(ip.is_private()
            || ip.is_loopback()
            || ip.is_link_local()
            || ip.is_multicast()
            || ip.is_broadcast()
            || ip.is_documentation()
            || a == 0
            || a >= 240
            || (a == 100 && (64..128).contains(&b))
            || (a == 192 && b == 0 && c == 0)
            || (a == 198 && (b == 18 || b == 19)))
    }
    fn v6(ip: Ipv6Addr) -> bool {
        if let Some(mapped) = ip.to_ipv4_mapped() {
            return v4(mapped);
        }
        let s = ip.segments();
        // Global unicast is 2000::/3; 6to4, Teredo and documentation ranges inside it
        // can lead to addresses that are not public.
        (s[0] & 0xe000) == 0x2000
            && s[0] != 0x2002
            && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0x0db8))
    }
    match ip {
        IpAddr::V4(ip) => v4(ip),
        IpAddr::V6(ip) => v6(ip),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_web_urls_are_accepted() {
        for url in [
            "https://www.youtube.com/watch?v=x",
            "http://93.184.215.14/a",
        ] {
            assert!(check_remote_url(url).is_ok(), "{url}");
        }
        for url in [
            "http://127.0.0.1/",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://localhost/",
            "http://router/",
            "http://nas.local/",
            "http://192.168.0.1/",
            "http://169.254.169.254/latest",
            "http://100.64.0.1/",
            "http://[::1]/",
            "http://[::ffff:10.0.0.1]/",
            "http://[fd00::1]/",
            "https://example.com:8765/",
        ] {
            assert_eq!(
                check_remote_url(url),
                Err(DownloadError::ForbiddenDestination),
                "{url}"
            );
        }
        for url in [
            "",
            "file:///etc/passwd",
            "ftp://example.com/a",
            "--exec=rm",
            "https://user:pass@example.com/",
            "https://example.com/a b",
        ] {
            assert!(
                matches!(check_remote_url(url), Err(DownloadError::InvalidRequest(_))),
                "{url}"
            );
        }
    }
}
