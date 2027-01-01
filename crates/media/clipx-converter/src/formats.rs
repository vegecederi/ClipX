use clipx_core::AccelMode;
pub use clipx_media::formats::{
    MediaCategory, OutputFormat, RESOLUTION_OPTIONS, VIDEO_FPS_OPTIONS,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const VIDEO_BITRATE_OPTIONS: &[&str] = &["original", "16M", "8M", "4M", "2M", "1M"];
pub const AUDIO_BITRATE_OPTIONS: &[&str] =
    &["original", "320k", "256k", "192k", "128k", "96k", "64k"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConversionConfig {
    pub output_format: OutputFormat,
    pub resolution: String,
    pub fps: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub video_bitrate: String,
    pub audio_bitrate: String,
    pub quality_crf: Option<u32>,
    pub preserve_metadata: bool,
    pub preserve_subtitles: bool,
    pub extract_audio: bool,
    pub remux_only: bool,
    pub accel_mode: AccelMode,
    pub output_dir: PathBuf,
}

impl Default for ConversionConfig {
    fn default() -> Self {
        Self {
            output_format: OutputFormat::Mp4,
            resolution: "original".into(),
            fps: "original".into(),
            video_codec: "auto".into(),
            audio_codec: "auto".into(),
            video_bitrate: "original".into(),
            audio_bitrate: "original".into(),
            quality_crf: Some(23),
            preserve_metadata: true,
            preserve_subtitles: true,
            extract_audio: false,
            remux_only: false,
            accel_mode: AccelMode::Auto,
            output_dir: PathBuf::new(),
        }
    }
}

impl ConversionConfig {
    /// Normalizes options whenever the user switches output format so incompatible
    /// values are never left dangling.
    pub fn sanitize_for_format(&mut self, fmt: OutputFormat) {
        self.output_format = fmt;
        match fmt.category() {
            MediaCategory::Audio => {
                self.extract_audio = true;
                self.remux_only = false;
                self.resolution = "original".into();
                self.fps = "original".into();
                self.video_codec.clear();
                self.video_bitrate = "original".into();
                self.preserve_subtitles = false;
                self.quality_crf = None;
            }
            MediaCategory::AnimatedImage => {
                self.extract_audio = false;
                self.remux_only = false;
                self.audio_codec.clear();
                self.audio_bitrate = "original".into();
                self.preserve_subtitles = false;
                if fmt == OutputFormat::Gif {
                    self.quality_crf = None;
                    if self.fps == "original" {
                        self.fps = "15".into();
                    }
                    if self.resolution == "original" {
                        self.resolution = "480".into();
                    }
                } else if self.quality_crf.is_none() {
                    self.quality_crf = Some(75);
                }
            }
            MediaCategory::Video => {
                self.extract_audio = false;
                if !fmt.supports_subtitles() {
                    self.preserve_subtitles = false;
                }
                if self.quality_crf.is_none() {
                    self.quality_crf = Some(23);
                }
            }
        }
        let vcodecs = fmt.video_codecs();
        if !vcodecs.is_empty() && !vcodecs.contains(&self.video_codec.as_str()) {
            self.video_codec = vcodecs[0].into();
        }
        let acodecs = fmt.audio_codecs();
        if !acodecs.is_empty() && !acodecs.contains(&self.audio_codec.as_str()) {
            self.audio_codec = acodecs[0].into();
        }
    }
}
