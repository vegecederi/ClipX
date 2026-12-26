//! Persistent, typed Download Profile models, built-in presets, compatibility rules,
//! and migration helpers for Smart Download (and future Custom/Batch reuse).
use crate::{DownloadPriority, Settings, filename};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROFILE_ID_BEST: &str = "builtin-best";
pub const PROFILE_ID_HIGH: &str = "builtin-high";
pub const PROFILE_ID_BALANCED: &str = "builtin-balanced";
pub const PROFILE_ID_DATA_SAVER: &str = "builtin-data-saver";
pub const PROFILE_ID_MUSIC: &str = "builtin-music";
pub const PROFILE_ID_LOSSLESS: &str = "builtin-lossless";

pub const VIDEO_FORMAT_OPTIONS: &[&str] = &["auto", "mp4", "mkv", "webm", "mov"];
pub const AUDIO_FORMAT_OPTIONS: &[&str] = &["mp3", "flac", "m4a", "opus", "ogg", "wav"];
pub const RESOLUTION_OPTIONS: &[u32] = &[0, 2160, 1440, 1080, 720, 480, 360];
pub const FPS_OPTIONS: &[u32] = &[0, 60, 30, 24];
pub const VIDEO_CODEC_OPTIONS: &[&str] = &["auto", "h264", "vp9", "av1", "hevc"];
pub const AUDIO_CODEC_OPTIONS: &[&str] = &["auto", "aac", "opus", "mp3", "flac"];
pub const AUDIO_BITRATE_OPTIONS: &[u32] = &[0, 320, 256, 192, 128, 96];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileMediaType {
    #[default]
    Video,
    Audio,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualityFallback {
    #[default]
    BestWithinLimits,
    Ask,
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaylistBehavior {
    #[default]
    OpenCustom,
    DownloadAll,
    Cancel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicateBehavior {
    #[default]
    Skip,
    KeepBoth,
    Replace,
}

/// Per-profile media-type subfolder organization rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrganizeMode {
    #[default]
    InheritGlobal,
    Enabled,
    Disabled,
}

/// Explicit error returned when a download destination cannot be resolved safely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DestinationError {
    EmptyCustomFolder,
    EmptyDefaultFolder,
}

fn default_true() -> bool {
    true
}

fn default_auto() -> String {
    "auto".into()
}

fn default_audio_quality() -> String {
    "0".into()
}

fn default_filename_template() -> String {
    "{title}".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadProfile {
    pub id: String,
    pub name: String,
    pub built_in: bool,

    // Media settings
    pub media_type: ProfileMediaType,
    #[serde(default = "default_auto")]
    pub output_format: String,
    pub max_resolution: u32,
    pub fps_limit: u32,
    #[serde(default = "default_auto")]
    pub video_codec: String,
    #[serde(default = "default_auto")]
    pub audio_codec: String,
    pub audio_bitrate: u32,
    #[serde(default = "default_audio_quality")]
    pub audio_quality: String,

    // Metadata & post-processing
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    pub embed_chapters: bool,
    pub download_subtitles: bool,
    pub embed_subtitles: bool,
    pub subtitle_lang: String,

    // File & destination
    #[serde(default = "default_true")]
    pub use_default_folder: bool,
    pub custom_folder: PathBuf,
    #[serde(default = "default_true")]
    pub organize_by_type: bool,
    #[serde(default)]
    pub organize_mode: Option<OrganizeMode>,
    #[serde(default = "default_filename_template")]
    pub filename_template: String,
    pub duplicate_behavior: DuplicateBehavior,

    // Download behavior
    pub priority: DownloadPriority,
    pub quality_fallback: QualityFallback,
    pub playlist_behavior: PlaylistBehavior,
}

impl Default for DownloadProfile {
    fn default() -> Self {
        Self {
            id: PROFILE_ID_BALANCED.into(),
            name: "Balanced".into(),
            built_in: false,
            media_type: ProfileMediaType::Video,
            output_format: "mp4".into(),
            max_resolution: 1080,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            audio_bitrate: 0,
            audio_quality: "0".into(),
            embed_metadata: true,
            embed_thumbnail: false,
            embed_chapters: false,
            download_subtitles: false,
            embed_subtitles: false,
            subtitle_lang: String::new(),
            use_default_folder: true,
            custom_folder: PathBuf::new(),
            organize_by_type: true,
            organize_mode: Some(OrganizeMode::InheritGlobal),
            filename_template: default_filename_template(),
            duplicate_behavior: DuplicateBehavior::Skip,
            priority: DownloadPriority::Normal,
            quality_fallback: QualityFallback::BestWithinLimits,
            playlist_behavior: PlaylistBehavior::OpenCustom,
        }
    }
}

pub fn default_profile_id() -> String {
    PROFILE_ID_BALANCED.into()
}

pub fn builtin_profiles() -> Vec<DownloadProfile> {
    vec![
        DownloadProfile {
            id: PROFILE_ID_BEST.into(),
            name: "Best quality".into(),
            built_in: true,
            media_type: ProfileMediaType::Video,
            output_format: "auto".into(),
            max_resolution: 0,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            audio_bitrate: 0,
            embed_metadata: true,
            embed_thumbnail: false,
            embed_chapters: false,
            ..Default::default()
        },
        DownloadProfile {
            id: PROFILE_ID_HIGH.into(),
            name: "High quality".into(),
            built_in: true,
            media_type: ProfileMediaType::Video,
            output_format: "mp4".into(),
            max_resolution: 2160,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            audio_bitrate: 0,
            embed_metadata: true,
            embed_thumbnail: false,
            embed_chapters: false,
            ..Default::default()
        },
        DownloadProfile {
            id: PROFILE_ID_BALANCED.into(),
            name: "Balanced".into(),
            built_in: true,
            media_type: ProfileMediaType::Video,
            output_format: "mp4".into(),
            max_resolution: 1080,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            audio_bitrate: 0,
            embed_metadata: true,
            embed_thumbnail: false,
            embed_chapters: false,
            ..Default::default()
        },
        DownloadProfile {
            id: PROFILE_ID_DATA_SAVER.into(),
            name: "Data saver".into(),
            built_in: true,
            media_type: ProfileMediaType::Video,
            output_format: "mp4".into(),
            max_resolution: 480,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            audio_bitrate: 0,
            embed_metadata: false,
            embed_thumbnail: false,
            embed_chapters: false,
            ..Default::default()
        },
        DownloadProfile {
            id: PROFILE_ID_MUSIC.into(),
            name: "Music".into(),
            built_in: true,
            media_type: ProfileMediaType::Audio,
            output_format: "mp3".into(),
            max_resolution: 0,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "mp3".into(),
            audio_bitrate: 320,
            audio_quality: "320".into(),
            embed_metadata: true,
            embed_thumbnail: true,
            embed_chapters: false,
            download_subtitles: false,
            embed_subtitles: false,
            ..Default::default()
        },
        DownloadProfile {
            id: PROFILE_ID_LOSSLESS.into(),
            name: "Lossless audio".into(),
            built_in: true,
            media_type: ProfileMediaType::Audio,
            output_format: "flac".into(),
            max_resolution: 0,
            fps_limit: 0,
            video_codec: "auto".into(),
            audio_codec: "flac".into(),
            audio_bitrate: 0,
            audio_quality: "0".into(),
            embed_metadata: true,
            embed_thumbnail: false,
            embed_chapters: false,
            download_subtitles: false,
            embed_subtitles: false,
            ..Default::default()
        },
    ]
}

pub fn find_builtin_default(id: &str) -> Option<DownloadProfile> {
    builtin_profiles().into_iter().find(|p| p.id == id)
}

pub fn supports_thumbnail(output_format: &str) -> bool {
    matches!(
        output_format.to_ascii_lowercase().as_str(),
        "auto" | "mp4" | "mkv" | "m4a" | "mp3" | "opus" | "flac" | "ogg"
    )
}

pub fn supports_chapters(output_format: &str) -> bool {
    matches!(
        output_format.to_ascii_lowercase().as_str(),
        "auto" | "mp4" | "mkv" | "webm" | "m4a" | "mp3" | "opus" | "flac" | "ogg"
    )
}

pub fn supports_embed_subtitles(output_format: &str) -> bool {
    matches!(
        output_format.to_ascii_lowercase().as_str(),
        "auto" | "mp4" | "mkv" | "webm"
    )
}

impl DownloadProfile {
    pub fn format_options(&self) -> &'static [&'static str] {
        match self.media_type {
            ProfileMediaType::Video => VIDEO_FORMAT_OPTIONS,
            ProfileMediaType::Audio => AUDIO_FORMAT_OPTIONS,
        }
    }

    /// Cleans up incompatible fields after changing media type or container format.
    pub fn sanitize(&mut self) {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = "Profile".into();
        }
        self.output_format = self.output_format.trim().to_ascii_lowercase();
        let valid_formats = self.format_options();
        if !valid_formats.contains(&self.output_format.as_str()) {
            self.output_format = match self.media_type {
                ProfileMediaType::Video => "mp4".into(),
                ProfileMediaType::Audio => "mp3".into(),
            };
        }
        if !RESOLUTION_OPTIONS.contains(&self.max_resolution) {
            self.max_resolution = 0;
        }
        if !FPS_OPTIONS.contains(&self.fps_limit) {
            self.fps_limit = 0;
        }
        if !VIDEO_CODEC_OPTIONS.contains(&self.video_codec.as_str()) {
            self.video_codec = "auto".into();
        }
        if !AUDIO_CODEC_OPTIONS.contains(&self.audio_codec.as_str()) {
            self.audio_codec = "auto".into();
        }
        if !AUDIO_BITRATE_OPTIONS.contains(&self.audio_bitrate) {
            self.audio_bitrate = 0;
        }
        if self.media_type == ProfileMediaType::Audio {
            self.max_resolution = 0;
            self.fps_limit = 0;
            self.video_codec = "auto".into();
            self.download_subtitles = false;
            self.embed_subtitles = false;
            if self.output_format == "flac" || self.output_format == "wav" {
                self.audio_bitrate = 0;
                self.audio_quality = "0".into();
            }
        }
        if !supports_thumbnail(&self.output_format) {
            self.embed_thumbnail = false;
        }
        if !supports_chapters(&self.output_format) {
            self.embed_chapters = false;
        }
        if !supports_embed_subtitles(&self.output_format) || !self.download_subtitles {
            self.embed_subtitles = false;
        }
        if self.filename_template.trim().is_empty() {
            self.filename_template = default_filename_template();
        }
    }

    /// Resolves a safe filename from the profile template and media metadata.
    pub fn render_filename(&self, title: &str, uploader: &str, media_id: &str) -> String {
        let tpl = if self.filename_template.trim().is_empty() {
            "{title}"
        } else {
            self.filename_template.trim()
        };
        let rendered = tpl
            .replace("{title}", title)
            .replace("{uploader}", uploader)
            .replace("{id}", media_id);
        let safe = filename(&rendered);
        if safe.is_empty() {
            filename(title)
        } else {
            safe
        }
    }

    /// Returns the effective organization mode, migrating legacy profiles transparently.
    pub fn effective_organize_mode(&self) -> OrganizeMode {
        match self.organize_mode {
            Some(mode) => mode,
            None => {
                if self.organize_by_type {
                    OrganizeMode::InheritGlobal
                } else {
                    OrganizeMode::Disabled
                }
            }
        }
    }

    /// Updates both `organize_mode` and the legacy `organize_by_type` boolean for compatibility.
    pub fn set_organize_mode(&mut self, mode: OrganizeMode) {
        self.organize_mode = Some(mode);
        self.organize_by_type = !matches!(mode, OrganizeMode::Disabled);
    }

    /// Returns the effective target root folder for a download using this profile.
    /// Does NOT silently substitute the global folder if a custom folder is explicitly
    /// selected with an empty path — callers enforcing safety should use
    /// `resolve_download_destination`.
    pub fn resolve_root_folder(&self, default_folder: &std::path::Path) -> PathBuf {
        if self.use_default_folder || self.custom_folder.as_os_str().is_empty() {
            default_folder.to_path_buf()
        } else {
            self.custom_folder.clone()
        }
    }
}

/// Centralized download destination resolution following ClipX's strict priority order:
/// 1. Explicit manual destination chosen for this download.
/// 2. Custom folder configured on the active/selected profile (errors if empty — never silently falls back).
/// 3. Global default download folder from Settings.
///
/// After selecting the base folder, applies media-type organization rules when enabled.
/// Returns `(base_folder, effective_folder)`.
pub fn resolve_download_destination(
    prefs: &Settings,
    default_fallback: &std::path::Path,
    profile: Option<&DownloadProfile>,
    manual_root: Option<&std::path::Path>,
    manual_organize: Option<bool>,
    kind: crate::MediaKind,
    playlist_name: Option<&str>,
) -> Result<(PathBuf, PathBuf), DestinationError> {
    let base_root = if let Some(manual) = manual_root.filter(|p| !p.as_os_str().is_empty()) {
        manual.to_path_buf()
    } else if let Some(prof) = profile
        && !prof.use_default_folder
    {
        if prof.custom_folder.as_os_str().is_empty() {
            return Err(DestinationError::EmptyCustomFolder);
        }
        prof.custom_folder.clone()
    } else if !prefs.folder.as_os_str().is_empty() {
        prefs.folder.clone()
    } else if !default_fallback.as_os_str().is_empty() {
        default_fallback.to_path_buf()
    } else {
        return Err(DestinationError::EmptyDefaultFolder);
    };

    let organize = match manual_organize {
        Some(v) => v,
        None => match profile.map(DownloadProfile::effective_organize_mode) {
            Some(OrganizeMode::Enabled) => true,
            Some(OrganizeMode::Disabled) => false,
            Some(OrganizeMode::InheritGlobal) | None => prefs.organize_by_type,
        },
    };
    let effective = prefs.destination_for_with_organize(&base_root, kind, playlist_name, organize);
    Ok((base_root, effective))
}

/// Generates a stable unique custom profile ID.
pub fn new_custom_profile_id(existing: &[DownloadProfile]) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut candidate = format!("custom-{nanos}");
    let mut n = 1usize;
    while existing.iter().any(|p| p.id == candidate) {
        candidate = format!("custom-{nanos}-{n}");
        n += 1;
    }
    candidate
}

impl Settings {
    /// Ensures at least one valid profile exists, migrates legacy Smart Download
    /// preferences once on older configs, and guarantees `active_profile_id` is valid.
    pub fn ensure_valid_profiles(&mut self) {
        if self.download_profiles.is_empty() {
            self.download_profiles = builtin_profiles();
        }
        for p in &mut self.download_profiles {
            if p.organize_mode.is_none() {
                p.organize_mode = Some(if p.organize_by_type {
                    OrganizeMode::InheritGlobal
                } else {
                    OrganizeMode::Disabled
                });
            }
            p.sanitize();
        }
        if !self.profiles_migrated {
            let legacy_video = self.video.trim().to_ascii_lowercase();
            let legacy_quality = self.quality;
            let has_legacy_custom = legacy_video != "mp4"
                || legacy_quality != 1080
                || self.embed_thumbnail
                || !self.embed_metadata
                || self.embed_subtitles
                || !self.organize_by_type;
            if has_legacy_custom {
                let target_id = if matches!(legacy_quality, 2160 | 1440) {
                    PROFILE_ID_HIGH
                } else if matches!(legacy_quality, 480 | 360) {
                    PROFILE_ID_DATA_SAVER
                } else if legacy_quality == 0 {
                    PROFILE_ID_BEST
                } else {
                    PROFILE_ID_BALANCED
                };
                if let Some(prof) = self
                    .download_profiles
                    .iter_mut()
                    .find(|p| p.id == target_id)
                {
                    if VIDEO_FORMAT_OPTIONS.contains(&legacy_video.as_str()) {
                        prof.output_format = legacy_video;
                    }
                    prof.max_resolution = if RESOLUTION_OPTIONS.contains(&legacy_quality) {
                        legacy_quality
                    } else {
                        1080
                    };
                    prof.embed_metadata = self.embed_metadata;
                    prof.embed_thumbnail = self.embed_thumbnail;
                    prof.embed_subtitles = self.embed_subtitles;
                    prof.download_subtitles = self.embed_subtitles;
                    prof.set_organize_mode(if self.organize_by_type {
                        OrganizeMode::InheritGlobal
                    } else {
                        OrganizeMode::Disabled
                    });
                    prof.sanitize();
                    self.active_profile_id = target_id.into();
                }
            }
            self.profiles_migrated = true;
        }
        if !self
            .download_profiles
            .iter()
            .any(|p| p.id == self.active_profile_id)
        {
            self.active_profile_id = self.download_profiles[0].id.clone();
        }
    }

    pub fn active_profile(&self) -> &DownloadProfile {
        self.download_profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
            .or_else(|| self.download_profiles.first())
            .expect("Settings always contains at least one valid DownloadProfile")
    }

    pub fn active_profile_mut(&mut self) -> &mut DownloadProfile {
        self.ensure_valid_profiles();
        let active_id = self.active_profile_id.clone();
        let idx = self
            .download_profiles
            .iter()
            .position(|p| p.id == active_id)
            .unwrap_or(0);
        &mut self.download_profiles[idx]
    }

    pub fn profile_by_id(&self, id: &str) -> Option<&DownloadProfile> {
        self.download_profiles.iter().find(|p| p.id == id)
    }

    pub fn profile_by_id_mut(&mut self, id: &str) -> Option<&mut DownloadProfile> {
        self.download_profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn create_profile(&mut self, name: String, media_type: ProfileMediaType) -> String {
        let id = new_custom_profile_id(&self.download_profiles);
        let mut profile = DownloadProfile {
            id: id.clone(),
            name,
            built_in: false,
            media_type,
            output_format: match media_type {
                ProfileMediaType::Video => "mp4".into(),
                ProfileMediaType::Audio => "mp3".into(),
            },
            ..Default::default()
        };
        profile.sanitize();
        self.download_profiles.push(profile);
        id
    }

    pub fn duplicate_profile(&mut self, source_id: &str) -> Option<String> {
        let mut copy = self.profile_by_id(source_id)?.clone();
        copy.id = new_custom_profile_id(&self.download_profiles);
        copy.built_in = false;
        copy.name = format!("{} (Copy)", copy.name);
        copy.sanitize();
        let id = copy.id.clone();
        self.download_profiles.push(copy);
        Some(id)
    }

    pub fn reset_builtin_profile(&mut self, id: &str) -> bool {
        let Some(default_prof) = find_builtin_default(id) else {
            return false;
        };
        if let Some(slot) = self.download_profiles.iter_mut().find(|p| p.id == id) {
            *slot = default_prof;
            return true;
        }
        false
    }

    pub fn restore_all_builtin_profiles(&mut self) {
        for default_prof in builtin_profiles() {
            if let Some(slot) = self
                .download_profiles
                .iter_mut()
                .find(|p| p.id == default_prof.id)
            {
                *slot = default_prof;
            } else {
                self.download_profiles.push(default_prof);
            }
        }
        self.ensure_valid_profiles();
    }

    /// Deletes a profile, refusing to delete the last remaining profile.
    /// Automatically switches `active_profile_id` when the active profile is deleted.
    pub fn delete_profile(&mut self, id: &str) -> bool {
        if self.download_profiles.len() <= 1 {
            return false;
        }
        let Some(pos) = self.download_profiles.iter().position(|p| p.id == id) else {
            return false;
        };
        self.download_profiles.remove(pos);
        if self.active_profile_id == id {
            self.active_profile_id = self.download_profiles[0].id.clone();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_profiles_cover_all_six_presets_and_sanitize_audio() {
        let list = builtin_profiles();
        assert_eq!(list.len(), 6);
        let music = list.iter().find(|p| p.id == PROFILE_ID_MUSIC).unwrap();
        assert_eq!(music.media_type, ProfileMediaType::Audio);
        assert_eq!(music.output_format, "mp3");
        assert_eq!(music.audio_bitrate, 320);
        assert!(music.embed_metadata);
        assert!(music.embed_thumbnail);

        let lossless = list.iter().find(|p| p.id == PROFILE_ID_LOSSLESS).unwrap();
        assert_eq!(lossless.output_format, "flac");
        assert_eq!(lossless.audio_bitrate, 0);
        assert!(lossless.embed_metadata);
    }

    #[test]
    fn create_duplicate_reset_and_delete_guarantee_valid_active_profile() {
        let mut s = Settings::default();
        s.ensure_valid_profiles();
        let initial_len = s.download_profiles.len();
        let custom_id = s.create_profile("4K AV1".into(), ProfileMediaType::Video);
        assert_eq!(s.download_profiles.len(), initial_len + 1);

        let dup_id = s.duplicate_profile(&custom_id).unwrap();
        assert_ne!(dup_id, custom_id);
        assert!(!s.profile_by_id(&dup_id).unwrap().built_in);

        s.active_profile_id = custom_id.clone();
        assert!(s.delete_profile(&custom_id));
        assert_ne!(s.active_profile_id, custom_id);
        assert!(s.profile_by_id(&s.active_profile_id).is_some());

        // Built-in reset restores defaults cleanly
        s.profile_by_id_mut(PROFILE_ID_BALANCED)
            .unwrap()
            .max_resolution = 480;
        assert!(s.reset_builtin_profile(PROFILE_ID_BALANCED));
        assert_eq!(
            s.profile_by_id(PROFILE_ID_BALANCED).unwrap().max_resolution,
            1080
        );

        // Cannot delete the final remaining profile
        while s.download_profiles.len() > 1 {
            let id = s.download_profiles.last().unwrap().id.clone();
            assert!(s.delete_profile(&id));
        }
        let last_id = s.download_profiles[0].id.clone();
        assert!(!s.delete_profile(&last_id));
        assert_eq!(s.active_profile_id, last_id);
    }

    #[test]
    fn migrates_legacy_smart_download_settings_once() {
        let mut s = Settings {
            video: "mkv".into(),
            quality: 2160,
            embed_thumbnail: true,
            profiles_migrated: false,
            ..Default::default()
        };
        s.ensure_valid_profiles();
        assert!(s.profiles_migrated);
        assert_eq!(s.active_profile_id, PROFILE_ID_HIGH);
        let active = s.active_profile();
        assert_eq!(active.output_format, "mkv");
        assert_eq!(active.max_resolution, 2160);
        assert!(active.embed_thumbnail);
    }

    #[test]
    fn render_filename_template_sanitizes_and_falls_back() {
        let p = DownloadProfile {
            filename_template: "{uploader} - {title} [{id}]".into(),
            ..Default::default()
        };
        assert_eq!(
            p.render_filename("My/Video:Test", "Channel", "abc123"),
            "Channel - My_Video_Test [abc123]"
        );
        let empty_tpl = DownloadProfile {
            filename_template: "   ".into(),
            ..Default::default()
        };
        assert_eq!(
            empty_tpl.render_filename("Only Title", "Ch", "1"),
            "Only Title"
        );
    }

    #[test]
    fn format_compatibility_disables_invalid_postprocessing() {
        let mut p = DownloadProfile {
            media_type: ProfileMediaType::Audio,
            output_format: "wav".into(),
            audio_bitrate: 320,
            embed_thumbnail: true,
            download_subtitles: true,
            embed_subtitles: true,
            max_resolution: 1080,
            ..Default::default()
        };
        p.sanitize();
        assert_eq!(p.max_resolution, 0);
        assert_eq!(p.audio_bitrate, 0);
        assert!(!p.embed_thumbnail);
        assert!(!p.download_subtitles);
        assert!(!p.embed_subtitles);
    }

    #[test]
    fn resolve_download_destination_enforces_priority_organize_modes_and_no_silent_fallback() {
        let mut prefs = Settings {
            folder: PathBuf::from("/global/dl"),
            organize_by_type: true,
            ..Default::default()
        };
        let mut prof = DownloadProfile {
            id: "p1".into(),
            name: "Custom".into(),
            use_default_folder: true,
            organize_mode: Some(OrganizeMode::InheritGlobal),
            ..Default::default()
        };

        // 1. Default folder + InheritGlobal follows global setting changes.
        let (base, eff) = resolve_download_destination(
            &prefs,
            std::path::Path::new("/fallback"),
            Some(&prof),
            None,
            None,
            crate::MediaKind::Video,
            None,
        )
        .unwrap();
        assert_eq!(base, PathBuf::from("/global/dl"));
        assert_eq!(eff, PathBuf::from("/global/dl/Videos"));

        prefs.folder = PathBuf::from("/global/new");
        prefs.organize_by_type = false;
        let (base2, eff2) = resolve_download_destination(
            &prefs,
            std::path::Path::new("/fallback"),
            Some(&prof),
            None,
            None,
            crate::MediaKind::Video,
            None,
        )
        .unwrap();
        assert_eq!(base2, PathBuf::from("/global/new"));
        assert_eq!(eff2, PathBuf::from("/global/new"));

        // 2. Profile custom folder + Enabled overrides global.
        prof.use_default_folder = false;
        prof.custom_folder = PathBuf::from("/ext/drive");
        prof.set_organize_mode(OrganizeMode::Enabled);
        let (base3, eff3) = resolve_download_destination(
            &prefs,
            std::path::Path::new("/fallback"),
            Some(&prof),
            None,
            None,
            crate::MediaKind::Audio,
            None,
        )
        .unwrap();
        assert_eq!(base3, PathBuf::from("/ext/drive"));
        assert_eq!(eff3, PathBuf::from("/ext/drive/Audio"));

        // 3. Profile Disabled saves directly in custom folder.
        prof.set_organize_mode(OrganizeMode::Disabled);
        let (_, eff4) = resolve_download_destination(
            &prefs,
            std::path::Path::new("/fallback"),
            Some(&prof),
            None,
            None,
            crate::MediaKind::Audio,
            None,
        )
        .unwrap();
        assert_eq!(eff4, PathBuf::from("/ext/drive"));

        // 4. Manual destination beats profile custom folder.
        let (base5, eff5) = resolve_download_destination(
            &prefs,
            std::path::Path::new("/fallback"),
            Some(&prof),
            Some(std::path::Path::new("/manual/dir")),
            Some(true),
            crate::MediaKind::Video,
            Some("My Playlist"),
        )
        .unwrap();
        assert_eq!(base5, PathBuf::from("/manual/dir"));
        assert_eq!(eff5, PathBuf::from("/manual/dir/Playlists/My Playlist"));

        // 5. Empty custom folder errors instead of silently falling back to global.
        prof.custom_folder = PathBuf::new();
        assert_eq!(
            resolve_download_destination(
                &prefs,
                std::path::Path::new("/fallback"),
                Some(&prof),
                None,
                None,
                crate::MediaKind::Video,
                None,
            ),
            Err(DestinationError::EmptyCustomFolder)
        );
    }

    #[test]
    fn migrates_legacy_profile_destination_and_organize_fields_without_overwriting() {
        let mut s = Settings {
            profiles_migrated: true,
            download_profiles: vec![
                DownloadProfile {
                    id: "legacy-on".into(),
                    name: "Legacy On".into(),
                    use_default_folder: true,
                    custom_folder: PathBuf::new(),
                    organize_by_type: true,
                    organize_mode: None,
                    ..Default::default()
                },
                DownloadProfile {
                    id: "legacy-off".into(),
                    name: "Legacy Off".into(),
                    use_default_folder: false,
                    custom_folder: PathBuf::from("/custom/keep"),
                    organize_by_type: false,
                    organize_mode: None,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        s.ensure_valid_profiles();
        assert_eq!(
            s.profile_by_id("legacy-on").unwrap().organize_mode,
            Some(OrganizeMode::InheritGlobal)
        );
        let off = s.profile_by_id("legacy-off").unwrap();
        assert!(!off.use_default_folder);
        assert_eq!(off.custom_folder, PathBuf::from("/custom/keep"));
        assert_eq!(off.organize_mode, Some(OrganizeMode::Disabled));

        // Duplicating copies custom destination and organize mode.
        let copy_id = s.duplicate_profile("legacy-off").unwrap();
        let copy = s.profile_by_id(&copy_id).unwrap();
        assert!(!copy.use_default_folder);
        assert_eq!(copy.custom_folder, PathBuf::from("/custom/keep"));
        assert_eq!(copy.organize_mode, Some(OrganizeMode::Disabled));
    }
}
