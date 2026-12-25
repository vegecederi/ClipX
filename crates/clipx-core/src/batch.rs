//! Pure URL parsing, deduplication, and compatibility helpers for Batch Download.
use crate::{DownloadPriority, Format, Media, PlaylistEntry};
use std::collections::HashSet;

/// Technical ceiling to keep memory, UI responsiveness, and process usage bounded.
pub const MAX_BATCH_URLS: usize = 200;

/// Result of parsing a multiline batch URL text area locally (no network/yt-dlp calls).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchUrlReport {
    pub valid_urls: Vec<String>,
    pub invalid_lines: Vec<String>,
    pub duplicate_lines: Vec<String>,
    pub truncated_count: usize,
}

impl BatchUrlReport {
    pub fn has_valid(&self) -> bool {
        !self.valid_urls.is_empty()
    }
}

/// Normalizes a URL for duplicate comparison: lowercases scheme & host, strips `#fragment`,
/// and trims a redundant trailing slash on empty/root or non-root paths without altering query params.
pub fn normalize_batch_url_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let (scheme, rest) = trimmed.split_once("://")?;
    let scheme_lc = scheme.to_ascii_lowercase();
    if !matches!(scheme_lc.as_str(), "http" | "https") {
        return None;
    }
    // Strip fragment (#...)
    let no_frag = rest.split('#').next().unwrap_or(rest);
    if no_frag.is_empty() {
        return None;
    }
    // Split authority vs path/query
    let (authority, tail) = match no_frag.find(['/', '?']) {
        Some(pos) => (&no_frag[..pos], &no_frag[pos..]),
        None => (no_frag, ""),
    };
    let host_part = authority.rsplit('@').next().unwrap_or(authority);
    let host_only = host_part.split(':').next().unwrap_or(host_part);
    if host_only.is_empty() || !host_only.contains('.') && host_only != "localhost" {
        return None;
    }
    let auth_lc = authority.to_ascii_lowercase();
    let mut normalized = format!("{scheme_lc}://{auth_lc}{tail}");
    if !tail.contains('?') && normalized.ends_with('/') {
        normalized.pop();
    }
    Some(normalized)
}

/// Validates and deduplicates multiline user input into valid HTTP(S) URLs, invalid lines,
/// and duplicate lines while enforcing `MAX_BATCH_URLS`.
pub fn parse_batch_urls(text: &str) -> BatchUrlReport {
    let mut report = BatchUrlReport::default();
    let mut seen = HashSet::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some(key) = normalize_batch_url_key(trimmed) else {
            report.invalid_lines.push(trimmed.to_owned());
            continue;
        };
        if !seen.insert(key) {
            report.duplicate_lines.push(trimmed.to_owned());
            continue;
        }
        if report.valid_urls.len() >= MAX_BATCH_URLS {
            report.truncated_count += 1;
            continue;
        }
        report.valid_urls.push(trimmed.to_owned());
    }
    report
}

/// Returns indices of playlist entries whose normalized URL already exists as an individual
/// standalone URL in `standalone_urls` (prevents duplicate downloads within a batch).
pub fn duplicate_playlist_entry_indices(
    standalone_urls: &[String],
    playlist_url: &str,
    entries: &[PlaylistEntry],
) -> HashSet<usize> {
    let playlist_key = normalize_batch_url_key(playlist_url);
    let standalone_keys: HashSet<String> = standalone_urls
        .iter()
        .filter_map(|u| normalize_batch_url_key(u))
        .filter(|k| playlist_key.as_ref() != Some(k))
        .collect();
    let mut dups = HashSet::new();
    for entry in entries {
        if let Some(key) = normalize_batch_url_key(&entry.url)
            && standalone_keys.contains(&key)
        {
            dups.insert(entry.index);
        }
    }
    dups
}

/// Media type selector used by Batch Download configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchMediaType {
    Video,
    Audio,
}

/// Shared or per-item download configuration for Batch Download.
/// Never mutates global ClipX `Settings`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchDownloadConfig {
    pub media_type: BatchMediaType,
    pub output_ext: String,
    pub quality_height: u32,
    pub fps: Option<u32>,
    pub audio_quality: String,
    pub subtitle: String,
    pub folder: std::path::PathBuf,
    pub organize_by_type: bool,
    pub priority: DownloadPriority,
}

impl BatchDownloadConfig {
    /// Initializes a batch configuration from the user's current preferences without coupling to them.
    pub fn from_settings(s: &crate::Settings) -> Self {
        Self {
            media_type: BatchMediaType::Video,
            output_ext: s.video.clone(),
            quality_height: s.quality,
            fps: None,
            audio_quality: s.audio_quality.clone(),
            subtitle: String::new(),
            folder: s.folder.clone(),
            organize_by_type: s.organize_by_type,
            priority: DownloadPriority::Normal,
        }
    }

    /// Chooses the best compatible `Format` from `media` for this configuration.
    /// Avoids applying incompatible video/FPS options to audio-only media or missing subtitles.
    pub fn select_format(&self, media: &Media) -> Format {
        let want_audio = self.media_type == BatchMediaType::Audio;
        let candidates: Vec<&Format> = media
            .formats
            .iter()
            .filter(|f| f.audio == want_audio)
            .collect();

        if let Some(best) = candidates
            .iter()
            .copied()
            .filter(|f| {
                if want_audio {
                    true
                } else {
                    let h_ok = self.quality_height == 0
                        || f.height == 0
                        || f.height <= self.quality_height;
                    let fps_ok = self
                        .fps
                        .is_none_or(|want| f.fps.is_none_or(|have| have.round() as u32 <= want));
                    h_ok && fps_ok
                }
            })
            .max_by_key(|f| {
                if want_audio {
                    f.bitrate_kbps.unwrap_or(0)
                } else {
                    f.height.saturating_mul(1000) + f.fps.unwrap_or(0.0).round() as u32
                }
            })
        {
            return best.clone();
        }

        if let Some(fallback) = candidates.first() {
            return (*fallback).clone();
        }
        // Fallback descriptor when yt-dlp metadata has no pre-listed formats (e.g. flat playlists).
        Format {
            selector: if want_audio {
                "bestaudio/best".into()
            } else {
                "bestvideo+bestaudio/best".into()
            },
            quality: if want_audio {
                "Best audio".into()
            } else {
                "Best video".into()
            },
            ext: self.output_ext.clone(),
            audio: want_audio,
            height: if want_audio { 0 } else { self.quality_height },
            ..Default::default()
        }
    }

    /// Returns the compatible subtitle code (empty if not offered by `media`).
    pub fn resolved_subtitle(&self, media: &Media) -> String {
        if self.subtitle.is_empty() || media.subs.iter().any(|s| s == &self.subtitle) {
            self.subtitle.clone()
        } else {
            String::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mixed_valid_invalid_and_duplicate_urls() {
        let input = "\n  https://youtube.com/watch?v=abc  \n\
                     not-a-url\n\
                     https://youtube.com/watch?v=abc#t=10\n\
                     ftp://example.com/file\n\
                     https://vimeo.com/12345/\n\
                     https://vimeo.com/12345\n\
                     https://soundcloud.com/artist/track\n";
        let report = parse_batch_urls(input);
        assert_eq!(report.valid_urls.len(), 3);
        assert_eq!(report.invalid_lines.len(), 2);
        assert_eq!(report.duplicate_lines.len(), 2);
        assert_eq!(report.truncated_count, 0);
    }

    #[test]
    fn enforces_max_batch_url_limit_without_panicking() {
        let input = (0..(MAX_BATCH_URLS + 15))
            .map(|i| format!("https://example.com/video/{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let report = parse_batch_urls(&input);
        assert_eq!(report.valid_urls.len(), MAX_BATCH_URLS);
        assert_eq!(report.truncated_count, 15);
    }

    #[test]
    fn detects_duplicate_playlist_entries_against_standalone_urls() {
        let standalone = vec![
            "https://www.youtube.com/watch?v=111".to_owned(),
            "https://www.youtube.com/playlist?list=PL1".to_owned(),
        ];
        let entries = vec![
            PlaylistEntry {
                index: 1,
                url: "https://www.youtube.com/watch?v=111#fragment".to_owned(),
                ..Default::default()
            },
            PlaylistEntry {
                index: 2,
                url: "https://www.youtube.com/watch?v=222".to_owned(),
                ..Default::default()
            },
        ];
        let dups = duplicate_playlist_entry_indices(
            &standalone,
            "https://www.youtube.com/playlist?list=PL1",
            &entries,
        );
        assert!(dups.contains(&1));
        assert!(!dups.contains(&2));
    }

    #[test]
    fn batch_config_selects_compatible_formats_and_filters_missing_subs() {
        let media = Media {
            subs: vec!["en".into(), "pt".into()],
            formats: vec![
                Format {
                    selector: "v720".into(),
                    height: 720,
                    fps: Some(30.0),
                    audio: false,
                    ..Default::default()
                },
                Format {
                    selector: "v1080".into(),
                    height: 1080,
                    fps: Some(60.0),
                    audio: false,
                    ..Default::default()
                },
                Format {
                    selector: "a128".into(),
                    audio: true,
                    bitrate_kbps: Some(128),
                    ..Default::default()
                },
                Format {
                    selector: "a256".into(),
                    audio: true,
                    bitrate_kbps: Some(256),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut cfg = BatchDownloadConfig::from_settings(&crate::Settings::default());
        cfg.quality_height = 720;
        cfg.subtitle = "fr".into();
        assert_eq!(cfg.select_format(&media).selector, "v720");
        assert_eq!(cfg.resolved_subtitle(&media), "");
        cfg.subtitle = "pt".into();
        assert_eq!(cfg.resolved_subtitle(&media), "pt");
        cfg.media_type = BatchMediaType::Audio;
        cfg.output_ext = "mp3".into();
        assert_eq!(cfg.select_format(&media).selector, "a256");
    }
}
