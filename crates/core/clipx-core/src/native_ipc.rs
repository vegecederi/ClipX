//! Shared local IPC and Native Messaging protocol contract between the ClipX
//! desktop application, `clipx-native-host`, and the official browser extension.
//!
//! All transport messages are versioned, strictly typed JSON objects with zero
//! arbitrary command execution, zero cookies, and strict HTTP/HTTPS URL checks.

use crate::theme::{ThemeAppearance, ThemeId, ThemePaletteSpec, ThemePreference, mix_rgb};
use crate::{APP_NAME, APP_VERSION_SEMVER, app_version_short, parse_hex_color};
use serde::{Deserialize, Serialize};

/// Current protocol version spoken by the extension, native host, and desktop IPC.
pub const NATIVE_PROTOCOL_VERSION: u32 = 1;

/// Maximum incoming JSON message size accepted from a browser extension (64 KiB).
pub const MAX_NATIVE_MESSAGE_BYTES: usize = 64 * 1024;

/// Maximum outgoing JSON message size allowed by Chromium Native Messaging (1 MiB).
pub const MAX_NATIVE_RESPONSE_BYTES: usize = 1024 * 1024;

/// Maximum accepted URL length for download requests.
pub const MAX_URL_LEN: usize = 4096;

/// Strictly validates that `raw` is a single, well-formed `http://` or `https://` URL
/// without control characters, whitespace, or CLI option prefixes.
pub fn validate_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_URL_LEN {
        return None;
    }
    if trimmed.starts_with('-') || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    if rest.is_empty() {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        // Reject empty host and userinfo tricks unless strictly needed.
        // Note: rejecting userinfo prevents spoofed hostnames like https://youtube.com@evil.test.
        return None;
    }
    let host = if authority.starts_with('[') {
        // IPv6 literal
        let end = authority.find(']')?;
        let inner = &authority[1..end];
        if inner.is_empty() {
            return None;
        }
        let after = &authority[end + 1..];
        if !after.is_empty() {
            let port = after.strip_prefix(':')?;
            if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
        }
        inner
    } else if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        h
    } else {
        authority
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c))
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Formats a `0xRRGGBB` integer into `#rrggbb`.
pub fn rgb_to_hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0x00ff_ffff)
}

/// Serializable CSS-ready palette snapshot derived straight from ClipX's Theme Engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeCssPalette {
    pub bg: String,
    pub surface: String,
    pub elevated: String,
    pub input_bg: String,
    pub text: String,
    pub text_secondary: String,
    pub text_muted: String,
    pub border: String,
    pub border_subtle: String,
    pub hover: String,
    pub pressed: String,
    pub accent: String,
    pub accent_hover: String,
    pub accent_pressed: String,
    pub accent_ink: String,
    pub ok: String,
    pub warn: String,
    pub bad: String,
    pub info: String,
}

impl ThemeCssPalette {
    pub fn from_spec(spec: &ThemePaletteSpec, custom_accent: Option<u32>, is_dark: bool) -> Self {
        let accent = custom_accent.unwrap_or(spec.accent);
        let accent_ink = custom_accent
            .map(|rgb| {
                if crate::theme::contrast_ratio(rgb, 0x0c0e11)
                    >= crate::theme::contrast_ratio(rgb, 0xffffff)
                {
                    0x0c0e11
                } else {
                    0xffffff
                }
            })
            .unwrap_or(spec.accent_ink);
        let mix_target = if is_dark { 0xffffff } else { 0x000000 };
        let accent_hover = mix_rgb(accent, mix_target, if is_dark { 0.14 } else { 0.10 });
        let accent_pressed = mix_rgb(accent, mix_target, if is_dark { 0.24 } else { 0.18 });
        let pressed = mix_rgb(spec.selected, mix_target, if is_dark { 0.08 } else { 0.06 });
        Self {
            bg: rgb_to_hex(spec.bg),
            surface: rgb_to_hex(spec.rail),
            elevated: rgb_to_hex(spec.elevated),
            input_bg: rgb_to_hex(spec.input_bg),
            text: rgb_to_hex(spec.text),
            text_secondary: rgb_to_hex(spec.text_secondary),
            text_muted: rgb_to_hex(spec.dim),
            border: rgb_to_hex(spec.line),
            border_subtle: rgb_to_hex(spec.line_subtle),
            hover: rgb_to_hex(spec.hover),
            pressed: rgb_to_hex(pressed),
            accent: rgb_to_hex(accent),
            accent_hover: rgb_to_hex(accent_hover),
            accent_pressed: rgb_to_hex(accent_pressed),
            accent_ink: rgb_to_hex(accent_ink),
            ok: rgb_to_hex(spec.ok),
            warn: rgb_to_hex(spec.warn),
            bad: rgb_to_hex(spec.bad),
            info: rgb_to_hex(spec.info),
        }
    }
}

/// Complete theme state synchronized with the ClipX browser extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeSnapshot {
    pub theme_id: String,
    pub theme_name: String,
    pub appearance: String,
    pub accent_hex: String,
    pub reduce_motion: bool,
    pub palette: ThemeCssPalette,
}

impl ThemeSnapshot {
    pub fn from_settings(theme_pref: &str, accent: &str, reduce: bool, system_dark: bool) -> Self {
        let id = ThemePreference::parse(theme_pref).resolve(system_dark);
        Self::from_theme_id(id, parse_hex_color(accent), reduce)
    }

    pub fn from_theme_id(id: ThemeId, custom_accent: Option<u32>, reduce_motion: bool) -> Self {
        let spec = id.spec();
        let is_dark = id.appearance() == ThemeAppearance::Dark;
        let palette = ThemeCssPalette::from_spec(&spec.palette, custom_accent, is_dark);
        Self {
            theme_id: id.id().to_string(),
            theme_name: id.display_name().to_string(),
            appearance: if is_dark { "dark" } else { "light" }.to_string(),
            accent_hex: palette.accent.clone(),
            reduce_motion,
            palette,
        }
    }
}

/// Application metadata returned by `get_app_info` and `ping`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfoSnapshot {
    pub app_name: String,
    pub version: String,
    pub semver: String,
    pub protocol_version: u32,
    pub platform: String,
    pub running: bool,
}

impl AppInfoSnapshot {
    pub fn current(running: bool) -> Self {
        Self {
            app_name: APP_NAME.to_string(),
            version: app_version_short(),
            semver: APP_VERSION_SEMVER.to_string(),
            protocol_version: NATIVE_PROTOCOL_VERSION,
            platform: std::env::consts::OS.to_string(),
            running,
        }
    }
}

/// Operations accepted over both Native Messaging and the local desktop IPC channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NativeOp {
    Ping,
    GetAppInfo,
    GetTheme,
    SmartDownload { url: String },
    CustomDownload { url: String },
    OpenApp,
}

/// Wire request envelope sent from the extension to `clipx-native-host` and onto desktop IPC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeRequest {
    pub protocol_version: u32,
    pub id: String,
    #[serde(flatten)]
    pub action: NativeOp,
}

/// Wire response envelope returned by desktop IPC and `clipx-native-host`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeResponse {
    pub protocol_version: u32,
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_info: Option<AppInfoSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeSnapshot>,
}

impl NativeResponse {
    pub fn ok_status(id: impl Into<String>, status: impl Into<String>) -> Self {
        Self {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            id: id.into(),
            ok: true,
            status: Some(status.into()),
            error_code: None,
            message: None,
            app_info: None,
            theme: None,
        }
    }

    pub fn ok_app_info(id: impl Into<String>, info: AppInfoSnapshot) -> Self {
        Self {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            id: id.into(),
            ok: true,
            status: Some(if info.running { "running" } else { "stopped" }.into()),
            error_code: None,
            message: None,
            app_info: Some(info),
            theme: None,
        }
    }

    pub fn ok_theme(id: impl Into<String>, theme: ThemeSnapshot) -> Self {
        Self {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            id: id.into(),
            ok: true,
            status: Some("ok".into()),
            error_code: None,
            message: None,
            app_info: None,
            theme: Some(theme),
        }
    }

    pub fn err(id: impl Into<String>, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            id: id.into(),
            ok: false,
            status: None,
            error_code: Some(code.into()),
            message: Some(message.into()),
            app_info: None,
            theme: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_and_https_urls_strictly() {
        assert_eq!(
            validate_http_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
        assert_eq!(
            validate_http_url("  http://example.org:8080/video.mp4  ").as_deref(),
            Some("http://example.org:8080/video.mp4")
        );
        assert!(validate_http_url("file:///etc/passwd").is_none());
        assert!(validate_http_url("chrome://extensions").is_none());
        assert!(validate_http_url("javascript:alert(1)").is_none());
        assert!(validate_http_url("--exec=id").is_none());
        assert!(validate_http_url("https://youtube.com@evil.example/video").is_none());
        assert!(validate_http_url("https://example.org/a b").is_none());
        assert!(validate_http_url("https://").is_none());
        assert!(validate_http_url(&format!("https://example.org/{}", "a".repeat(5000))).is_none());
    }

    #[test]
    fn theme_snapshot_covers_all_builtin_themes() {
        for id in ThemeId::ALL {
            let snap = ThemeSnapshot::from_theme_id(id, None, true);
            assert_eq!(snap.theme_id, id.id());
            assert_eq!(snap.theme_name, id.display_name());
            assert!(snap.reduce_motion);
            assert!(snap.palette.bg.starts_with('#') && snap.palette.bg.len() == 7);
            assert!(snap.palette.accent.starts_with('#') && snap.palette.accent.len() == 7);
        }
        let custom = ThemeSnapshot::from_theme_id(ThemeId::Nord, Some(0x22c55e), false);
        assert_eq!(custom.accent_hex, "#22c55e");
        assert!(!custom.reduce_motion);
    }

    #[test]
    fn protocol_request_response_round_trip() {
        let req = NativeRequest {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            id: "req-42".into(),
            action: NativeOp::SmartDownload {
                url: "https://example.org/video".into(),
            },
        };
        let json = serde_json::to_string(&req).unwrap();
        let parsed: NativeRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, req);

        let resp = NativeResponse::ok_status("req-42", "accepted");
        let rjson = serde_json::to_string(&resp).unwrap();
        let rparsed: NativeResponse = serde_json::from_str(&rjson).unwrap();
        assert_eq!(rparsed, resp);
    }
}
