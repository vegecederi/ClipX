use clipx_core::AccelMode;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const RESOLUTION_OPTIONS: &[&str] = &["original", "2160", "1440", "1080", "720", "480", "360"];
pub const VIDEO_FPS_OPTIONS: &[&str] = &["original", "60", "30", "24", "15", "12"];
pub const VIDEO_BITRATE_OPTIONS: &[&str] = &["original", "16M", "8M", "4M", "2M", "1M"];
pub const AUDIO_BITRATE_OPTIONS: &[&str] =
    &["original", "320k", "256k", "192k", "128k", "96k", "64k"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaCategory {
    Video,
    Audio,
    AnimatedImage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OutputFormat {
    #[default]
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Mp3,
    Wav,
    Flac,
    Aac,
    Ogg,
    Opus,
    Gif,
    Webp,
}

impl OutputFormat {
    pub const ALL: [Self; 13] = [
        Self::Mp4,
        Self::Mkv,
        Self::Webm,
        Self::Mov,
        Self::Avi,
        Self::Mp3,
        Self::Wav,
        Self::Flac,
        Self::Aac,
        Self::Ogg,
        Self::Opus,
        Self::Gif,
        Self::Webp,
    ];

    pub const VIDEO: [Self; 5] = [Self::Mp4, Self::Mkv, Self::Webm, Self::Mov, Self::Avi];
    pub const AUDIO: [Self; 6] = [
        Self::Mp3,
        Self::Wav,
        Self::Flac,
        Self::Aac,
        Self::Ogg,
        Self::Opus,
    ];
    pub const ANIMATED: [Self; 2] = [Self::Gif, Self::Webp];

    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Mov => "mov",
            Self::Avi => "avi",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aac => "m4a",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Webm => "WebM",
            Self::Mov => "MOV",
            Self::Avi => "AVI",
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Aac => "AAC (M4A)",
            Self::Ogg => "OGG",
            Self::Opus => "Opus",
            Self::Gif => "GIF",
            Self::Webp => "WebP",
        }
    }

    pub fn from_ext(ext: &str) -> Option<Self> {
        match ext
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str()
        {
            "mp4" | "m4v" => Some(Self::Mp4),
            "mkv" => Some(Self::Mkv),
            "webm" => Some(Self::Webm),
            "mov" => Some(Self::Mov),
            "avi" => Some(Self::Avi),
            "mp3" => Some(Self::Mp3),
            "wav" => Some(Self::Wav),
            "flac" => Some(Self::Flac),
            "aac" | "m4a" => Some(Self::Aac),
            "ogg" | "oga" => Some(Self::Ogg),
            "opus" => Some(Self::Opus),
            "gif" => Some(Self::Gif),
            "webp" => Some(Self::Webp),
            _ => None,
        }
    }

    pub fn category(self) -> MediaCategory {
        match self {
            Self::Mp4 | Self::Mkv | Self::Webm | Self::Mov | Self::Avi => MediaCategory::Video,
            Self::Mp3 | Self::Wav | Self::Flac | Self::Aac | Self::Ogg | Self::Opus => {
                MediaCategory::Audio
            }
            Self::Gif | Self::Webp => MediaCategory::AnimatedImage,
        }
    }

    pub fn supports_video(self) -> bool {
        matches!(
            self.category(),
            MediaCategory::Video | MediaCategory::AnimatedImage
        )
    }

    pub fn supports_audio(self) -> bool {
        matches!(self.category(), MediaCategory::Video | MediaCategory::Audio)
    }

    pub fn supports_subtitles(self) -> bool {
        matches!(self, Self::Mp4 | Self::Mkv | Self::Mov | Self::Webm)
    }

    pub fn supports_metadata(self) -> bool {
        !matches!(self, Self::Gif)
    }

    pub fn supports_remux(self) -> bool {
        matches!(self.category(), MediaCategory::Video)
    }

    /// FFmpeg muxer short name used to probe availability in `ffmpeg -formats`.
    pub fn muxer_name(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "matroska",
            Self::Webm => "webm",
            Self::Mov => "mov",
            Self::Avi => "avi",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aac => "ipod",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    /// Logical video codec choices supported by this container.
    pub fn video_codecs(self) -> &'static [&'static str] {
        match self {
            Self::Mp4 | Self::Mov => &["auto", "h264", "hevc", "av1"],
            Self::Mkv => &["auto", "h264", "hevc", "vp9", "av1"],
            Self::Webm => &["auto", "vp9", "av1"],
            Self::Avi => &["auto", "mpeg4", "h264"],
            Self::Webp => &["libwebp"],
            Self::Gif => &["gif"],
            _ => &[],
        }
    }

    /// Logical audio codec choices supported by this container.
    pub fn audio_codecs(self) -> &'static [&'static str] {
        match self {
            Self::Mp4 | Self::Mov => &["auto", "aac", "mp3", "opus"],
            Self::Mkv => &["auto", "aac", "opus", "flac", "mp3", "vorbis"],
            Self::Webm => &["auto", "opus", "vorbis"],
            Self::Avi => &["auto", "mp3", "aac"],
            Self::Mp3 => &["mp3"],
            Self::Wav => &["pcm_s16le"],
            Self::Flac => &["flac"],
            Self::Aac => &["aac"],
            Self::Ogg => &["vorbis", "opus"],
            Self::Opus => &["opus"],
            Self::Gif | Self::Webp => &[],
        }
    }

    pub fn default_video_codec(self) -> &'static str {
        self.video_codecs().first().copied().unwrap_or("")
    }

    pub fn default_audio_codec(self) -> &'static str {
        self.audio_codecs().first().copied().unwrap_or("")
    }

    pub fn supports_crf(self) -> bool {
        matches!(
            self.category(),
            MediaCategory::Video | MediaCategory::AnimatedImage
        ) && !matches!(self, Self::Gif)
    }

    pub fn is_video_codec_remux_compatible(self, source_vcodec: &str) -> bool {
        let vc = source_vcodec.to_ascii_lowercase();
        if vc.is_empty() {
            return true;
        }
        match self {
            Self::Mp4 | Self::Mov => {
                matches!(
                    vc.as_str(),
                    "h264" | "avc1" | "hevc" | "h265" | "av1" | "mpeg4"
                )
            }
            Self::Mkv => true,
            Self::Webm => matches!(vc.as_str(), "vp8" | "vp9" | "av1"),
            Self::Avi => matches!(vc.as_str(), "mpeg4" | "msmpeg4v3" | "h264" | "mjpeg"),
            _ => false,
        }
    }

    pub fn is_audio_codec_remux_compatible(self, source_acodec: &str) -> bool {
        let ac = source_acodec.to_ascii_lowercase();
        if ac.is_empty() {
            return true;
        }
        match self {
            Self::Mp4 | Self::Mov => matches!(ac.as_str(), "aac" | "mp3" | "alac" | "ac3" | "opus"),
            Self::Mkv => true,
            Self::Webm => matches!(ac.as_str(), "opus" | "vorbis"),
            Self::Avi => matches!(ac.as_str(), "mp3" | "pcm_s16le" | "ac3"),
            Self::Mp3 => ac == "mp3",
            Self::Wav => ac.starts_with("pcm_"),
            Self::Flac => ac == "flac",
            Self::Aac => ac == "aac",
            Self::Ogg => matches!(ac.as_str(), "vorbis" | "opus"),
            Self::Opus => ac == "opus",
            _ => false,
        }
    }
}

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
