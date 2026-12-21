use clipx_core::{Format, Media, Progress};
use serde_json::Value;
fn field(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().into()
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
            media.formats.push(Format {
                selector,
                ext: ext.clone(),
                height,
                quality,
                audio,
                bytes,
                merge,
            });
        }
    }
    media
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
}
