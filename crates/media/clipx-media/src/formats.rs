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

/// Local file extensions ClipX accepts as **video** input (Converter, Compressor, and any
/// other local media import). Single source of truth: never duplicate this list in callers.
pub const SUPPORTED_VIDEO_INPUT_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "flv", "f4v", "wmv", "asf", "mpg", "mpeg", "m2v",
    "ts", "mts", "m2ts", "3gp", "3g2", "ogv", "vob", "mxf",
];

/// Local file extensions ClipX accepts as **audio** input.
pub const SUPPORTED_AUDIO_INPUT_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "flac", "aac", "m4a", "m4b", "ogg", "oga", "opus", "wma", "aiff", "aif", "alac",
    "ape", "wv", "mka", "ac3", "eac3", "dts", "amr", "caf", "mp2",
];

/// Why a local file was refused by [`check_media_input`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaInputRejection {
    /// A still or animated image (SVG, PNG, JPEG, WebP, GIF, BMP, ICO, TIFF, AVIF, ...).
    Image,
    /// Any other extension (or none) that is not a supported video/audio format.
    Unsupported,
}

const IMAGE_EXTENSIONS: &[&str] = &[
    "svg", "svgz", "png", "apng", "jpg", "jpeg", "jpe", "jfif", "pjpeg", "pjp", "webp", "gif",
    "bmp", "dib", "ico", "cur", "tif", "tiff", "avif", "heic", "heif", "jxl", "psd", "tga", "xcf",
    "raw", "dng", "cr2", "nef", "arw",
];

impl MediaInputRejection {
    /// Localized, user-facing message explaining why `path` was refused.
    pub fn message(self, path: &std::path::Path) -> String {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let key = match self {
            Self::Image => "media-input-rejected-image",
            Self::Unsupported => "media-input-rejected-unsupported",
        };
        clipx_core::i18n::t_args(key, &[("file", name.into())])
    }
}

/// Localized notice for the files refused by one intake action, or `None` if all were accepted.
pub fn media_input_rejection_notice(rejected: &[std::path::PathBuf]) -> Option<String> {
    match rejected {
        [] => None,
        [one] => Some(
            check_media_input(one)
                .err()
                .unwrap_or(MediaInputRejection::Unsupported)
                .message(one),
        ),
        many => Some(clipx_core::i18n::t_args(
            "media-input-rejected-many",
            &[("count", many.len().into())],
        )),
    }
}

fn lower_ext(path: &std::path::Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
}

/// Validates that `path` names a supported local video or audio file, purely by extension
/// (no I/O). Used by every user-facing local media intake: file pickers, drag-and-drop, and
/// "send to Converter/Compressor". Internal asset loading (thumbnails, covers, icons, logos)
/// never goes through this check.
pub fn check_media_input(path: &std::path::Path) -> Result<MediaCategory, MediaInputRejection> {
    let Some(ext) = lower_ext(path) else {
        return Err(MediaInputRejection::Unsupported);
    };
    if SUPPORTED_VIDEO_INPUT_EXTENSIONS.contains(&ext.as_str()) {
        Ok(MediaCategory::Video)
    } else if SUPPORTED_AUDIO_INPUT_EXTENSIONS.contains(&ext.as_str()) {
        Ok(MediaCategory::Audio)
    } else if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        Err(MediaInputRejection::Image)
    } else {
        Err(MediaInputRejection::Unsupported)
    }
}

pub fn is_supported_media_input(path: &std::path::Path) -> bool {
    check_media_input(path).is_ok()
}

/// Splits candidate paths into accepted media inputs and rejected files, preserving order.
pub fn partition_media_inputs(
    paths: impl IntoIterator<Item = std::path::PathBuf>,
) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    paths.into_iter().partition(|p| is_supported_media_input(p))
}

#[cfg(test)]
mod media_input_tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn accepts_supported_video_and_audio_case_insensitively() {
        for f in ["a.mp4", "b.MKV", "c.WebM", "d.mov", "e.ts", "dir.v2/f.m4v"] {
            assert_eq!(
                check_media_input(Path::new(f)),
                Ok(MediaCategory::Video),
                "{f}"
            );
        }
        for f in ["a.mp3", "b.FLAC", "c.m4a", "d.opus", "e.Wav", "f.ogg"] {
            assert_eq!(
                check_media_input(Path::new(f)),
                Ok(MediaCategory::Audio),
                "{f}"
            );
        }
    }

    #[test]
    fn rejects_every_image_format_including_animated_ones() {
        for f in [
            "logo.svg", "a.png", "b.jpg", "c.JPEG", "d.webp", "e.gif", "f.bmp", "g.ico", "h.tif",
            "i.TIFF", "j.avif",
        ] {
            assert_eq!(
                check_media_input(Path::new(f)),
                Err(MediaInputRejection::Image),
                "{f}"
            );
        }
    }

    #[test]
    fn rejects_unknown_or_missing_extensions() {
        for f in ["notes.txt", "archive.zip", "noext", ".mp4", "trailing."] {
            assert_eq!(
                check_media_input(Path::new(f)),
                Err(MediaInputRejection::Unsupported),
                "{f}"
            );
        }
    }

    #[test]
    fn partition_keeps_order_and_separates_rejected_files() {
        let (ok, bad) = partition_media_inputs(vec![
            PathBuf::from("/m/clip.mp4"),
            PathBuf::from("/m/cover.png"),
            PathBuf::from("/m/song.mp3"),
            PathBuf::from("/m/icon.svg"),
        ]);
        assert_eq!(
            ok,
            vec![PathBuf::from("/m/clip.mp4"), PathBuf::from("/m/song.mp3")]
        );
        assert_eq!(
            bad,
            vec![PathBuf::from("/m/cover.png"), PathBuf::from("/m/icon.svg")]
        );
    }

    #[test]
    fn rejection_notice_names_single_file_and_counts_many() {
        assert_eq!(media_input_rejection_notice(&[]), None);
        let one = media_input_rejection_notice(&[PathBuf::from("/x/cover.png")]).unwrap();
        assert!(one.contains("cover.png"), "{one}");
        let many = media_input_rejection_notice(&[
            PathBuf::from("/x/a.png"),
            PathBuf::from("/x/b.txt"),
            PathBuf::from("/x/c.svg"),
        ])
        .unwrap();
        assert!(many.contains('3'), "{many}");
    }

    #[test]
    fn output_formats_and_input_lists_stay_consistent() {
        for f in OutputFormat::VIDEO.iter().chain(OutputFormat::AUDIO.iter()) {
            assert!(
                is_supported_media_input(Path::new(&format!("x.{}", f.ext()))),
                "{f:?} output must be re-importable"
            );
        }
        for ext in SUPPORTED_VIDEO_INPUT_EXTENSIONS
            .iter()
            .chain(SUPPORTED_AUDIO_INPUT_EXTENSIONS)
        {
            assert!(
                !IMAGE_EXTENSIONS.contains(ext),
                "{ext} listed as both media and image"
            );
        }
    }
}
