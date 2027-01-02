pub mod assistant;
pub mod batch;
pub mod downloads;
pub mod i18n;
pub mod library;
pub mod media_ops;
pub mod native_ipc;
pub mod profiles;
pub mod removal;
pub mod theme;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_NAME: &str = "ClipX";
pub const APP_VERSION_SEMVER: &str = env!("CARGO_PKG_VERSION");

/// Formats a Cargo SemVer string into the public ClipX CalVer version:
/// - `"26.4.0"` -> `"26.4"`
/// - `"26.4.2"` -> `"26.4.2"`
/// - `"26.4.10"` -> `"26.4.10"`
/// - `"27.0.0"` -> `"27.0"`
pub fn format_public_version(semver: &str) -> String {
    let mut parts = semver.split('.');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(major), Some(minor), Some(patch))
            if !major.is_empty()
                && !minor.is_empty()
                && !patch.is_empty()
                && patch.bytes().all(|b| b.is_ascii_digit()) =>
        {
            match patch.parse::<u32>() {
                Ok(0) => format!("{major}.{minor}"),
                Ok(n) => format!("{major}.{minor}.{n}"),
                Err(_) => format!("{major}.{minor}"),
            }
        }
        (Some(major), Some(minor), None) if !major.is_empty() && !minor.is_empty() => {
            format!("{major}.{minor}")
        }
        _ => semver.to_string(),
    }
}

/// Public release version without leading `'v'`, e.g. `"26.5"`.
pub fn app_version_public() -> String {
    format_public_version(APP_VERSION_SEMVER)
}

/// Formats a Cargo SemVer string into the prefixed display version / release tag
/// (e.g. `"26.4.0"` -> `"v26.4"`, `"26.4.2"` -> `"v26.4.2"`).
pub fn format_short_version(semver: &str) -> String {
    format!("v{}", format_public_version(semver))
}

/// Short application version derived from `CARGO_PKG_VERSION`, e.g. `"v26.5"`.
pub fn app_version_short() -> String {
    format_short_version(APP_VERSION_SEMVER)
}

/// Display version string, e.g. `"v26.5"`.
pub fn app_version_display() -> String {
    app_version_short()
}

/// Full CLI `--version` string (e.g. `"ClipX v26.4.2"`, or `"ClipX v26.5 (26.5.0)"`).
pub fn app_version_cli() -> String {
    let public = app_version_public();
    if public == APP_VERSION_SEMVER {
        format!("{APP_NAME} v{public}")
    } else {
        format!("{APP_NAME} v{public} ({APP_VERSION_SEMVER})")
    }
}

fn default_true() -> bool {
    true
}
pub const DEFAULT_PRIMARY_FONT: &str = "JetBrains Mono";
pub const DEFAULT_SECONDARY_FONT: &str = "Adwaita Mono";
pub const MONO_FONT: &str = "Adwaita Mono";
/// Base interface text size in pixels; every other text size scales proportionally.
pub const DEFAULT_UI_FONT_SIZE: u32 = 14;
pub const MIN_UI_FONT_SIZE: u32 = 12;
pub const MAX_UI_FONT_SIZE: u32 = 20;

pub fn normalize_ui_font_size(size: u32) -> u32 {
    size.clamp(MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE)
}

/// Where the main navigation lives. `Vertical` (the sidebar) is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigationLayout {
    #[default]
    Vertical,
    Horizontal,
}

fn default_ui_font_size() -> u32 {
    DEFAULT_UI_FONT_SIZE
}
pub const AVAILABLE_FONTS: &[&str] = &[
    "JetBrains Mono",
    "Adwaita Mono",
    "Noto Sans",
    "Inter",
    "Manrope",
    "DM Sans",
    "Plus Jakarta Sans",
    "Source Sans 3",
    "IBM Plex Sans",
];

pub fn normalize_font_family(name: &str, default: &'static str) -> &'static str {
    let trimmed = name.trim();
    AVAILABLE_FONTS
        .iter()
        .copied()
        .find(|&f| f.eq_ignore_ascii_case(trimmed))
        .unwrap_or(default)
}

fn default_primary_font() -> String {
    DEFAULT_PRIMARY_FONT.into()
}

fn default_secondary_font() -> String {
    DEFAULT_SECONDARY_FONT.into()
}

fn default_language() -> String {
    i18n::LANGUAGE_SYSTEM.into()
}
fn default_speed_unit() -> String {
    "MiB/s".into()
}
fn default_concurrent_fragments() -> u32 {
    4
}
fn default_socket_timeout() -> u32 {
    20
}
fn default_retries() -> u32 {
    10
}
fn default_max_auto_retries() -> u32 {
    3
}
fn default_audio_quality() -> String {
    "0".into()
}
fn default_audio_codec() -> String {
    "Auto".into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StatusDock {
    #[default]
    Left,
    Right,
}

fn default_update_dock() -> StatusDock {
    StatusDock::Right
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusBarLayout {
    #[serde(default = "default_true")]
    pub show_bar: bool,
    pub sidebar: StatusDock,
    pub status: StatusDock,
    pub speed: StatusDock,
    pub settings: StatusDock,
    #[serde(default = "default_update_dock")]
    pub update: StatusDock,
    #[serde(default = "default_true")]
    pub show_sidebar: bool,
    #[serde(default = "default_true")]
    pub show_status: bool,
    #[serde(default = "default_true")]
    pub show_speed: bool,
    #[serde(default = "default_true")]
    pub show_settings: bool,
    #[serde(default = "default_true")]
    pub show_update: bool,
}
impl Default for StatusBarLayout {
    fn default() -> Self {
        Self {
            show_bar: true,
            sidebar: StatusDock::Left,
            status: StatusDock::Left,
            speed: StatusDock::Right,
            settings: StatusDock::Right,
            update: StatusDock::Right,
            show_sidebar: true,
            show_status: true,
            show_speed: true,
            show_settings: true,
            show_update: true,
        }
    }
}

fn default_scrollback() -> usize {
    10_000
}
fn default_terminal_font_size() -> u32 {
    12
}

fn default_max_conv() -> usize {
    1
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccelMode {
    #[default]
    Auto,
    Hardware,
    Software,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConverterPrefs {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub output_dir: PathBuf,
    pub accel_mode: AccelMode,
    #[serde(default = "default_max_conv")]
    pub max_concurrent: usize,
}

impl Default for ConverterPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            output_dir: PathBuf::new(),
            accel_mode: AccelMode::Auto,
            max_concurrent: default_max_conv(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompressorPrefs {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub output_dir: PathBuf,
}

impl Default for CompressorPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            output_dir: PathBuf::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrimmerPrefs {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub output_dir: PathBuf,
}

impl Default for TrimmerPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            output_dir: PathBuf::new(),
        }
    }
}

/// Port of the local REST API when the user does not choose another one.
pub const DEFAULT_API_PORT: u16 = 8765;

/// Local REST API. Disabled unless the user turns it on, and only reachable from this
/// computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiPrefs {
    pub enabled: bool,
    pub port: u16,
}

impl Default for ApiPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_API_PORT,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalPrefs {
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub show_in_sidebar: bool,
    #[serde(default = "default_true")]
    pub auto_scroll: bool,
    pub word_wrap: bool,
    #[serde(default = "default_scrollback")]
    pub scrollback_limit: usize,
    pub preserve_session_logs: bool,
    #[serde(default = "default_terminal_font_size")]
    pub font_size: u32,
}
impl Default for TerminalPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            show_in_sidebar: true,
            auto_scroll: true,
            word_wrap: false,
            scrollback_limit: default_scrollback(),
            preserve_session_logs: false,
            font_size: default_terminal_font_size(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsSections {
    #[serde(default = "default_true")]
    pub general: bool,
    #[serde(default = "default_true")]
    pub appearance: bool,
    #[serde(default = "default_true")]
    pub downloads: bool,
    pub advanced: bool,
    #[serde(default = "default_true")]
    pub about: bool,
    pub download_metadata: bool,
    pub status_bar: bool,
    pub network: bool,
    pub download_behavior: bool,
    pub post_processing: bool,
    pub tools_diagnostics: bool,
    pub terminal: bool,
}
impl Default for SettingsSections {
    fn default() -> Self {
        Self {
            general: true,
            appearance: true,
            downloads: true,
            advanced: false,
            about: true,
            download_metadata: false,
            status_bar: false,
            network: false,
            download_behavior: false,
            post_processing: false,
            tools_diagnostics: false,
            terminal: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetadataPrefs {
    #[serde(default = "default_true")]
    pub show_technical: bool,
    #[serde(default = "default_true")]
    pub show_type_icons: bool,
    #[serde(default = "default_true")]
    pub format: bool,
    #[serde(default = "default_true")]
    pub resolution: bool,
    #[serde(default = "default_true")]
    pub fps: bool,
    #[serde(default = "default_true")]
    pub codecs: bool,
    #[serde(default = "default_true")]
    pub bitrate: bool,
    #[serde(default = "default_true")]
    pub file_size: bool,
    #[serde(default = "default_true")]
    pub duration: bool,
    #[serde(default = "default_true")]
    pub author: bool,
    #[serde(default = "default_true")]
    pub platform: bool,
    #[serde(default = "default_true")]
    pub completion_date: bool,
}
impl Default for MetadataPrefs {
    fn default() -> Self {
        Self {
            show_technical: true,
            show_type_icons: true,
            format: true,
            resolution: true,
            fps: true,
            codecs: true,
            bitrate: true,
            file_size: true,
            duration: true,
            author: true,
            platform: true,
            completion_date: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NewDownloadBehavior {
    #[default]
    Ask,
    Smart,
    Custom,
    Batch,
}

/// Per-category preferences for native OS desktop notifications.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationPrefs {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub downloads: bool,
    #[serde(default = "default_true")]
    pub conversions: bool,
    #[serde(default = "default_true")]
    pub compressions: bool,
    #[serde(default = "default_true")]
    pub errors: bool,
    #[serde(default)]
    pub when_focused: bool,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            downloads: true,
            conversions: true,
            compressions: true,
            errors: true,
            when_focused: false,
        }
    }
}

/// Persistent preferences and cache state for the ClipX Auto Updater.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatePrefs {
    #[serde(default = "default_true")]
    pub auto_check: bool,
    #[serde(default = "default_true")]
    pub auto_download: bool,
    #[serde(default = "default_true")]
    pub auto_install: bool,
    #[serde(default)]
    pub last_checked: Option<i64>,
    #[serde(default)]
    pub last_notified_version: Option<String>,
    #[serde(default)]
    pub etag: Option<String>,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            auto_check: true,
            auto_download: true,
            auto_install: true,
            last_checked: None,
            last_notified_version: None,
            etag: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub new_download_behavior: NewDownloadBehavior,
    pub folder: PathBuf,
    pub limit: usize,
    pub video: String,
    pub audio: String,
    pub quality: u32,
    #[serde(default = "default_true")]
    pub auto_paste_links: bool,
    pub notifications: bool,
    #[serde(default)]
    pub notification_prefs: NotificationPrefs,
    #[serde(default)]
    pub updates: UpdatePrefs,
    pub theme: String,
    pub accent: String,
    #[serde(default = "default_primary_font")]
    pub primary_font: String,
    #[serde(default = "default_secondary_font")]
    pub secondary_font: String,
    #[serde(default = "default_ui_font_size")]
    pub ui_font_size: u32,
    #[serde(default)]
    pub navigation_layout: NavigationLayout,
    #[serde(default)]
    pub show_menu_bar: bool,
    pub reduce: bool,
    pub minimize: bool,
    #[serde(default = "default_true")]
    pub open_on_double_click: bool,
    #[serde(default = "default_true")]
    pub open_on_enter: bool,
    pub binaries: PathBuf,
    pub sidebar_collapsed: bool,
    #[serde(default = "default_true")]
    pub library_expanded: bool,
    #[serde(default = "default_true")]
    pub tools_expanded: bool,
    pub metadata: MetadataPrefs,
    pub status_bar: StatusBarLayout,
    pub terminal: TerminalPrefs,
    pub converter: ConverterPrefs,
    #[serde(default)]
    pub compressor: CompressorPrefs,
    #[serde(default)]
    pub trimmer: TrimmerPrefs,
    #[serde(default)]
    pub clippy: assistant::ClippySettings,
    #[serde(default)]
    pub clippy_window: assistant::ClippyWindow,
    #[serde(default)]
    pub api: ApiPrefs,
    /// Extra folders whose files the local API may process.
    #[serde(default)]
    pub api_media_folders: Vec<PathBuf>,
    pub sections: SettingsSections,

    // Advanced · Network
    pub limit_speed: bool,
    pub speed_limit: u32,
    #[serde(default = "default_speed_unit")]
    pub speed_unit: String,
    #[serde(default = "default_concurrent_fragments")]
    pub concurrent_fragments: u32,
    #[serde(default = "default_socket_timeout")]
    pub socket_timeout: u32,
    #[serde(default = "default_retries")]
    pub retries: u32,
    #[serde(default = "default_retries")]
    pub fragment_retries: u32,
    pub proxy: String,

    // Advanced · Download behavior
    #[serde(default = "default_true")]
    pub resume_incomplete: bool,
    pub keep_partial: bool,
    pub restrict_filenames: bool,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    pub embed_subtitles: bool,
    pub write_description: bool,
    pub write_info_json: bool,

    // Advanced · Post-processing
    pub keep_original: bool,
    #[serde(default = "default_audio_quality")]
    pub audio_quality: String,
    #[serde(default = "default_audio_codec")]
    pub audio_codec: String,
    pub ffmpeg_threads: u32,

    // Downloads · Organization, Auto-Retry & Profiles
    #[serde(default = "default_true")]
    pub organize_by_type: bool,
    #[serde(default = "default_true")]
    pub auto_retry: bool,
    #[serde(default = "default_max_auto_retries")]
    pub max_auto_retries: u32,
    #[serde(default = "profiles::builtin_profiles")]
    pub download_profiles: Vec<profiles::DownloadProfile>,
    #[serde(default = "profiles::default_profile_id")]
    pub active_profile_id: String,
    #[serde(default)]
    pub profiles_migrated: bool,

    // Advanced · Tools & diagnostics
    pub ytdlp_path: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub ffprobe_path: PathBuf,
    pub verbose_logging: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: default_language(),
            new_download_behavior: NewDownloadBehavior::Ask,
            folder: PathBuf::new(),
            limit: 3,
            video: "mp4".into(),
            audio: "mp3".into(),
            quality: 1080,
            auto_paste_links: true,
            notifications: true,
            notification_prefs: NotificationPrefs::default(),
            updates: UpdatePrefs::default(),
            theme: theme::ThemeId::DefaultDark.id().into(),
            accent: String::new(),
            primary_font: default_primary_font(),
            secondary_font: default_secondary_font(),
            ui_font_size: default_ui_font_size(),
            navigation_layout: NavigationLayout::Vertical,
            show_menu_bar: false,
            reduce: false,
            minimize: false,
            open_on_double_click: true,
            open_on_enter: true,
            binaries: PathBuf::new(),
            sidebar_collapsed: false,
            library_expanded: true,
            tools_expanded: true,
            metadata: MetadataPrefs::default(),
            status_bar: StatusBarLayout::default(),
            terminal: TerminalPrefs::default(),
            converter: ConverterPrefs::default(),
            compressor: CompressorPrefs::default(),
            trimmer: TrimmerPrefs::default(),
            api_media_folders: Vec::new(),
            clippy: assistant::ClippySettings::default(),
            clippy_window: assistant::ClippyWindow::default(),
            api: ApiPrefs::default(),
            sections: SettingsSections::default(),
            limit_speed: false,
            speed_limit: 0,
            speed_unit: default_speed_unit(),
            concurrent_fragments: default_concurrent_fragments(),
            socket_timeout: default_socket_timeout(),
            retries: default_retries(),
            fragment_retries: default_retries(),
            proxy: String::new(),
            resume_incomplete: true,
            keep_partial: false,
            restrict_filenames: false,
            embed_metadata: false,
            embed_thumbnail: false,
            embed_subtitles: false,
            write_description: false,
            write_info_json: false,
            keep_original: false,
            audio_quality: default_audio_quality(),
            audio_codec: default_audio_codec(),
            ffmpeg_threads: 0,
            organize_by_type: true,
            auto_retry: true,
            max_auto_retries: default_max_auto_retries(),
            download_profiles: profiles::builtin_profiles(),
            active_profile_id: profiles::default_profile_id(),
            profiles_migrated: true,
            ytdlp_path: PathBuf::new(),
            ffmpeg_path: PathBuf::new(),
            ffprobe_path: PathBuf::new(),
            verbose_logging: false,
        }
    }
}

/// Validates an optional proxy URL (HTTP, HTTPS, SOCKS4, SOCKS4A, SOCKS5, SOCKS5H).
pub fn valid_proxy(input: &str) -> bool {
    let s = input.trim();
    if s.is_empty() {
        return true;
    }
    let Some((scheme, rest)) = s.split_once("://") else {
        return false;
    };
    let scheme_ok = matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "socks4" | "socks4a" | "socks5" | "socks5h"
    );
    scheme_ok && !rest.is_empty() && !rest.chars().any(char::is_whitespace)
}

/// Strips any embedded credentials from a proxy URL before logging or exporting diagnostics.
pub fn sanitize_proxy_for_log(input: &str) -> String {
    let s = input.trim();
    let Some((scheme, rest)) = s.split_once("://") else {
        return if s.is_empty() {
            "None".into()
        } else {
            "<configured>".into()
        };
    };
    let host_part = rest.rsplit_once('@').map(|(_, h)| h).unwrap_or(rest);
    format!("{scheme}://{host_part}")
}

/// Strips ANSI CSI/OSC escape sequences and redacts common sensitive tokens
/// (cookies, auth headers, proxy credentials, CLI password flags, sensitive query params).
pub fn redact_sensitive(input: &str) -> String {
    // 1. Strip ANSI escape sequences and non-printable control chars (keep tab/space).
    let mut clean = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for ch in chars.by_ref() {
                    if ('@'..='~').contains(&ch) {
                        break;
                    }
                }
            } else if matches!(chars.peek(), Some(']')) {
                chars.next();
                for ch in chars.by_ref() {
                    if ch == '\x07' {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\t' || !c.is_control() {
            clean.push(c);
        }
    }

    // 2. Redact Authorization / Cookie header lines.
    let lower = clean.to_ascii_lowercase();
    for header in ["authorization:", "cookie:", "set-cookie:", "x-api-key:"] {
        if let Some(pos) = lower.find(header) {
            let prefix = &clean[..pos + header.len()];
            return format!("{prefix} [REDACTED]");
        }
    }

    // 3. Redact token-by-token (proxy creds, sensitive CLI flags, Bearer tokens, URL query params).
    let sensitive_flags = [
        "--password",
        "-p",
        "--username",
        "-u",
        "--twofactor",
        "--video-password",
        "--ap-password",
        "--cookies",
        "--netrc",
    ];
    let sensitive_params = [
        "token",
        "auth",
        "key",
        "api_key",
        "apikey",
        "access_token",
        "sig",
        "signature",
        "cookie",
        "password",
        "passwd",
        "secret",
        "session",
        "jwt",
    ];
    let mut out = Vec::new();
    let mut redact_next = false;
    for raw_tok in clean.split(' ') {
        if redact_next {
            out.push("[REDACTED]".to_string());
            redact_next = false;
            continue;
        }
        let tok_lower = raw_tok.to_ascii_lowercase();
        if tok_lower == "bearer" || tok_lower == "basic" {
            out.push(raw_tok.to_string());
            redact_next = true;
            continue;
        }
        if sensitive_flags.contains(&tok_lower.as_str()) {
            out.push(raw_tok.to_string());
            redact_next = true;
            continue;
        }
        if let Some((flag, _)) = raw_tok.split_once('=')
            && sensitive_flags.contains(&flag.to_ascii_lowercase().as_str())
        {
            out.push(format!("{flag}=[REDACTED]"));
            continue;
        }
        // Proxy / URL credentials scheme://user:pass@host
        let mut tok = raw_tok.to_string();
        if let Some(idx) = tok.find("://") {
            let after_scheme = idx + 3;
            let end_auth = tok[after_scheme..]
                .find('/')
                .map(|p| after_scheme + p)
                .unwrap_or(tok.len());
            if let Some(at_rel) = tok[after_scheme..end_auth].rfind('@') {
                let at_abs = after_scheme + at_rel;
                tok = format!("{}[REDACTED]{}", &tok[..after_scheme], &tok[at_abs..]);
            }
            // Sensitive URL query parameters
            if let Some(q_pos) = tok.find('?') {
                let base = &tok[..=q_pos];
                let query = &tok[q_pos + 1..];
                let mut rebuilt = Vec::new();
                for pair in query.split('&') {
                    if let Some((k, _)) = pair.split_once('=')
                        && sensitive_params.contains(&k.to_ascii_lowercase().as_str())
                    {
                        rebuilt.push(format!("{k}=[REDACTED]"));
                    } else {
                        rebuilt.push(pair.to_string());
                    }
                }
                tok = format!("{base}{}", rebuilt.join("&"));
            }
        }
        out.push(tok);
    }
    out.join(" ")
}

/// Parses a `#RRGGBB` hexadecimal color string into `0xRRGGBB`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let s = input.trim();
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// Formats a `0xRRGGBB` value as `#RRGGBB`.
pub fn format_hex_color(rgb: u32) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Format {
    pub selector: String,
    pub ext: String,
    pub quality: String,
    pub height: u32,
    pub audio: bool,
    pub bytes: Option<u64>,
    pub merge: bool,
    pub vcodec: String,
    pub acodec: String,
    pub fps: Option<f32>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct JobMeta {
    pub video_codec: String,
    pub audio_codec: String,
    pub height: Option<u32>,
    pub fps: Option<f32>,
    pub bitrate_kbps: Option<u32>,
    pub size_bytes: Option<u64>,
    pub duration: Option<u64>,
    pub author: String,
    pub platform: String,
    pub created_at: Option<i64>,
    pub completed_at: Option<i64>,
}
impl Settings {
    /// Resolves the target download directory under `root`, creating type-based
    /// subfolders (`Videos`, `Audio`, `Playlists`, `Other`) when `organize_by_type` is enabled.
    pub fn destination_for(
        &self,
        root: &std::path::Path,
        kind: MediaKind,
        playlist_name: Option<&str>,
    ) -> PathBuf {
        self.destination_for_with_organize(root, kind, playlist_name, self.organize_by_type)
    }

    /// Resolves the target download directory under `root` using an explicit `organize` flag.
    pub fn destination_for_with_organize(
        &self,
        root: &std::path::Path,
        kind: MediaKind,
        playlist_name: Option<&str>,
        organize: bool,
    ) -> PathBuf {
        if !organize {
            return root.to_path_buf();
        }
        if let Some(name) = playlist_name {
            let safe = filename(name);
            let sub = root.join("Playlists");
            return if safe.is_empty() || safe == "download" {
                sub
            } else {
                sub.join(safe)
            };
        }
        let sub = match kind {
            MediaKind::Video => "Videos",
            MediaKind::Audio => "Audio",
            MediaKind::Other => "Other",
        };
        root.join(sub)
    }
}

/// Returns true when a URL appears to reference a playlist or a video inside one.
pub fn is_playlist_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.contains("list=") || lower.contains("/playlist")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformInfo {
    pub name: &'static str,
    pub icon_path: &'static str,
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

/// Identifies a known media platform from an HTTP/HTTPS URL using proper host matching
/// (no naive substring checks). Returns `None` for unrecognized or invalid URLs.
pub fn detect_platform(raw_url: &str) -> Option<PlatformInfo> {
    let trimmed = raw_url.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if host_matches(&host, "music.youtube.com") {
        return Some(PlatformInfo {
            name: "YouTube Music",
            icon_path: "icons/platforms/youtube-music.svg",
        });
    }
    if host_matches(&host, "youtube.com") || host_matches(&host, "youtu.be") {
        return Some(PlatformInfo {
            name: "YouTube",
            icon_path: "icons/platforms/youtube.svg",
        });
    }
    if host_matches(&host, "instagram.com") || host_matches(&host, "instagr.am") {
        return Some(PlatformInfo {
            name: "Instagram",
            icon_path: "icons/platforms/instagram.svg",
        });
    }
    if host_matches(&host, "x.com") || host_matches(&host, "twitter.com") {
        return Some(PlatformInfo {
            name: "X",
            icon_path: "icons/platforms/x.svg",
        });
    }
    if host_matches(&host, "tiktok.com") {
        return Some(PlatformInfo {
            name: "TikTok",
            icon_path: "icons/platforms/tiktok.svg",
        });
    }
    if host_matches(&host, "facebook.com") || host_matches(&host, "fb.watch") {
        return Some(PlatformInfo {
            name: "Facebook",
            icon_path: "icons/platforms/facebook.svg",
        });
    }
    if host_matches(&host, "twitch.tv") {
        return Some(PlatformInfo {
            name: "Twitch",
            icon_path: "icons/platforms/twitch.svg",
        });
    }
    if host_matches(&host, "reddit.com") || host_matches(&host, "redd.it") {
        return Some(PlatformInfo {
            name: "Reddit",
            icon_path: "icons/platforms/reddit.svg",
        });
    }
    if host_matches(&host, "vimeo.com") {
        return Some(PlatformInfo {
            name: "Vimeo",
            icon_path: "icons/platforms/vimeo.svg",
        });
    }
    if host_matches(&host, "soundcloud.com") || host_matches(&host, "snd.sc") {
        return Some(PlatformInfo {
            name: "SoundCloud",
            icon_path: "icons/platforms/soundcloud.svg",
        });
    }
    if host_matches(&host, "dailymotion.com") || host_matches(&host, "dai.ly") {
        return Some(PlatformInfo {
            name: "Dailymotion",
            icon_path: "icons/platforms/dailymotion.svg",
        });
    }
    None
}

/// Returns true when yt-dlp reported a missing JavaScript runtime required for EJS.
pub fn is_missing_js_runtime_error(msg: &str) -> bool {
    msg.to_ascii_lowercase()
        .contains("no supported javascript runtime")
}

/// Returns true when a failure likely reflects an expired/rejected signed media URL
/// (e.g. YouTube HTTP 403 Forbidden) that may succeed after re-fetching fresh metadata.
pub fn is_expired_media_url_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    for hard_block in [
        "private video",
        "video unavailable",
        "has been removed",
        "copyright",
        "drm",
        "sign in to confirm",
        "members-only",
        "age-restricted",
    ] {
        if lower.contains(hard_block) {
            return false;
        }
    }
    lower.contains("http error 403")
        || lower.contains("403 forbidden")
        || lower.contains("url expired")
}

/// Converts well-known technical yt-dlp failures into concise localized messages
/// while preserving raw output in the integrated Terminal.
pub fn friendly_download_error(raw: &str) -> String {
    if is_missing_js_runtime_error(raw) {
        return i18n::t("err-js-runtime-missing");
    }
    if is_expired_media_url_error(raw) {
        return i18n::t("err-http-403-expired");
    }
    raw.to_string()
}

/// Distinguishes transient network/server errors (eligible for Auto-Retry) from
/// permanent errors (404, private video, unsupported URL, DRM, copyright, etc.).
/// HTTP 403 without hard access restrictions is eligible for metadata refresh + bounded retry.
pub fn is_transient_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    for permanent in [
        "private video",
        "video unavailable",
        "has been removed",
        "copyright",
        "drm",
        "unsupported url",
        "http error 400",
        "http error 401",
        "http error 404",
        "http error 410",
        "sign in to confirm",
        "members-only",
        "age-restricted",
        "not a valid url",
        "cancelled",
        "canceled",
    ] {
        if lower.contains(permanent) {
            return false;
        }
    }
    if is_expired_media_url_error(msg) {
        return true;
    }
    for transient in [
        "timed out",
        "timeout",
        "connection reset",
        "connection refused",
        "connection aborted",
        "temporary failure",
        "network is unreachable",
        "unable to download webpage",
        "unable to download video data",
        "http error 429",
        "http error 500",
        "http error 502",
        "http error 503",
        "http error 504",
        "ssl:",
        "eof occurred",
        "incomplete read",
        "broken pipe",
        "try again",
        "rate limit",
        "too many requests",
        "name resolution",
        "dns",
        "socket",
    ] {
        if lower.contains(transient) {
            return true;
        }
    }
    false
}

/// Progressive retry delay in seconds for the given 1-based retry attempt.
pub fn retry_backoff_secs(attempt: u32) -> u32 {
    match attempt {
        0 | 1 => 5,
        2 => 15,
        3 => 30,
        _ => 60,
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistEntry {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration: u64,
    #[serde(default)]
    pub thumb: String,
    #[serde(default)]
    pub unavailable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Media {
    pub url: String,
    pub title: String,
    pub author: String,
    pub site: String,
    pub duration: u64,
    pub thumb: String,
    pub playlist: bool,
    pub entries: Vec<PlaylistEntry>,
    pub formats: Vec<Format>,
    pub subs: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum State {
    #[default]
    Queued,
    Downloading,
    Processing,
    Paused,
    Interrupted,
    Cancelled,
    Failed,
    Completed,
}
impl State {
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::Paused | Self::Interrupted | Self::Failed | Self::Cancelled
        )
    }
    /// Only a resumed job can leave a stopped state. Repeated transitions are no-ops.
    pub fn transition(&mut self, next: Self) -> bool {
        use State::*;
        let allowed = match (*self, next) {
            (Queued, Downloading | Processing | Failed | Paused | Cancelled) => true,
            (Downloading, Processing) | (Processing, Downloading) => true,
            (s, Completed | Interrupted | Paused | Failed | Cancelled) => s.running(),
            (s, Queued) => s.retryable(),
            _ => false,
        };
        if allowed {
            *self = next;
        }
        allowed
    }
    pub fn running(self) -> bool {
        matches!(self, Self::Downloading | Self::Processing)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Video,
    Audio,
    Other,
}

const AUDIO_EXTS: &[&str] = &[
    "mp3", "m4a", "opus", "flac", "wav", "ogg", "aac", "wma", "alac", "aiff", "oga",
];
const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "flv", "wmv", "m4v", "ts", "mpg", "mpeg", "3gp", "ogv",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryBucket {
    Today,
    Yesterday,
    Earlier,
}

/// Groups a Unix timestamp (seconds) into Today, Yesterday, or Earlier relative to `now_secs`.
pub fn history_bucket(ts_secs: i64, now_secs: i64) -> HistoryBucket {
    let day = ts_secs.max(0).div_euclid(86_400);
    let today = now_secs.max(0).div_euclid(86_400);
    match today - day {
        d if d <= 0 => HistoryBucket::Today,
        1 => HistoryBucket::Yesterday,
        _ => HistoryBucket::Earlier,
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistDownloadedItem {
    pub index: usize,
    pub title: String,
    pub duration: u64,
    pub file: PathBuf,
    pub audio: bool,
}

/// Internal scheduling priority for queued downloads.
/// Prepared for future UI controls without altering current default FIFO ordering.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum DownloadPriority {
    Low = 0,
    #[default]
    Normal = 1,
    High = 2,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub availability: Availability,
    #[serde(skip_serializing_if = "std::collections::HashSet::is_empty")]
    pub unavailable_tracks: std::collections::HashSet<usize>,
    pub id: i64,
    #[serde(default)]
    pub priority: DownloadPriority,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    pub url: String,
    pub name: String,
    pub folder: PathBuf,
    pub thumbnail: PathBuf,
    pub format: Format,
    pub output: String,
    pub sub: String,
    pub playlist: bool,
    /// Submitted remotely: only site-specific extractors may be used, never the
    /// generic one that fetches arbitrary addresses.
    #[serde(default)]
    pub restricted: bool,
    #[serde(default)]
    pub playlist_items: String,
    #[serde(default)]
    pub playlist_total: usize,
    #[serde(default)]
    pub playlist_selected_count: usize,
    #[serde(default)]
    pub playlist_done: usize,
    #[serde(default)]
    pub playlist_failed: usize,
    #[serde(default)]
    pub playlist_bytes: u64,
    #[serde(default)]
    pub playlist_files: Vec<PlaylistDownloadedItem>,
    #[serde(default)]
    pub history_hidden: bool,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub retry_count: u32,
    #[serde(default)]
    pub retry_in_secs: Option<u32>,
    pub state: State,
    pub error: String,
    pub file: PathBuf,
    pub meta: JobMeta,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_snapshot: Option<profiles::DownloadProfile>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Availability {
    #[default]
    Available,
    Deleted,
    Unavailable,
}

impl Job {
    pub fn missing(&self) -> bool {
        self.availability != Availability::Available
    }

    /// Returns the actual lowercase file extension when available, falling back
    /// to the chosen output format (excluding `"best"`) and then the source extension.
    pub fn effective_extension(&self) -> Option<String> {
        self.file
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty())
            .or_else(|| {
                let out = self.output.trim();
                (!out.is_empty() && !out.eq_ignore_ascii_case("best")).then_some(out)
            })
            .or_else(|| {
                let ext = self.format.ext.trim();
                (!ext.is_empty()).then_some(ext)
            })
            .map(|e| e.to_ascii_lowercase())
    }

    /// Returns the target item count for a playlist job (selected subset when partial,
    /// otherwise the full playlist total).
    pub fn target_playlist_count(&self) -> usize {
        if self.playlist_selected_count > 0 {
            self.playlist_selected_count
        } else {
            self.playlist_total
        }
    }

    /// Resolves a human-friendly source platform name from stored metadata or the URL.
    pub fn platform_name(&self) -> Option<String> {
        if let Some(info) = detect_platform(&self.url) {
            return Some(info.name.to_string());
        }
        let raw = self.meta.platform.trim();
        (!raw.is_empty()).then(|| raw.to_string())
    }

    /// Returns the icon asset name and localized tooltip describing the real media format.
    pub fn media_badge(&self) -> (&'static str, String) {
        if self.playlist {
            return ("list-video", i18n::t("media-badge-playlist"));
        }
        let ext = self.effective_extension().map(|e| e.to_uppercase());
        match self.media_kind() {
            MediaKind::Audio => {
                let tip = match ext {
                    Some(fmt) => i18n::t_args("media-badge-audio", &[("format", fmt.into())]),
                    None => i18n::t("media-badge-audio-generic"),
                };
                ("music", tip)
            }
            MediaKind::Video => {
                let tip = match ext {
                    Some(fmt) => i18n::t_args("media-badge-video", &[("format", fmt.into())]),
                    None => i18n::t("media-badge-video-generic"),
                };
                ("video", tip)
            }
            MediaKind::Other => {
                let tip = match ext {
                    Some(fmt) => i18n::t_args("media-badge-other", &[("format", fmt.into())]),
                    None => i18n::t("media-badge-other-generic"),
                };
                ("file", tip)
            }
        }
    }

    /// Classifies the job using final produced file, chosen output format, and stream metadata
    /// rather than relying solely on yt-dlp's original source extension.
    pub fn media_kind(&self) -> MediaKind {
        if let Some(file_ext) = self
            .file
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
        {
            if AUDIO_EXTS.contains(&file_ext.as_str()) {
                return MediaKind::Audio;
            }
            if VIDEO_EXTS.contains(&file_ext.as_str()) {
                return MediaKind::Video;
            }
        }
        if self.format.audio {
            return MediaKind::Audio;
        }
        match self.effective_extension().as_deref() {
            Some(ext) if AUDIO_EXTS.contains(&ext) => MediaKind::Audio,
            Some(ext) if VIDEO_EXTS.contains(&ext) => MediaKind::Video,
            Some("webm") => MediaKind::Video,
            _ if self.format.height > 0 => MediaKind::Video,
            _ => MediaKind::Other,
        }
    }
}
pub fn normalize_url(url: &str) -> String {
    let trimmed = url.trim();
    let trimmed = trimmed.strip_suffix('#').unwrap_or(trimmed);
    trimmed.to_string()
}

/// The library is newest-first. Returns queued jobs ordered by scheduling priority
/// (High -> Normal -> Low) and FIFO insertion order within the same priority tier.
pub fn queued_jobs(jobs: &[Job]) -> Vec<&Job> {
    let mut pending: Vec<&Job> = jobs
        .iter()
        .rev()
        .filter(|job| job.state == State::Queued)
        .collect();
    pending.sort_by_key(|job| std::cmp::Reverse(job.priority));
    pending
}

/// Returns true if an active (queued, downloading, or processing) job already targets the same URL.
pub fn is_duplicate_active(jobs: &[Job], url: &str) -> bool {
    let target = normalize_url(url);
    if target.is_empty() {
        return false;
    }
    jobs.iter().any(|j| {
        matches!(
            j.state,
            State::Queued | State::Downloading | State::Processing
        ) && normalize_url(&j.url) == target
    })
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    pub fraction: f32,
    pub speed: f64,
    pub eta: Option<u64>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}
pub fn filename(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect::<String>()
        .trim_matches([' ', '.'])
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_api_is_disabled_for_new_and_existing_settings() {
        let legacy: Settings = serde_json::from_str(r#"{"theme":"default-dark"}"#).unwrap();
        for prefs in [Settings::default().api, legacy.api] {
            assert!(!prefs.enabled);
            assert_eq!(prefs.port, DEFAULT_API_PORT);
        }
        let partial: ApiPrefs = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert_eq!(partial.port, DEFAULT_API_PORT);
    }
    #[test]
    fn output_stays_in_its_directory() {
        for name in ["../test", r"C:\foo\bar", "a/b", "my\nvideo"] {
            assert_eq!(
                std::path::Path::new(&filename(name)).components().count(),
                1
            );
        }
        assert_eq!(filename(" .. "), "");
        assert_eq!(filename("Vídeo № 3"), "Vídeo № 3");
    }

    #[test]
    fn classifies_media_by_final_output_and_metadata() {
        // Post-processed audio extracted from an mp4 source must classify as Audio.
        let extracted_audio = Job {
            format: Format {
                ext: "mp4".into(),
                audio: true,
                ..Default::default()
            },
            output: "mp3".into(),
            file: PathBuf::from("/tmp/track.mp3"),
            ..Default::default()
        };
        assert_eq!(extracted_audio.media_kind(), MediaKind::Audio);

        // Video remuxed from webm to mkv classifies as Video.
        let remuxed_video = Job {
            format: Format {
                ext: "webm".into(),
                height: 1080,
                audio: false,
                ..Default::default()
            },
            output: "mkv".into(),
            file: PathBuf::from("/tmp/movie.mkv"),
            ..Default::default()
        };
        assert_eq!(remuxed_video.media_kind(), MediaKind::Video);

        // Playlist with audio tracks still classifies as Audio while playlist == true.
        let audio_playlist = Job {
            playlist: true,
            format: Format {
                ext: "m4a".into(),
                audio: true,
                ..Default::default()
            },
            output: "opus".into(),
            ..Default::default()
        };
        assert!(audio_playlist.playlist);
        assert_eq!(audio_playlist.media_kind(), MediaKind::Audio);

        // Non-video, non-audio artifact classifies as Other.
        let other = Job {
            format: Format {
                ext: "zip".into(),
                audio: false,
                height: 0,
                ..Default::default()
            },
            output: "zip".into(),
            ..Default::default()
        };
        assert_eq!(other.media_kind(), MediaKind::Other);
    }

    #[test]
    fn duplicate_detection_checks_active_states_only() {
        let jobs = vec![
            Job {
                url: "https://example.org/video#".into(),
                state: State::Downloading,
                ..Default::default()
            },
            Job {
                url: "https://example.org/done".into(),
                state: State::Completed,
                ..Default::default()
            },
        ];
        assert!(is_duplicate_active(&jobs, " https://example.org/video "));
        assert!(!is_duplicate_active(&jobs, "https://example.org/done"));
        assert!(!is_duplicate_active(&jobs, "https://example.org/other"));
    }

    #[test]
    fn download_priority_orders_queued_jobs_and_defaults_to_three_concurrent() {
        assert_eq!(Settings::default().limit, 3);
        let mk = |id: i64, priority: DownloadPriority| Job {
            id,
            priority,
            state: State::Queued,
            ..Job::default()
        };
        // Newest-first library order: id=4 (Low), id=3 (High), id=2 (Normal), id=1 (High)
        let jobs = vec![
            mk(4, DownloadPriority::Low),
            mk(3, DownloadPriority::High),
            mk(2, DownloadPriority::Normal),
            mk(1, DownloadPriority::High),
        ];
        let ordered: Vec<i64> = queued_jobs(&jobs).into_iter().map(|j| j.id).collect();
        // High first (FIFO: 1 then 3), then Normal (2), then Low (4).
        assert_eq!(ordered, vec![1, 3, 2, 4]);
    }

    #[test]
    fn metadata_prefs_defaults_show_type_icons_for_legacy_configs() {
        assert!(MetadataPrefs::default().show_type_icons);
        let parsed: MetadataPrefs = serde_json::from_str(r#"{"show_technical":false}"#).unwrap();
        assert!(!parsed.show_technical);
        assert!(parsed.show_type_icons);
    }

    #[test]
    fn hex_color_validation() {
        assert_eq!(parse_hex_color("#AAC4FF"), Some(0xAAC4FF));
        assert_eq!(parse_hex_color(" #355ece "), Some(0x355ECE));
        assert_eq!(parse_hex_color("#000000"), Some(0x000000));
        assert_eq!(format_hex_color(0x355ECE), "#355ECE");
        assert_eq!(parse_hex_color("355ECE"), None);
        assert_eq!(parse_hex_color("#355"), None);
        assert_eq!(parse_hex_color("#355ECEFF"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn proxy_validation_and_sanitization() {
        assert!(valid_proxy(""));
        assert!(valid_proxy("http://127.0.0.1:8080"));
        assert!(valid_proxy("socks5://user:secret@127.0.0.1:1080"));
        assert!(!valid_proxy("ftp://example.com"));
        assert!(!valid_proxy("not a proxy"));
        assert_eq!(
            sanitize_proxy_for_log("socks5://user:secret@127.0.0.1:1080"),
            "socks5://127.0.0.1:1080"
        );
        assert_eq!(sanitize_proxy_for_log(""), "None");
    }

    #[test]
    fn terminal_redaction_masks_credentials_tokens_and_ansi() {
        assert_eq!(
            redact_sensitive(
                "\x1b[32mDownloading\x1b[0m https://user:pw@example.org/v?id=1&token=abc123&sig=xyz"
            ),
            "Downloading https://[REDACTED]@example.org/v?id=1&token=[REDACTED]&sig=[REDACTED]"
        );
        assert_eq!(
            redact_sensitive("Authorization: Bearer supersecret"),
            "Authorization: [REDACTED]"
        );
        assert_eq!(
            redact_sensitive("yt-dlp --password mypass --proxy http://u:p@127.0.0.1:8080"),
            "yt-dlp --password [REDACTED] --proxy http://[REDACTED]@127.0.0.1:8080"
        );
    }

    #[test]
    fn centralized_version_helpers_match_v26_4_1() {
        assert_eq!(APP_NAME, "ClipX");
        assert_eq!(APP_VERSION_SEMVER, "27.1.0");
        assert_eq!(app_version_public(), "27.1");
        assert_eq!(app_version_short(), "v27.1");
        assert_eq!(app_version_display(), "v27.1");
        assert_eq!(app_version_cli(), "ClipX v27.1 (27.1.0)");
        assert_eq!(format_public_version("26.4.0"), "26.4");
        assert_eq!(format_public_version("26.4.1"), "26.4.1");
        assert_eq!(format_public_version("26.4.2"), "26.4.2");
        assert_eq!(format_public_version("26.4.10"), "26.4.10");
        assert_eq!(format_short_version("26.4.0"), "v26.4");
        assert_eq!(format_short_version("26.4.1"), "v26.4.1");
        assert_eq!(format_short_version("26.4.2"), "v26.4.2");
        assert_eq!(format_short_version("27.1.0"), "v27.1");
    }

    #[test]
    fn auto_paste_links_defaults_enabled_for_legacy_configs() {
        let parsed: Settings = serde_json::from_str("{}").unwrap();
        assert!(parsed.auto_paste_links);
    }

    #[test]
    fn legacy_settings_default_tools_visible_and_preserve_terminal_enabled() {
        let parsed: Settings = serde_json::from_str(r#"{"terminal":{"enabled":false}}"#).unwrap();
        assert!(parsed.converter.enabled);
        assert!(parsed.compressor.enabled);
        assert!(parsed.trimmer.enabled);
        assert!(parsed.compressor.output_dir.as_os_str().is_empty());
        assert!(parsed.terminal.show_in_sidebar);
        assert!(!parsed.terminal.enabled);
    }

    #[test]
    fn auto_retry_classifies_transient_vs_permanent_errors() {
        assert!(is_transient_error("HTTP Error 429: Too Many Requests"));
        assert!(is_transient_error("ERROR: connection reset by peer"));
        assert!(is_transient_error("HTTP Error 503: Service Unavailable"));
        assert!(is_transient_error("Read timed out"));
        assert!(!is_transient_error("ERROR: Video unavailable"));
        assert!(!is_transient_error("ERROR: Private video"));
        assert!(!is_transient_error("HTTP Error 404: Not Found"));
        assert!(!is_transient_error("Unsupported URL: https://example.com"));
        assert_eq!(retry_backoff_secs(1), 5);
        assert_eq!(retry_backoff_secs(2), 15);
        assert_eq!(retry_backoff_secs(3), 30);
        assert_eq!(retry_backoff_secs(4), 60);
    }

    #[test]
    fn organization_routes_media_types_and_playlists() {
        let s = Settings::default();
        let root = std::path::Path::new("/home/user/Documents/ClipX");
        assert_eq!(
            s.destination_for(root, MediaKind::Video, None),
            root.join("Videos")
        );
        assert_eq!(
            s.destination_for(root, MediaKind::Audio, None),
            root.join("Audio")
        );
        assert_eq!(
            s.destination_for(root, MediaKind::Other, None),
            root.join("Other")
        );
        assert_eq!(
            s.destination_for(root, MediaKind::Video, Some("My Playlist")),
            root.join("Playlists").join("My Playlist")
        );
        let flat = Settings {
            organize_by_type: false,
            ..Default::default()
        };
        assert_eq!(flat.destination_for(root, MediaKind::Video, None), root);
    }

    #[test]
    fn detects_playlist_urls() {
        assert!(is_playlist_url("https://youtube.com/playlist?list=PL12345"));
        assert!(is_playlist_url(
            "https://youtube.com/watch?v=abc&list=PL12345"
        ));
        assert!(!is_playlist_url("https://youtube.com/watch?v=abc"));
    }

    #[test]
    fn detects_supported_platforms_without_substring_spoofing() {
        assert_eq!(
            detect_platform("https://music.youtube.com/watch?v=abc").map(|p| p.name),
            Some("YouTube Music")
        );
        assert_eq!(
            detect_platform("https://www.youtube.com/watch?v=abc").map(|p| p.name),
            Some("YouTube")
        );
        assert_eq!(
            detect_platform("https://youtu.be/abc").map(|p| p.name),
            Some("YouTube")
        );
        assert_eq!(
            detect_platform("  HTTPS://x.com/user/status/1  ").map(|p| p.name),
            Some("X")
        );
        assert_eq!(
            detect_platform("https://twitter.com/user/status/1").map(|p| p.name),
            Some("X")
        );
        assert_eq!(
            detect_platform("https://www.instagram.com/reel/xyz/").map(|p| p.name),
            Some("Instagram")
        );
        assert_eq!(
            detect_platform("https://vm.tiktok.com/ZM123/").map(|p| p.name),
            Some("TikTok")
        );
        assert_eq!(
            detect_platform("https://fb.watch/abc/").map(|p| p.name),
            Some("Facebook")
        );
        assert_eq!(
            detect_platform("https://clips.twitch.tv/Abc").map(|p| p.name),
            Some("Twitch")
        );
        assert_eq!(
            detect_platform("https://old.reddit.com/r/rust").map(|p| p.name),
            Some("Reddit")
        );
        assert_eq!(
            detect_platform("https://vimeo.com/12345").map(|p| p.name),
            Some("Vimeo")
        );
        assert_eq!(
            detect_platform("https://soundcloud.com/artist/track").map(|p| p.name),
            Some("SoundCloud")
        );
        assert_eq!(
            detect_platform("https://www.dailymotion.com/video/x123").map(|p| p.name),
            Some("Dailymotion")
        );
        // Must NOT match spoofed domains or paths
        assert_eq!(detect_platform("https://evil.com/youtube.com/watch"), None);
        assert_eq!(detect_platform("https://notyoutube.com/watch?v=1"), None);
        assert_eq!(detect_platform("https://example.org/video.mp4"), None);
        assert_eq!(detect_platform(""), None);
        assert_eq!(detect_platform("ftp://youtube.com/watch"), None);
    }

    #[test]
    fn media_badge_uses_real_file_extension_and_playlist_collection() {
        let _guard = i18n::TEST_LOCALE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        i18n::set_locale(i18n::Locale::EnUs);
        let audio = Job {
            file: PathBuf::from("/tmp/song.mp3"),
            output: "best".into(),
            ..Default::default()
        };
        assert_eq!(audio.media_kind(), MediaKind::Audio);
        assert_eq!(audio.media_badge(), ("music", "MP3 Audio".into()));

        let video = Job {
            file: PathBuf::from("/tmp/clip.mkv"),
            output: "mp4".into(),
            ..Default::default()
        };
        assert_eq!(video.media_kind(), MediaKind::Video);
        assert_eq!(video.media_badge(), ("video", "MKV Video".into()));

        let pl = Job {
            playlist: true,
            playlist_total: 7,
            playlist_selected_count: 3,
            output: "mp4".into(),
            ..Default::default()
        };
        assert_eq!(pl.target_playlist_count(), 3);
        assert_eq!(pl.media_badge(), ("list-video", "Playlist".into()));

        let other = Job {
            file: PathBuf::from("/tmp/archive.zip"),
            output: "zip".into(),
            ..Default::default()
        };
        assert_eq!(other.media_kind(), MediaKind::Other);
        assert_eq!(other.media_badge(), ("file", "ZIP File".into()));

        i18n::set_locale(i18n::Locale::PtBr);
        assert_eq!(audio.media_badge(), ("music", "Áudio MP3".into()));
        assert_eq!(video.media_badge(), ("video", "Vídeo MKV".into()));
        i18n::set_locale(i18n::Locale::EnUs);
    }

    #[test]
    fn http_403_and_js_runtime_errors_and_history_buckets() {
        assert!(is_expired_media_url_error("HTTP Error 403: Forbidden"));
        assert!(is_transient_error("HTTP Error 403: Forbidden"));
        assert!(!is_expired_media_url_error("HTTP Error 403: Private video"));
        assert!(!is_transient_error("HTTP Error 403: Private video"));
        assert!(!is_transient_error("HTTP Error 404: Not Found"));
        assert!(is_missing_js_runtime_error(
            "WARNING: [youtube] No supported JavaScript runtime could be found"
        ));
        assert!(friendly_download_error("HTTP Error 403: Forbidden").contains("403"));
        let now = 1_766_400_000i64; // exact day boundary + some hours
        assert_eq!(history_bucket(now - 60, now), HistoryBucket::Today);
        assert_eq!(history_bucket(now - 86_400, now), HistoryBucket::Yesterday);
        assert_eq!(
            history_bucket(now - 3 * 86_400, now),
            HistoryBucket::Earlier
        );
    }

    #[test]
    fn new_download_behavior_defaults_to_ask_and_playlist_files_store_items() {
        let s = Settings::default();
        assert_eq!(s.new_download_behavior, NewDownloadBehavior::Ask);
        // Existing serialized variants and the new Batch variant must all round-trip cleanly.
        for (json, expected) in [
            (
                r#"{"new_download_behavior":"Ask"}"#,
                NewDownloadBehavior::Ask,
            ),
            (
                r#"{"new_download_behavior":"Smart"}"#,
                NewDownloadBehavior::Smart,
            ),
            (
                r#"{"new_download_behavior":"Custom"}"#,
                NewDownloadBehavior::Custom,
            ),
            (
                r#"{"new_download_behavior":"Batch"}"#,
                NewDownloadBehavior::Batch,
            ),
        ] {
            let parsed: Settings = serde_json::from_str(json).unwrap();
            assert_eq!(parsed.new_download_behavior, expected);
        }
        // Legacy configs containing the removed `show_url_bar` key must still load cleanly.
        let legacy: Settings =
            serde_json::from_str(r#"{"show_url_bar": false, "limit": 5}"#).unwrap();
        assert_eq!(legacy.limit, 5);
        let j = Job {
            playlist: true,
            playlist_files: vec![PlaylistDownloadedItem {
                index: 2,
                title: "Track Two".into(),
                duration: 215,
                file: PathBuf::from("/tmp/002 - Track Two.mp3"),
                audio: true,
            }],
            ..Default::default()
        };
        assert_eq!(j.playlist_files.len(), 1);
        assert_eq!(j.playlist_files[0].index, 2);
        assert!(j.playlist_files[0].audio);
    }

    #[test]
    fn ui_font_size_defaults_and_clamps() {
        let legacy: Settings = serde_json::from_str(r#"{"theme":"default-dark"}"#).unwrap();
        assert_eq!(legacy.ui_font_size, DEFAULT_UI_FONT_SIZE);
        // Upgrading users keep the sidebar and no menu bar.
        assert_eq!(legacy.navigation_layout, NavigationLayout::Vertical);
        assert!(!legacy.show_menu_bar);
        assert_eq!(normalize_ui_font_size(2), MIN_UI_FONT_SIZE);
        assert_eq!(normalize_ui_font_size(99), MAX_UI_FONT_SIZE);
        assert_eq!(normalize_ui_font_size(16), 16);
    }

    #[test]
    fn font_preferences_default_deserialize_and_validate() {
        let defaults = Settings::default();
        assert_eq!(defaults.primary_font, DEFAULT_PRIMARY_FONT);
        assert_eq!(defaults.secondary_font, DEFAULT_SECONDARY_FONT);

        // Legacy persisted settings without font keys must fall back cleanly to defaults.
        let legacy: Settings = serde_json::from_str(r#"{"theme":"default-dark"}"#).unwrap();
        assert_eq!(legacy.primary_font, DEFAULT_PRIMARY_FONT);
        assert_eq!(legacy.secondary_font, DEFAULT_SECONDARY_FONT);

        // Supported bundled fonts match case-insensitively and unknown names fall back.
        assert_eq!(
            normalize_font_family("noto sans", DEFAULT_PRIMARY_FONT),
            "Noto Sans"
        );
        assert_eq!(
            normalize_font_family("Inter", DEFAULT_SECONDARY_FONT),
            "Inter"
        );
        for family in [
            "Manrope",
            "DM Sans",
            "Plus Jakarta Sans",
            "Source Sans 3",
            "IBM Plex Sans",
        ] {
            assert_eq!(normalize_font_family(family, DEFAULT_PRIMARY_FONT), family);
            assert_eq!(
                normalize_font_family(&family.to_lowercase(), DEFAULT_SECONDARY_FONT),
                family
            );
        }
        // New fonts must not change the shipped defaults.
        assert_eq!(DEFAULT_PRIMARY_FONT, "JetBrains Mono");
        assert_eq!(DEFAULT_SECONDARY_FONT, "Adwaita Mono");
        assert_eq!(
            normalize_font_family("NonExistentFont", DEFAULT_PRIMARY_FONT),
            DEFAULT_PRIMARY_FONT
        );
        assert_eq!(
            normalize_font_family("", DEFAULT_SECONDARY_FONT),
            DEFAULT_SECONDARY_FONT
        );
    }

    #[test]
    fn update_prefs_and_status_bar_update_slot_default_independently() {
        let defaults = UpdatePrefs::default();
        assert!(defaults.auto_check);
        assert!(defaults.auto_download);
        assert!(defaults.auto_install);

        // Legacy persisted settings with only `auto_check` keep new toggles enabled by default.
        let legacy: UpdatePrefs = serde_json::from_str(r#"{"auto_check":false}"#).unwrap();
        assert!(!legacy.auto_check);
        assert!(legacy.auto_download);
        assert!(legacy.auto_install);

        let partial: UpdatePrefs = serde_json::from_str(
            r#"{"auto_check":true,"auto_download":false,"auto_install":true}"#,
        )
        .unwrap();
        assert!(partial.auto_check);
        assert!(!partial.auto_download);
        assert!(partial.auto_install);

        let sb_default = StatusBarLayout::default();
        assert_eq!(sb_default.update, StatusDock::Right);
        assert!(sb_default.show_update);

        let sb_legacy: StatusBarLayout = serde_json::from_str(r#"{"show_bar":true}"#).unwrap();
        assert_eq!(sb_legacy.update, StatusDock::Right);
        assert!(sb_legacy.show_update);
    }
}

#[cfg(test)]
mod lifecycle {
    use super::State::*;
    #[test]
    fn late_and_duplicate_events() {
        let mut s = Queued;
        assert!(!s.transition(Completed));
        for step in [Downloading, Processing, Downloading, Processing, Completed] {
            assert!(s.transition(step))
        }
        for late in [
            Completed,
            Downloading,
            Processing,
            Failed,
            Cancelled,
            Queued,
            Paused,
        ] {
            assert!(!s.transition(late));
            assert_eq!(s, Completed)
        }
    }
    #[test]
    fn stopped_jobs_require_explicit_retry() {
        for stop in [Failed, Paused, Cancelled, Interrupted] {
            let mut s = Processing;
            assert!(s.transition(stop));
            assert!(!s.transition(Completed));
            assert!(!s.transition(Downloading));
            assert!(s.transition(Queued));
            assert!(s.transition(Downloading));
        }
    }
}
