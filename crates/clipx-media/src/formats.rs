use serde::{Deserialize, Serialize};

pub const RESOLUTION_OPTIONS: &[&str] = &["original", "2160", "1440", "1080", "720", "480", "360"];
pub const VIDEO_FPS_OPTIONS: &[&str] = &["original", "60", "30", "24", "15", "12"];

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
