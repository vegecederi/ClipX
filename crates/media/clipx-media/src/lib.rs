pub mod ffmpeg;
pub mod formats;
pub mod probe;

pub use ffmpeg::{ProgressUpdate, finalize_temp_file, finalize_unique, parse_ffmpeg_progress_line};
pub use formats::{
    MediaCategory, MediaInputRejection, OutputFormat, RESOLUTION_OPTIONS,
    SUPPORTED_AUDIO_INPUT_EXTENSIONS, SUPPORTED_VIDEO_INPUT_EXTENSIONS, VIDEO_FPS_OPTIONS,
    check_media_input, is_supported_media_input, media_input_rejection_notice,
    partition_media_inputs,
};
pub use probe::{
    FfmpegCapabilities, HwBackend, HwEncoder, SourceMediaInfo, detect_capabilities,
    extract_thumbnail, probe_media, validate_hw_encoder,
};

use clipx_core::{
    Format, Job, JobMeta, Media, PlaylistEntry, Progress, Settings, filename, valid_proxy,
};
use serde_json::Value;
fn field(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().into()
}
fn codec_name(v: &Value, k: &str) -> String {
    let raw = field(v, k);
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        String::new()
    } else {
        raw.split('.').next().unwrap_or(&raw).to_ascii_lowercase()
    }
}
fn extract_thumb(v: &Value) -> String {
    let direct = field(v, "thumbnail");
    if !direct.is_empty() {
        return direct;
    }
    if let Some(arr) = v["thumbnails"].as_array() {
        // Prefer a compact-to-medium HTTP(S) thumbnail when available, otherwise last valid URL.
        let mut best: Option<String> = None;
        for item in arr {
            let u = field(item, "url");
            if u.starts_with("http://") || u.starts_with("https://") {
                best = Some(u);
                if let Some(w) = item["width"].as_u64()
                    && (240..=480).contains(&w)
                {
                    return best.unwrap();
                }
            }
        }
        if let Some(u) = best {
            return u;
        }
    }
    String::new()
}

fn is_entry_unavailable(entry: &Value) -> bool {
    if entry.is_null() {
        return true;
    }
    let title = field(entry, "title").to_ascii_lowercase();
    if matches!(
        title.as_str(),
        "[private video]" | "[deleted video]" | "[unavailable video]" | "[video unavailable]"
    ) {
        return true;
    }
    let avail = field(entry, "availability").to_ascii_lowercase();
    matches!(
        avail.as_str(),
        "private" | "needs_auth" | "subscriber_only" | "premium_only"
    )
}

fn parse_entries(root: &Value) -> Vec<PlaylistEntry> {
    let Some(arr) = root["entries"].as_array() else {
        return Vec::new();
    };
    let mut entries = Vec::with_capacity(arr.len());
    for (i, entry) in arr.iter().enumerate() {
        let index = entry["playlist_index"]
            .as_u64()
            .filter(|&n| n > 0)
            .map(|n| n as usize)
            .unwrap_or(i + 1);
        let unavailable = is_entry_unavailable(entry);
        let title = if entry.is_null() {
            String::new()
        } else {
            field(entry, "title")
        };
        let id = if entry.is_null() {
            String::new()
        } else {
            field(entry, "id")
        };
        let e_url = if entry.is_null() {
            String::new()
        } else {
            let wu = field(entry, "webpage_url");
            if wu.is_empty() {
                field(entry, "url")
            } else {
                wu
            }
        };
        let thumb = if entry.is_null() || unavailable {
            String::new()
        } else {
            extract_thumb(entry)
        };
        let duration = if entry.is_null() {
            0
        } else {
            entry["duration"].as_f64().unwrap_or_default() as u64
        };
        entries.push(PlaylistEntry {
            index,
            id,
            title: if title.is_empty() {
                if unavailable {
                    "[Unavailable video]".into()
                } else {
                    format!("Item {index}")
                }
            } else {
                title
            },
            url: e_url,
            duration,
            thumb,
            unavailable,
        });
    }
    entries
}

/// Merges a full `--flat-playlist` JSON response with an optional detailed single-item probe
/// so the playlist selector shows every entry (order, duration, thumbnail, availability)
/// while format/subtitle options come from the real probed video streams.
pub fn parse_playlist(flat: &Value, probe: Option<&Value>, url: String) -> Media {
    let entries = parse_entries(flat);
    let mut media = match probe {
        Some(p) => {
            let mut m = parse(p, url.clone());
            m.playlist = true;
            m
        }
        None => parse(flat, url.clone()),
    };
    media.playlist = true;
    media.url = url;
    let flat_title = field(flat, "title");
    if !flat_title.is_empty() {
        media.title = flat_title;
    }
    let flat_uploader = field(flat, "uploader");
    if media.author.is_empty() {
        media.author = if flat_uploader.is_empty() {
            field(flat, "channel")
        } else {
            flat_uploader
        };
    }
    if media.site.is_empty() {
        media.site = field(flat, "extractor");
    }
    if media.thumb.is_empty() {
        let top = extract_thumb(flat);
        if !top.is_empty() {
            media.thumb = top;
        } else if let Some(first) = entries.iter().find(|e| !e.thumb.is_empty()) {
            media.thumb = first.thumb.clone();
        }
    }
    media.entries = entries;
    media
}

pub fn parse(root: &Value, url: String) -> Media {
    let playlist = root["entries"].is_array();
    let m = if playlist {
        root["entries"]
            .as_array()
            .and_then(|a| a.iter().find(|e| !e.is_null()))
            .unwrap_or(root)
    } else {
        root
    };
    let mut media = Media {
        url,
        playlist,
        title: field(root, "title"),
        site: field(root, "extractor"),
        author: field(m, "uploader"),
        duration: m["duration"].as_f64().unwrap_or_default() as u64,
        thumb: extract_thumb(m),
        ..Default::default()
    };
    if playlist {
        media.entries = parse_entries(root);
    }
    if media.author.is_empty() {
        media.author = field(m, "channel")
    }
    if media.title.is_empty() {
        media.title = field(m, "title")
    }
    for k in ["subtitles", "automatic_captions"] {
        if let Some(map) = m[k].as_object() {
            media.subs.extend(
                map.keys()
                    .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
                    .cloned(),
            )
        }
    }
    media.subs.sort();
    media.subs.dedup();
    let formats = m["formats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(std::slice::from_ref(m));
    let separate = formats
        .iter()
        .any(|f| f["vcodec"] == "none" && f["acodec"] != "none");
    for f in formats.iter().rev() {
        let ext = field(f, "ext");
        let id = field(f, "format_id");
        if ext.is_empty()
            || f["has_drm"] == true
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        {
            continue;
        }
        let video = f["vcodec"] != "none"
            && !["mp3", "m4a", "ogg", "wav", "flac", "opus", "aac"].contains(&ext.as_str());
        let sound = f["acodec"] != "none";
        let raw_h = f["height"].as_u64().unwrap_or_default() as u32;
        let raw_w = f["width"].as_u64().unwrap_or_default() as u32;
        // For vertical videos (e.g. 1080x1920 Shorts/Reels), nominal resolution is the short side.
        let height = if raw_w > 0 && raw_h > 0 {
            raw_w.min(raw_h)
        } else {
            raw_h
        };
        for audio in [false, true] {
            if (audio && (!sound || (video && separate))) || (!audio && !video) {
                continue;
            }
            let merge = !audio && !sound && separate;
            let mut selector = if id.is_empty() {
                "best".into()
            } else {
                id.clone()
            };
            if playlist {
                selector = if audio {
                    "ba/b".into()
                } else if height == 0 {
                    "bv*+ba/b".into()
                } else {
                    format!("bv*[height<={height}]+ba/b[height<={height}]")
                };
            } else if merge {
                selector.push_str("+ba")
            }
            let rate = f["abr"].as_f64();
            let quality = if audio {
                rate.map(|a| format!("{a:.0} kbps"))
                    .unwrap_or_else(|| "Source audio".into())
            } else if height > 0 {
                format!("{height}p")
            } else {
                "Original".into()
            };
            if media
                .formats
                .iter()
                .any(|a| a.audio == audio && a.ext == ext && a.quality == quality)
            {
                continue;
            }
            let bytes = if merge || playlist || (audio && video) {
                None
            } else {
                f["filesize"]
                    .as_u64()
                    .or_else(|| f["filesize_approx"].as_u64())
            };
            let vcodec = if audio {
                String::new()
            } else {
                codec_name(f, "vcodec")
            };
            let acodec = codec_name(f, "acodec");
            let fps = if audio {
                None
            } else {
                f["fps"].as_f64().filter(|&v| v > 0.0).map(|v| v as f32)
            };
            let bitrate_kbps = f["abr"]
                .as_f64()
                .filter(|_| audio)
                .or_else(|| f["tbr"].as_f64())
                .filter(|&v| v > 0.0)
                .map(|v| v.round() as u32);
            media.formats.push(Format {
                selector,
                ext: ext.clone(),
                height,
                quality,
                audio,
                bytes,
                merge,
                vcodec,
                acodec,
                fps,
                bitrate_kbps,
            });
        }
    }
    media
}
pub fn output_options(f: &Format) -> Vec<String> {
    if f.audio {
        ["mp3", "m4a", "opus", "flac", "wav", "best"]
            .map(String::from)
            .to_vec()
    } else {
        let mut v = vec![f.ext.clone()];
        if f.ext != "mkv" {
            v.push("mkv".into())
        }
        v
    }
}

pub fn choose_format(media: &Media, prefs: &Settings, audio: bool) -> Option<usize> {
    let cap = prefs.quality;
    media
        .formats
        .iter()
        .enumerate()
        .filter(|(_, f)| f.audio == audio)
        .max_by_key(|(i, f)| {
            (
                cap == 0 || f.height <= cap,
                if cap > 0 && f.height > cap {
                    u32::MAX - f.height
                } else {
                    f.height
                },
                f.ext == prefs.video,
                std::cmp::Reverse(*i),
            )
        })
        .map(|(i, _)| i)
}

pub fn default_output_for(f: &Format, prefs: &Settings) -> String {
    let options = output_options(f);
    let pref = if f.audio { &prefs.audio } else { &prefs.video };
    if options.contains(pref) {
        pref.clone()
    } else {
        options[0].clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmartPlan {
    Ready {
        format_index: usize,
        output: String,
        name: String,
    },
    Ambiguous(&'static str),
    Cancelled(&'static str),
}

fn codec_matches(actual: &str, wanted: &str) -> bool {
    if wanted == "auto" || wanted.is_empty() {
        return true;
    }
    let a = actual.to_ascii_lowercase();
    match wanted {
        "h264" => a.contains("avc") || a.contains("h264"),
        "hevc" => {
            a.contains("hev") || a.contains("hvc") || a.contains("h265") || a.contains("hevc")
        }
        "vp9" => a.contains("vp9") || a.contains("vp09"),
        "av1" => a.contains("av01") || a.contains("av1"),
        "aac" => a.contains("mp4a") || a.contains("aac"),
        "opus" => a.contains("opus"),
        "mp3" => a.contains("mp3"),
        "flac" => a.contains("flac"),
        _ => a.contains(wanted),
    }
}

/// Resolves the best format index matching a `DownloadProfile` without ever
/// silently exceeding the profile's maximum resolution limit.
pub fn choose_format_for_profile(
    media: &Media,
    profile: &clipx_core::profiles::DownloadProfile,
) -> Result<usize, (&'static str, bool)> {
    use clipx_core::profiles::{ProfileMediaType, QualityFallback};

    let want_audio = profile.media_type == ProfileMediaType::Audio;
    let candidates: Vec<(usize, &Format)> = media
        .formats
        .iter()
        .enumerate()
        .filter(|(_, f)| f.audio == want_audio)
        .collect();

    if candidates.is_empty() {
        return Err(("No compatible format available", false));
    }

    if want_audio {
        let best = candidates
            .into_iter()
            .max_by_key(|(i, f)| {
                (
                    codec_matches(&f.acodec, &profile.audio_codec),
                    f.ext == profile.output_format,
                    f.bitrate_kbps.unwrap_or(0),
                    std::cmp::Reverse(*i),
                )
            })
            .map(|(i, _)| i)
            .ok_or(("No compatible audio format available", false))?;
        return Ok(best);
    }

    let cap = profile.max_resolution;
    let within_cap: Vec<(usize, &Format)> = if cap == 0 {
        candidates.clone()
    } else {
        candidates
            .iter()
            .copied()
            .filter(|(_, f)| f.height == 0 || f.height <= cap)
            .collect()
    };

    if within_cap.is_empty() {
        return match profile.quality_fallback {
            QualityFallback::Cancel => Err((
                "Download cancelled: requested resolution limit unavailable",
                true,
            )),
            QualityFallback::Ask | QualityFallback::BestWithinLimits => Err((
                "No video format fits within the profile's resolution limit",
                false,
            )),
        };
    }

    let fps_cap = profile.fps_limit;
    let best = within_cap
        .into_iter()
        .max_by_key(|(i, f)| {
            let fps_ok = fps_cap == 0 || f.fps.is_none_or(|v| v <= fps_cap as f32 + 0.5);
            let ext_ok = profile.output_format == "auto" || f.ext == profile.output_format;
            (
                fps_ok,
                f.height,
                codec_matches(&f.vcodec, &profile.video_codec),
                codec_matches(&f.acodec, &profile.audio_codec),
                ext_ok,
                f.fps.unwrap_or(0.0) as u32,
                std::cmp::Reverse(*i),
            )
        })
        .map(|(i, _)| i)
        .ok_or(("No compatible video format available", false))?;
    Ok(best)
}

/// Resolves a Smart Download plan strictly from a `DownloadProfile` snapshot.
pub fn smart_plan_with_profile(
    media: &Media,
    profile: &clipx_core::profiles::DownloadProfile,
) -> SmartPlan {
    use clipx_core::profiles::{PlaylistBehavior, ProfileMediaType};

    if media.formats.is_empty() {
        return SmartPlan::Ambiguous("No downloadable formats found");
    }
    if media.playlist {
        match profile.playlist_behavior {
            PlaylistBehavior::OpenCustom => {
                return SmartPlan::Ambiguous("Playlist routed to Custom download");
            }
            PlaylistBehavior::Cancel => {
                return SmartPlan::Cancelled("Playlist cancelled by profile");
            }
            PlaylistBehavior::DownloadAll => {}
        }
    }
    let name = profile.render_filename(&media.title, &media.author, "");
    if name.is_empty() {
        return SmartPlan::Ambiguous("Title is missing; configure download manually");
    }
    let format_index = match choose_format_for_profile(media, profile) {
        Ok(idx) => idx,
        Err((msg, true)) => return SmartPlan::Cancelled(msg),
        Err((msg, false)) => return SmartPlan::Ambiguous(msg),
    };
    let f = &media.formats[format_index];
    let output = match profile.media_type {
        ProfileMediaType::Audio => profile.output_format.clone(),
        ProfileMediaType::Video => {
            if profile.output_format == "auto" {
                f.ext.clone()
            } else {
                profile.output_format.clone()
            }
        }
    };
    SmartPlan::Ready {
        format_index,
        output,
        name,
    }
}

pub fn smart_plan(media: &Media, prefs: &Settings) -> SmartPlan {
    if media.formats.is_empty() {
        return SmartPlan::Ambiguous("No downloadable formats found");
    }
    let name = filename(&media.title);
    if name.is_empty() {
        return SmartPlan::Ambiguous("Title is missing; configure download manually");
    }
    let audio_only = !media.formats.iter().any(|f| !f.audio);
    let Some(format_index) = choose_format(media, prefs, audio_only) else {
        return SmartPlan::Ambiguous("No compatible format available");
    };
    let output = default_output_for(&media.formats[format_index], prefs);
    SmartPlan::Ready {
        format_index,
        output,
        name,
    }
}

/// Computes priority-aware fragment concurrency for newly started yt-dlp processes.
/// High and Normal use the configured value; Low gently caps parallel fragment
/// connections at 2 so higher-priority transfers keep connection headroom.
/// Never claims artificial speed boosts and does not restart active processes.
pub fn effective_concurrent_fragments(base: u32, priority: clipx_core::DownloadPriority) -> u32 {
    let clamped = base.clamp(1, 16);
    match priority {
        clipx_core::DownloadPriority::Low => clamped.min(2),
        clipx_core::DownloadPriority::Normal | clipx_core::DownloadPriority::High => clamped,
    }
}

/// Builds yt-dlp CLI arguments for Advanced Network, Download behavior, and Post-processing preferences.
/// Avoids forcing unnecessary re-encoding and omits incompatible options safely.
pub fn ytdlp_advanced_args(job: &Job, settings: &Settings) -> Vec<String> {
    let mut args = Vec::new();
    let timeout = settings.socket_timeout.clamp(5, 300);
    args.push("--socket-timeout".into());
    args.push(timeout.to_string());

    if settings.limit_speed && settings.speed_limit > 0 {
        let suffix = if settings.speed_unit == "KiB/s" {
            "K"
        } else {
            "M"
        };
        args.push("--limit-rate".into());
        args.push(format!("{}{}", settings.speed_limit, suffix));
    }
    let frags = effective_concurrent_fragments(settings.concurrent_fragments, job.priority);
    if frags > 1 {
        args.push("--concurrent-fragments".into());
        args.push(frags.to_string());
    }
    args.push("--retries".into());
    args.push(settings.retries.min(50).to_string());
    args.push("--fragment-retries".into());
    args.push(settings.fragment_retries.min(50).to_string());

    let proxy = settings.proxy.trim();
    if !proxy.is_empty() && valid_proxy(proxy) {
        args.push("--proxy".into());
        args.push(proxy.to_string());
    }

    if job.playlist {
        args.push("--yes-playlist".into());
        let items = job.playlist_items.trim();
        if !items.is_empty() {
            args.push("--playlist-items".into());
            args.push(items.to_string());
        }
    } else {
        args.push("--no-playlist".into());
    }
    if settings.resume_incomplete {
        args.push("--continue".into());
    } else {
        args.push("--no-continue".into());
        if !settings.keep_partial {
            args.push("--no-part".into());
        }
    }
    if settings.restrict_filenames {
        args.push("--restrict-filenames".into());
    }
    let prof = job.profile_snapshot.as_ref();
    let embed_metadata = prof.map_or(settings.embed_metadata, |p| p.embed_metadata);
    let embed_thumbnail = prof.map_or(settings.embed_thumbnail, |p| p.embed_thumbnail);
    let embed_chapters = prof.is_some_and(|p| p.embed_chapters);
    let embed_subtitles = prof.map_or(settings.embed_subtitles, |p| p.embed_subtitles);
    let out = job.output.to_ascii_lowercase();

    if embed_metadata {
        args.push("--embed-metadata".into());
    }
    if embed_thumbnail && clipx_core::profiles::supports_thumbnail(&out) {
        args.push("--embed-thumbnail".into());
    }
    if embed_chapters && clipx_core::profiles::supports_chapters(&out) {
        args.push("--embed-chapters".into());
    }
    if embed_subtitles
        && !job.sub.is_empty()
        && !job.format.audio
        && clipx_core::profiles::supports_embed_subtitles(&out)
    {
        args.push("--embed-subs".into());
    }
    if settings.write_description {
        args.push("--write-description".into());
    }
    if settings.write_info_json {
        args.push("--write-info-json".into());
    }
    if settings.keep_original {
        args.push("-k".into());
    }
    if job.format.audio {
        if let Some(p) = prof {
            if !matches!(out.as_str(), "flac" | "wav") {
                if p.audio_bitrate > 0 {
                    args.push("--audio-quality".into());
                    args.push(format!("{}K", p.audio_bitrate));
                } else if !p.audio_quality.trim().is_empty() {
                    args.push("--audio-quality".into());
                    args.push(p.audio_quality.trim().to_string());
                }
            }
        } else {
            let q = settings.audio_quality.trim();
            if !q.is_empty() {
                args.push("--audio-quality".into());
                args.push(q.to_string());
            }
        }
    }
    let needs_ffmpeg = job.format.audio
        || job.output != job.format.ext
        || job.format.merge
        || embed_metadata
        || embed_thumbnail
        || embed_chapters;
    if settings.ffmpeg_threads > 0 && needs_ffmpeg {
        let threads = settings.ffmpeg_threads.clamp(1, 32);
        args.push("--postprocessor-args".into());
        args.push(format!("ffmpeg:-threads {threads}"));
    }
    args
}

/// Parses FFprobe JSON output (`-print_format json -show_format -show_streams`) into measured `JobMeta`.
pub fn parse_ffprobe(root: &Value, existing: &JobMeta, is_audio_only: bool) -> JobMeta {
    let mut meta = existing.clone();
    if let Some(streams) = root["streams"].as_array() {
        for s in streams {
            match s["codec_type"].as_str() {
                Some("video") if !is_audio_only => {
                    if meta.video_codec.is_empty()
                        || s["disposition"]["attached_pic"].as_i64() != Some(1)
                    {
                        if s["disposition"]["attached_pic"].as_i64() == Some(1) {
                            continue;
                        }
                        if let Some(c) = s["codec_name"].as_str()
                            && !c.is_empty()
                        {
                            meta.video_codec = c.to_ascii_lowercase();
                        }
                        if let Some(h) = s["height"].as_u64()
                            && h > 0
                        {
                            meta.height = Some(h as u32);
                        }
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
                                meta.fps = Some((fps * 10.0).round() / 10.0);
                            }
                        }
                    }
                }
                Some("audio") => {
                    if let Some(c) = s["codec_name"].as_str()
                        && !c.is_empty()
                    {
                        meta.audio_codec = c.to_ascii_lowercase();
                    }
                    if is_audio_only
                        && let Some(br) = s["bit_rate"]
                            .as_str()
                            .and_then(|b| b.parse::<u64>().ok())
                            .filter(|&b| b > 0)
                    {
                        meta.bitrate_kbps = Some((br / 1000) as u32);
                    }
                }
                _ => {}
            }
        }
    }
    if is_audio_only {
        meta.fps = None;
        meta.video_codec.clear();
        meta.height = None;
    }
    let fmt = &root["format"];
    if let Some(sz) = fmt["size"].as_str().and_then(|s| s.parse::<u64>().ok())
        && sz > 0
    {
        meta.size_bytes = Some(sz);
    }
    if let Some(dur) = fmt["duration"].as_str().and_then(|s| s.parse::<f64>().ok())
        && dur > 0.0
    {
        meta.duration = Some(dur.round() as u64);
    }
    if meta.bitrate_kbps.is_none()
        && let Some(br) = fmt["bit_rate"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&b| b > 0)
    {
        meta.bitrate_kbps = Some((br / 1000) as u32);
    }
    meta
}

pub fn progress(line: &str) -> Option<Progress> {
    let v: Value = serde_json::from_str(line.strip_prefix("CX:")?).ok()?;
    let parse_u64 = |val: &Value| {
        val.as_u64().or_else(|| {
            val.as_f64()
                .filter(|f| f.is_finite() && *f >= 0.0)
                .map(|f| f.round() as u64)
        })
    };
    let downloaded_bytes = parse_u64(&v["downloaded_bytes"]);
    let total_bytes = parse_u64(&v["total_bytes"])
        .or_else(|| parse_u64(&v["total_bytes_estimate"]))
        .filter(|&n| n > 0);
    let total = total_bytes.map(|n| n as f64).unwrap_or_default();
    let downloaded = downloaded_bytes.map(|n| n as f64).unwrap_or_default();
    Some(Progress {
        fraction: if total > 0. {
            (downloaded / total).clamp(0., 1.) as f32
        } else {
            0.
        },
        speed: v["speed"]
            .as_f64()
            .filter(|s| s.is_finite() && *s >= 0.0)
            .unwrap_or_default(),
        eta: v["eta"].as_u64(),
        downloaded_bytes,
        total_bytes,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effective_concurrent_fragments_respects_priority() {
        use clipx_core::DownloadPriority;
        assert_eq!(effective_concurrent_fragments(8, DownloadPriority::High), 8);
        assert_eq!(
            effective_concurrent_fragments(8, DownloadPriority::Normal),
            8
        );
        assert_eq!(effective_concurrent_fragments(8, DownloadPriority::Low), 2);
        assert_eq!(effective_concurrent_fragments(1, DownloadPriority::Low), 1);
    }

    #[test]
    fn split_streams() {
        let m = parse(
            &serde_json::json!({"formats":[{"format_id":"140","ext":"m4a","vcodec":"none"},{"format_id":"137","height":1080,"ext":"mp4","acodec":"none"},{"ext":"mhtml","vcodec":"none","acodec":"none"}]}),
            String::new(),
        );
        assert_eq!(m.formats.len(), 2);
        assert_eq!(m.formats[0].selector, "137+ba");
        assert_eq!(m.formats[1].ext, "m4a");
    }
    #[test]
    fn estimates() {
        let p = progress(r#"CX:{"total_bytes_estimate":50,"downloaded_bytes":25}"#).unwrap();
        assert_eq!(p.fraction, 0.5);
        assert_eq!(p.downloaded_bytes, Some(25));
        assert_eq!(p.total_bytes, Some(50));

        let unknown_total =
            progress(r#"CX:{"total_bytes":null,"total_bytes_estimate":"NA","downloaded_bytes":1024,"speed":512.0,"eta":null}"#)
                .unwrap();
        assert_eq!(unknown_total.fraction, 0.0);
        assert_eq!(unknown_total.downloaded_bytes, Some(1024));
        assert_eq!(unknown_total.total_bytes, None);
        assert_eq!(unknown_total.speed, 512.0);
        assert_eq!(unknown_total.eta, None);

        let zero_total =
            progress(r#"CX:{"total_bytes":0,"downloaded_bytes":0,"speed":-5.0}"#).unwrap();
        assert_eq!(zero_total.fraction, 0.0);
        assert_eq!(zero_total.downloaded_bytes, Some(0));
        assert_eq!(zero_total.total_bytes, None);
        assert_eq!(zero_total.speed, 0.0);
    }
}

#[cfg(test)]
mod playlist_tests {
    use super::*;
    #[test]
    fn first_entry_supplies_playlist_cap_and_subtitles() {
        let root = serde_json::json!({"title":"Series","entries":[{"title":"Part one","subtitles":{"en":[]},
        "formats":[{"format_id":"a","ext":"mp4","height":720},{"ext":"mp4","height":1080,"has_drm":true}]}]});
        let item = parse(&root, String::new());
        assert!(item.playlist);
        assert_eq!(item.subs, ["en"]);
        assert_eq!(item.title, "Series");
        assert!(item.formats[0].selector.contains("height<=720"));
        assert!(!item.formats.iter().any(|f| f.height == 1080));
    }

    #[test]
    fn parse_playlist_preserves_all_entries_order_thumbs_and_unavailable() {
        let flat = serde_json::json!({
            "title": "Rust Course",
            "extractor": "youtube:tab",
            "uploader": "ClipX Channel",
            "entries": [
                {
                    "id": "v1",
                    "title": "[Private video]",
                    "availability": "private",
                    "url": "https://www.youtube.com/watch?v=v1"
                },
                {
                    "id": "v2",
                    "title": "Episode 2",
                    "duration": 185.0,
                    "url": "https://www.youtube.com/watch?v=v2",
                    "thumbnails": [
                        {"url": "https://i.ytimg.com/vi/v2/default.jpg", "width": 120},
                        {"url": "https://i.ytimg.com/vi/v2/mqdefault.jpg", "width": 320}
                    ]
                },
                null,
                {
                    "id": "v4",
                    "title": "Episode 4",
                    "duration": 420.0,
                    "url": "https://www.youtube.com/watch?v=v4",
                    "thumbnail": "https://i.ytimg.com/vi/v4/hqdefault.jpg"
                }
            ]
        });
        let probe = serde_json::json!({
            "title": "Episode 2",
            "extractor": "youtube",
            "thumbnail": "https://i.ytimg.com/vi/v2/maxresdefault.jpg",
            "entries": [{
                "title": "Episode 2",
                "duration": 185.0,
                "formats": [
                    {"format_id": "22", "ext": "mp4", "height": 720, "vcodec": "avc1", "acodec": "mp4a"}
                ]
            }]
        });
        let m = parse_playlist(
            &flat,
            Some(&probe),
            "https://www.youtube.com/playlist?list=PL123".into(),
        );
        assert!(m.playlist);
        assert_eq!(m.title, "Rust Course");
        assert_eq!(m.entries.len(), 4);
        assert_eq!(m.entries[0].index, 1);
        assert!(m.entries[0].unavailable);
        assert!(m.entries[0].thumb.is_empty());
        assert_eq!(m.entries[1].index, 2);
        assert!(!m.entries[1].unavailable);
        assert_eq!(m.entries[1].duration, 185);
        assert_eq!(
            m.entries[1].thumb,
            "https://i.ytimg.com/vi/v2/mqdefault.jpg"
        );
        assert_eq!(m.entries[2].index, 3);
        assert!(m.entries[2].unavailable);
        assert_eq!(m.entries[3].index, 4);
        assert_eq!(
            m.entries[3].thumb,
            "https://i.ytimg.com/vi/v4/hqdefault.jpg"
        );
        assert!(!m.formats.is_empty());
    }

    #[test]
    fn vertical_video_uses_nominal_short_side_resolution() {
        let root = serde_json::json!({
            "title": "Vertical Short",
            "extractor": "youtube",
            "formats": [
                {"format_id": "v1", "ext": "mp4", "width": 1080, "height": 1920, "vcodec": "avc1", "acodec": "mp4a"},
                {"format_id": "v2", "ext": "mp4", "width": 1920, "height": 1080, "vcodec": "avc1", "acodec": "mp4a"}
            ]
        });
        let m = parse(&root, "https://youtube.com/shorts/abc".into());
        let videos: Vec<_> = m.formats.iter().filter(|f| !f.audio).collect();
        assert!(!videos.is_empty());
        assert!(videos.iter().all(|f| f.height == 1080));
        assert!(videos.iter().all(|f| f.quality == "1080p"));
    }

    #[test]
    fn smart_plan_respects_quality_and_fallbacks() {
        let media = Media {
            title: "Sample Video".into(),
            formats: vec![
                Format {
                    selector: "2160".into(),
                    ext: "webm".into(),
                    height: 2160,
                    quality: "2160p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "1080".into(),
                    ext: "mp4".into(),
                    height: 1080,
                    quality: "1080p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "720".into(),
                    ext: "mp4".into(),
                    height: 720,
                    quality: "720p".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut prefs = Settings {
            quality: 1080,
            video: "mp4".into(),
            ..Default::default()
        };
        assert_eq!(
            smart_plan(&media, &prefs),
            SmartPlan::Ready {
                format_index: 1,
                output: "mp4".into(),
                name: "Sample Video".into(),
            }
        );

        // When preferred quality (480p) is lower than all available, pick closest available (720p).
        prefs.quality = 480;
        assert_eq!(
            smart_plan(&media, &prefs),
            SmartPlan::Ready {
                format_index: 2,
                output: "mp4".into(),
                name: "Sample Video".into(),
            }
        );

        // When preferred video container is mkv, remux to mkv.
        prefs.video = "mkv".into();
        assert_eq!(
            smart_plan(&media, &prefs),
            SmartPlan::Ready {
                format_index: 2,
                output: "mkv".into(),
                name: "Sample Video".into(),
            }
        );

        // Missing title triggers manual fallback.
        let mut untitled = media.clone();
        untitled.title = " ... ".into();
        assert!(matches!(
            smart_plan(&untitled, &prefs),
            SmartPlan::Ambiguous(_)
        ));
    }

    #[test]
    fn smart_plan_audio_only_respects_audio_pref() {
        let media = Media {
            title: "Podcast Episode".into(),
            formats: vec![Format {
                selector: "140".into(),
                ext: "m4a".into(),
                audio: true,
                quality: "128 kbps".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let prefs = Settings {
            audio: "opus".into(),
            ..Default::default()
        };
        assert_eq!(
            smart_plan(&media, &prefs),
            SmartPlan::Ready {
                format_index: 0,
                output: "opus".into(),
                name: "Podcast Episode".into(),
            }
        );
    }

    #[test]
    fn advanced_ytdlp_args_reflect_network_behavior_and_postprocessing() {
        let settings = Settings {
            limit_speed: true,
            speed_limit: 500,
            speed_unit: "KiB/s".into(),
            concurrent_fragments: 6,
            socket_timeout: 45,
            retries: 15,
            fragment_retries: 8,
            proxy: "socks5://127.0.0.1:1080".into(),
            resume_incomplete: true,
            restrict_filenames: true,
            embed_metadata: true,
            embed_thumbnail: true,
            write_description: true,
            write_info_json: true,
            keep_original: true,
            audio_quality: "192k".into(),
            ffmpeg_threads: 4,
            ..Default::default()
        };
        let job = Job {
            output: "mp3".into(),
            format: Format {
                audio: true,
                ext: "m4a".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let args = ytdlp_advanced_args(&job, &settings);
        assert!(args.windows(2).any(|w| w == ["--limit-rate", "500K"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--concurrent-fragments", "6"])
        );
        assert!(args.windows(2).any(|w| w == ["--socket-timeout", "45"]));
        assert!(args.windows(2).any(|w| w == ["--retries", "15"]));
        assert!(args.windows(2).any(|w| w == ["--fragment-retries", "8"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--proxy", "socks5://127.0.0.1:1080"])
        );
        assert!(args.iter().any(|a| a == "--continue"));
        assert!(args.iter().any(|a| a == "--restrict-filenames"));
        assert!(args.iter().any(|a| a == "--embed-metadata"));
        assert!(args.iter().any(|a| a == "--embed-thumbnail"));
        assert!(args.iter().any(|a| a == "--write-description"));
        assert!(args.iter().any(|a| a == "--write-info-json"));
        assert!(args.iter().any(|a| a == "-k"));
        assert!(args.windows(2).any(|w| w == ["--audio-quality", "192k"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["--postprocessor-args", "ffmpeg:-threads 4"])
        );
    }

    #[test]
    fn ffprobe_parser_extracts_real_video_and_audio_metadata() {
        let video_json = serde_json::json!({
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "height": 1080, "avg_frame_rate": "60000/1001"},
                {"codec_type": "audio", "codec_name": "aac", "bit_rate": "192000"}
            ],
            "format": {"size": "130023424", "duration": "272.4", "bit_rate": "3818000"}
        });
        let meta = parse_ffprobe(&video_json, &JobMeta::default(), false);
        assert_eq!(meta.video_codec, "h264");
        assert_eq!(meta.audio_codec, "aac");
        assert_eq!(meta.height, Some(1080));
        assert_eq!(meta.fps, Some(59.9));
        assert_eq!(meta.size_bytes, Some(130_023_424));
        assert_eq!(meta.duration, Some(272));
        assert_eq!(meta.bitrate_kbps, Some(3818));

        let audio_json = serde_json::json!({
            "streams": [
                {"codec_type": "video", "codec_name": "mjpeg", "disposition": {"attached_pic": 1}},
                {"codec_type": "audio", "codec_name": "mp3", "bit_rate": "320000"}
            ],
            "format": {"size": "11114905", "duration": "272.0", "bit_rate": "320000"}
        });
        let ameta = parse_ffprobe(&audio_json, &JobMeta::default(), true);
        assert!(ameta.video_codec.is_empty());
        assert_eq!(ameta.fps, None);
        assert_eq!(ameta.audio_codec, "mp3");
        assert_eq!(ameta.bitrate_kbps, Some(320));
    }

    #[test]
    fn smart_plan_with_profile_respects_resolution_cap_and_fallbacks() {
        use clipx_core::profiles::{DownloadProfile, QualityFallback};

        let media = Media {
            title: "4K Only".into(),
            author: "Creator".into(),
            formats: vec![Format {
                selector: "313".into(),
                ext: "webm".into(),
                height: 2160,
                quality: "2160p".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut cancel_prof = DownloadProfile {
            max_resolution: 1080,
            quality_fallback: QualityFallback::Cancel,
            ..Default::default()
        };
        assert!(matches!(
            smart_plan_with_profile(&media, &cancel_prof),
            SmartPlan::Cancelled(_)
        ));

        cancel_prof.quality_fallback = QualityFallback::Ask;
        assert!(matches!(
            smart_plan_with_profile(&media, &cancel_prof),
            SmartPlan::Ambiguous(_)
        ));

        // Even BestWithinLimits must NOT silently exceed max_resolution
        cancel_prof.quality_fallback = QualityFallback::BestWithinLimits;
        assert!(matches!(
            smart_plan_with_profile(&media, &cancel_prof),
            SmartPlan::Ambiguous(_)
        ));

        let mixed = Media {
            title: "Mixed Res".into(),
            author: "Creator".into(),
            formats: vec![
                Format {
                    selector: "313".into(),
                    ext: "webm".into(),
                    height: 2160,
                    quality: "2160p".into(),
                    ..Default::default()
                },
                Format {
                    selector: "136".into(),
                    ext: "mp4".into(),
                    height: 720,
                    quality: "720p".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            smart_plan_with_profile(&mixed, &cancel_prof),
            SmartPlan::Ready {
                format_index: 1,
                output: "mp4".into(),
                name: "Mixed Res".into(),
            }
        );
    }

    #[test]
    fn smart_plan_with_profile_handles_playlist_behaviors() {
        use clipx_core::profiles::{DownloadProfile, PlaylistBehavior};

        let pl = Media {
            title: "Album".into(),
            playlist: true,
            formats: vec![Format {
                selector: "18".into(),
                ext: "mp4".into(),
                height: 720,
                quality: "720p".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let open_custom = DownloadProfile {
            playlist_behavior: PlaylistBehavior::OpenCustom,
            ..Default::default()
        };
        assert!(matches!(
            smart_plan_with_profile(&pl, &open_custom),
            SmartPlan::Ambiguous(_)
        ));

        let cancel_pl = DownloadProfile {
            playlist_behavior: PlaylistBehavior::Cancel,
            ..Default::default()
        };
        assert!(matches!(
            smart_plan_with_profile(&pl, &cancel_pl),
            SmartPlan::Cancelled(_)
        ));

        let download_all = DownloadProfile {
            playlist_behavior: PlaylistBehavior::DownloadAll,
            ..Default::default()
        };
        assert!(matches!(
            smart_plan_with_profile(&pl, &download_all),
            SmartPlan::Ready { .. }
        ));
    }

    #[test]
    fn smart_plan_with_profile_music_and_lossless_presets() {
        use clipx_core::profiles::{PROFILE_ID_LOSSLESS, PROFILE_ID_MUSIC, find_builtin_default};

        let media = Media {
            title: "Track One".into(),
            formats: vec![
                Format {
                    selector: "22".into(),
                    ext: "mp4".into(),
                    height: 720,
                    ..Default::default()
                },
                Format {
                    selector: "140".into(),
                    ext: "m4a".into(),
                    audio: true,
                    quality: "128 kbps".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let music = find_builtin_default(PROFILE_ID_MUSIC).unwrap();
        assert_eq!(
            smart_plan_with_profile(&media, &music),
            SmartPlan::Ready {
                format_index: 1,
                output: "mp3".into(),
                name: "Track One".into(),
            }
        );

        let lossless = find_builtin_default(PROFILE_ID_LOSSLESS).unwrap();
        assert_eq!(
            smart_plan_with_profile(&media, &lossless),
            SmartPlan::Ready {
                format_index: 1,
                output: "flac".into(),
                name: "Track One".into(),
            }
        );
    }

    #[test]
    fn ytdlp_advanced_args_prefers_immutable_profile_snapshot_over_settings() {
        use clipx_core::profiles::{PROFILE_ID_LOSSLESS, PROFILE_ID_MUSIC, find_builtin_default};

        let mut music = find_builtin_default(PROFILE_ID_MUSIC).unwrap();
        music.embed_chapters = true;

        // Global settings intentionally disagree with the immutable job snapshot.
        let modified_settings = Settings {
            embed_metadata: false,
            embed_thumbnail: false,
            audio_quality: "96k".into(),
            ..Default::default()
        };
        let music_job = Job {
            output: "mp3".into(),
            format: Format {
                audio: true,
                ext: "m4a".into(),
                ..Default::default()
            },
            profile_snapshot: Some(music),
            ..Default::default()
        };
        let args = ytdlp_advanced_args(&music_job, &modified_settings);
        assert!(args.iter().any(|a| a == "--embed-metadata"));
        assert!(args.iter().any(|a| a == "--embed-thumbnail"));
        assert!(args.iter().any(|a| a == "--embed-chapters"));
        assert!(args.windows(2).any(|w| w == ["--audio-quality", "320K"]));

        // FLAC snapshot must NOT emit lossy --audio-quality flags.
        let lossless = find_builtin_default(PROFILE_ID_LOSSLESS).unwrap();
        let flac_job = Job {
            output: "flac".into(),
            format: Format {
                audio: true,
                ext: "opus".into(),
                ..Default::default()
            },
            profile_snapshot: Some(lossless),
            ..Default::default()
        };
        let flac_args = ytdlp_advanced_args(&flac_job, &modified_settings);
        assert!(flac_args.iter().any(|a| a == "--embed-metadata"));
        assert!(!flac_args.iter().any(|a| a == "--audio-quality"));
    }
}
