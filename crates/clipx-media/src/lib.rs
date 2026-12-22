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
pub fn parse(root: &Value, url: String) -> Media {
    let playlist = root["entries"].is_array();
    let m = if playlist { &root["entries"][0] } else { root };
    let mut media = Media {
        url,
        playlist,
        title: field(root, "title"),
        site: field(root, "extractor"),
        author: field(m, "uploader"),
        duration: m["duration"].as_f64().unwrap_or_default() as u64,
        thumb: field(m, "thumbnail"),
        ..Default::default()
    };
    if playlist && let Some(arr) = root["entries"].as_array() {
        for (i, entry) in arr.iter().enumerate() {
            if entry.is_null() {
                continue;
            }
            let title = field(entry, "title");
            let id = field(entry, "id");
            let e_url = field(entry, "webpage_url");
            let e_url = if e_url.is_empty() {
                field(entry, "url")
            } else {
                e_url
            };
            media.entries.push(PlaylistEntry {
                index: i + 1,
                id,
                title: if title.is_empty() {
                    format!("Item {}", i + 1)
                } else {
                    title
                },
                url: e_url,
                duration: entry["duration"].as_f64().unwrap_or_default() as u64,
            });
        }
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
        let height = f["height"].as_u64().unwrap_or_default() as u32;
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
    let frags = settings.concurrent_fragments.clamp(1, 16);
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
    if settings.embed_metadata {
        args.push("--embed-metadata".into());
    }
    let out = job.output.to_ascii_lowercase();
    if settings.embed_thumbnail
        && matches!(
            out.as_str(),
            "mp4" | "mkv" | "m4a" | "mp3" | "opus" | "flac" | "ogg"
        )
    {
        args.push("--embed-thumbnail".into());
    }
    if settings.embed_subtitles
        && !job.sub.is_empty()
        && !job.format.audio
        && matches!(out.as_str(), "mp4" | "mkv" | "webm")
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
        let q = settings.audio_quality.trim();
        if !q.is_empty() {
            args.push("--audio-quality".into());
            args.push(q.to_string());
        }
    }
    let needs_ffmpeg = job.format.audio
        || job.output != job.format.ext
        || job.format.merge
        || settings.embed_metadata
        || settings.embed_thumbnail;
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
    let total = v["total_bytes"]
        .as_f64()
        .or_else(|| v["total_bytes_estimate"].as_f64())
        .unwrap_or_default();
    Some(Progress {
        fraction: if total > 0. {
            (v["downloaded_bytes"].as_f64().unwrap_or_default() / total).clamp(0., 1.) as f32
        } else {
            0.
        },
        speed: v["speed"].as_f64().unwrap_or_default(),
        eta: v["eta"].as_u64(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!(
            progress(r#"CX:{"total_bytes_estimate":50,"downloaded_bytes":25}"#)
                .unwrap()
                .fraction,
            0.5
        )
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
}
