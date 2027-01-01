use crate::formats::OutputFormat;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashSet,
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HwBackend {
    Nvenc,
    QuickSync,
    Amf,
    Vaapi,
}

impl HwBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvenc => "NVIDIA NVENC",
            Self::QuickSync => "Intel Quick Sync",
            Self::Amf => "AMD AMF",
            Self::Vaapi => "VA-API",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HwEncoder {
    pub backend: HwBackend,
    pub family: String, // "h264", "hevc", "av1"
    pub ffmpeg_name: String,
    pub validated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FfmpegCapabilities {
    pub available: bool,
    pub ffmpeg_version: String,
    pub encoders: HashSet<String>,
    pub muxers: HashSet<String>,
    pub hw_encoders: Vec<HwEncoder>,
}

impl FfmpegCapabilities {
    pub fn supports_format(&self, fmt: OutputFormat) -> bool {
        if !self.available {
            return false;
        }
        let muxer_ok = self.muxers.contains(fmt.muxer_name()) || self.muxers.contains(fmt.ext());
        if !muxer_ok {
            return false;
        }
        match fmt {
            OutputFormat::Mp3 => self.has_encoder("libmp3lame"),
            OutputFormat::Flac => self.has_encoder("flac"),
            OutputFormat::Wav => self.has_encoder("pcm_s16le"),
            OutputFormat::Aac => self.has_encoder("aac"),
            OutputFormat::Ogg => self.has_encoder("libvorbis") || self.has_encoder("libopus"),
            OutputFormat::Opus => self.has_encoder("libopus"),
            OutputFormat::Webp => self.has_encoder("libwebp"),
            OutputFormat::Gif => self.has_encoder("gif"),
            _ => true,
        }
    }

    pub fn has_encoder(&self, name: &str) -> bool {
        self.encoders.contains(name)
    }

    pub fn best_hw_encoder(&self, family: &str) -> Option<&HwEncoder> {
        let fam = if family == "auto" { "h264" } else { family };
        self.hw_encoders
            .iter()
            .find(|e| e.validated && e.family == fam)
    }

    pub fn any_validated_hw(&self) -> bool {
        self.hw_encoders.iter().any(|e| e.validated)
    }

    pub fn detected_backends_summary(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for b in [
            HwBackend::Nvenc,
            HwBackend::QuickSync,
            HwBackend::Amf,
            HwBackend::Vaapi,
        ] {
            if self
                .hw_encoders
                .iter()
                .any(|e| e.validated && e.backend == b)
            {
                out.push(b.label());
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceMediaInfo {
    pub path: PathBuf,
    pub file_name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: Option<f32>,
    pub video_codec: String,
    pub audio_codec: String,
    pub bitrate_kbps: Option<u32>,
    pub has_video: bool,
    pub has_attached_pic: bool,
    pub has_alpha: bool,
    pub has_audio: bool,
    pub has_subtitles: bool,
    pub subtitle_codecs: Vec<String>,
    pub thumbnail_path: Option<PathBuf>,
}

const KNOWN_HW_ENCODERS: &[(HwBackend, &str, &str)] = &[
    (HwBackend::Nvenc, "h264", "h264_nvenc"),
    (HwBackend::Nvenc, "hevc", "hevc_nvenc"),
    (HwBackend::Nvenc, "av1", "av1_nvenc"),
    (HwBackend::QuickSync, "h264", "h264_qsv"),
    (HwBackend::QuickSync, "hevc", "hevc_qsv"),
    (HwBackend::QuickSync, "av1", "av1_qsv"),
    (HwBackend::Amf, "h264", "h264_amf"),
    (HwBackend::Amf, "hevc", "hevc_amf"),
    (HwBackend::Amf, "av1", "av1_amf"),
    (HwBackend::Vaapi, "h264", "h264_vaapi"),
    (HwBackend::Vaapi, "hevc", "hevc_vaapi"),
    (HwBackend::Vaapi, "av1", "av1_vaapi"),
];

pub fn parse_encoders_list(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(flags) = parts.next() else {
            continue;
        };
        if flags.len() == 6
            && (flags.starts_with('V') || flags.starts_with('A') || flags.starts_with('S'))
            && let Some(name) = parts.next()
        {
            set.insert(name.to_string());
        }
    }
    set
}

pub fn parse_muxers_list(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(flags) = parts.next() else {
            continue;
        };
        // Format lines look like " E mp4 ..." or "DE matroska,webm ..."
        if (flags == "E" || flags == "DE" || flags == "D")
            && flags.contains('E')
            && let Some(names) = parts.next()
        {
            for name in names.split(',') {
                if !name.is_empty() {
                    set.insert(name.to_string());
                }
            }
        }
    }
    set
}

pub async fn validate_hw_encoder(bin_dir: &Path, ffmpeg_override: &Path, encoder: &str) -> bool {
    let mut cmd = clipx_platform::command_with_override(bin_dir, ffmpeg_override, "ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if encoder.ends_with("_vaapi") {
        #[cfg(target_os = "linux")]
        {
            if !Path::new("/dev/dri/renderD128").exists() {
                return false;
            }
            cmd.args([
                "-vaapi_device",
                "/dev/dri/renderD128",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=256x256:d=0.05",
                "-vf",
                "format=nv12,hwupload",
                "-c:v",
                encoder,
                "-frames:v",
                "1",
                "-f",
                "null",
                "-",
            ]);
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = encoder;
            return false;
        }
    } else {
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=256x256:d=0.05",
            "-c:v",
            encoder,
            "-frames:v",
            "1",
            "-f",
            "null",
            "-",
        ]);
    }
    let res = tokio::time::timeout(Duration::from_secs(4), cmd.output()).await;
    matches!(res, Ok(Ok(out)) if out.status.success())
}

/// Probes the bundled/installed FFmpeg binary for version, encoders, muxers, and
/// validates which hardware encoders actually work on this machine.
pub async fn detect_capabilities(bin_dir: &Path, ffmpeg_override: &Path) -> FfmpegCapabilities {
    let mut caps = FfmpegCapabilities::default();
    let ver_out = {
        let mut c = clipx_platform::command_with_override(bin_dir, ffmpeg_override, "ffmpeg");
        c.arg("-version");
        tokio::time::timeout(Duration::from_secs(5), c.output()).await
    };
    let Ok(Ok(ver)) = ver_out else {
        return caps;
    };
    if !ver.status.success() {
        return caps;
    }
    caps.available = true;
    caps.ffmpeg_version = String::from_utf8_lossy(&ver.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();

    if let Ok(Ok(enc)) = {
        let mut c = clipx_platform::command_with_override(bin_dir, ffmpeg_override, "ffmpeg");
        c.args(["-hide_banner", "-encoders"]);
        tokio::time::timeout(Duration::from_secs(5), c.output()).await
    } {
        caps.encoders = parse_encoders_list(&String::from_utf8_lossy(&enc.stdout));
    }

    if let Ok(Ok(fmt)) = {
        let mut c = clipx_platform::command_with_override(bin_dir, ffmpeg_override, "ffmpeg");
        c.args(["-hide_banner", "-formats"]);
        tokio::time::timeout(Duration::from_secs(5), c.output()).await
    } {
        caps.muxers = parse_muxers_list(&String::from_utf8_lossy(&fmt.stdout));
    }

    for &(backend, family, name) in KNOWN_HW_ENCODERS {
        if caps.encoders.contains(name) {
            let validated = validate_hw_encoder(bin_dir, ffmpeg_override, name).await;
            caps.hw_encoders.push(HwEncoder {
                backend,
                family: family.into(),
                ffmpeg_name: name.into(),
                validated,
            });
        }
    }

    caps
}

pub fn parse_ffprobe_source(root: &Value, path: &Path) -> SourceMediaInfo {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mut info = SourceMediaInfo {
        path: path.to_path_buf(),
        file_name,
        ext,
        ..Default::default()
    };

    if let Some(streams) = root["streams"].as_array() {
        for s in streams {
            match s["codec_type"].as_str() {
                Some("video") => {
                    if s["disposition"]["attached_pic"].as_i64() == Some(1) {
                        info.has_attached_pic = true;
                        continue;
                    }
                    if !info.has_video {
                        info.has_video = true;
                        let pix_fmt = s["pix_fmt"]
                            .as_str()
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        info.has_alpha = matches!(
                            pix_fmt.as_str(),
                            "rgba" | "bgra" | "argb" | "abgr" | "pal8" | "ya8" | "ya16le"
                        ) || pix_fmt.starts_with("yuva")
                            || pix_fmt.starts_with("rgba")
                            || pix_fmt.starts_with("gbrap");
                        info.video_codec = s["codec_name"]
                            .as_str()
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        info.width = s["width"].as_u64().unwrap_or(0) as u32;
                        info.height = s["height"].as_u64().unwrap_or(0) as u32;
                        if let Some(rate) = s["avg_frame_rate"]
                            .as_str()
                            .or_else(|| s["r_frame_rate"].as_str())
                            && let Some((num, den)) = rate.split_once('/')
                            && let (Ok(n), Ok(d)) = (num.parse::<f32>(), den.parse::<f32>())
                            && d > 0.0
                            && n > 0.0
                        {
                            let fps = n / d;
                            if (1.0..=240.0).contains(&fps) {
                                info.fps = Some((fps * 10.0).round() / 10.0);
                            }
                        }
                    }
                }
                Some("audio") => {
                    if !info.has_audio {
                        info.has_audio = true;
                        info.audio_codec = s["codec_name"]
                            .as_str()
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                    }
                }
                Some("subtitle") => {
                    info.has_subtitles = true;
                    if let Some(sc) = s["codec_name"].as_str()
                        && !sc.is_empty()
                    {
                        info.subtitle_codecs.push(sc.to_ascii_lowercase());
                    }
                }
                _ => {}
            }
        }
    }

    let fmt = &root["format"];
    if let Some(sz) = fmt["size"].as_str().and_then(|s| s.parse::<u64>().ok()) {
        info.size_bytes = sz;
    } else if let Ok(meta) = std::fs::metadata(path) {
        info.size_bytes = meta.len();
    }
    if let Some(dur) = fmt["duration"].as_str().and_then(|s| s.parse::<f64>().ok())
        && dur > 0.0
    {
        info.duration_secs = dur;
    }
    if let Some(br) = fmt["bit_rate"].as_str().and_then(|s| s.parse::<u64>().ok())
        && br > 0
    {
        info.bitrate_kbps = Some((br / 1000) as u32);
    }

    info
}

pub async fn probe_media(
    bin_dir: &Path,
    ffprobe_override: &Path,
    path: &Path,
) -> Result<SourceMediaInfo> {
    if !path.is_file() {
        anyhow::bail!("File not found: {}", path.display());
    }
    let mut cmd = clipx_platform::command_with_override(bin_dir, ffprobe_override, "ffprobe");
    cmd.args([
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        "--",
    ])
    .arg(path);
    let out = tokio::time::timeout(Duration::from_secs(15), cmd.output())
        .await
        .context("FFprobe timed out")?
        .context("Failed to execute FFprobe")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("FFprobe failed: {}", stderr.trim());
    }
    let root: Value = serde_json::from_slice(&out.stdout).context("Invalid FFprobe JSON output")?;
    Ok(parse_ffprobe_source(&root, path))
}

async fn run_thumbnail_cmd(
    bin_dir: &Path,
    ffmpeg_override: &Path,
    source_path: &Path,
    out_path: &Path,
    seek_secs: Option<f64>,
    attached_pic: bool,
) -> Option<u64> {
    let mut cmd = clipx_platform::command_with_override(bin_dir, ffmpeg_override, "ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-threads", "1"]);
    if let Some(ss) = seek_secs
        && ss > 0.0
    {
        cmd.args(["-ss", &format!("{ss:.2}")]);
    }
    cmd.arg("-i").arg(source_path);
    if attached_pic {
        cmd.args(["-an", "-map", "0:v:0"]);
    }
    cmd.args([
        "-frames:v",
        "1",
        "-vf",
        "scale=320:-2",
        "-q:v",
        "4",
        "-update",
        "1",
    ])
    .arg(out_path);
    let res = tokio::time::timeout(Duration::from_secs(10), cmd.output()).await;
    if matches!(res, Ok(Ok(out)) if out.status.success())
        && let Ok(meta) = tokio::fs::metadata(out_path).await
        && meta.len() > 0
    {
        return Some(meta.len());
    }
    let _ = tokio::fs::remove_file(out_path).await;
    None
}

pub async fn extract_thumbnail(
    bin_dir: &Path,
    ffmpeg_override: &Path,
    source: &SourceMediaInfo,
    cache_dir: &Path,
) -> Option<PathBuf> {
    if !source.has_video && !source.has_attached_pic {
        return None;
    }
    let _ = tokio::fs::create_dir_all(cache_dir).await;
    let mut hasher = DefaultHasher::new();
    source.path.hash(&mut hasher);
    source.size_bytes.hash(&mut hasher);
    if let Ok(mtime) = std::fs::metadata(&source.path).and_then(|m| m.modified())
        && let Ok(d) = mtime.duration_since(std::time::UNIX_EPOCH)
    {
        d.as_secs().hash(&mut hasher);
    }
    // Include "v2" salt so older tiny/dark cached frames regenerate once with the new heuristics.
    "v2".hash(&mut hasher);
    let out_path = cache_dir.join(format!("{:016x}.jpg", hasher.finish()));
    if let Ok(meta) = tokio::fs::metadata(&out_path).await
        && meta.is_file()
        && meta.len() > 0
    {
        return Some(out_path);
    }
    // Unique temp file avoids half-written cache hits under concurrent extraction.
    let tmp_path = cache_dir.join(format!(".tmp-{:016x}.jpg", hasher.finish()));

    if !source.has_video && source.has_attached_pic {
        if run_thumbnail_cmd(
            bin_dir,
            ffmpeg_override,
            &source.path,
            &tmp_path,
            None,
            true,
        )
        .await
        .is_some()
        {
            let _ = tokio::fs::rename(&tmp_path, &out_path).await;
            return out_path.is_file().then_some(out_path);
        }
        return None;
    }

    let candidates: Vec<f64> = if source.duration_secs > 4.0 {
        vec![
            (source.duration_secs * 0.15).clamp(1.0, 30.0),
            (source.duration_secs * 0.35).clamp(1.5, 90.0),
            0.0,
        ]
    } else if source.duration_secs > 1.0 {
        vec![(source.duration_secs * 0.25).min(2.0), 0.0]
    } else {
        vec![0.0]
    };

    let mut best_len = 0u64;
    let best_tmp = cache_dir.join(format!(".best-{:016x}.jpg", hasher.finish()));
    for (idx, ss) in candidates.iter().copied().enumerate() {
        if let Some(len) = run_thumbnail_cmd(
            bin_dir,
            ffmpeg_override,
            &source.path,
            &tmp_path,
            Some(ss),
            false,
        )
        .await
        {
            if len >= 2048 || idx == candidates.len() - 1 && best_len == 0 {
                let _ = tokio::fs::remove_file(&best_tmp).await;
                let _ = tokio::fs::rename(&tmp_path, &out_path).await;
                return out_path.is_file().then_some(out_path);
            }
            if len > best_len {
                best_len = len;
                let _ = tokio::fs::rename(&tmp_path, &best_tmp).await;
            } else {
                let _ = tokio::fs::remove_file(&tmp_path).await;
            }
        }
    }
    if best_len > 0 && best_tmp.is_file() {
        let _ = tokio::fs::rename(&best_tmp, &out_path).await;
        return out_path.is_file().then_some(out_path);
    }
    let _ = tokio::fs::remove_file(&best_tmp).await;
    let _ = tokio::fs::remove_file(&tmp_path).await;
    None
}
