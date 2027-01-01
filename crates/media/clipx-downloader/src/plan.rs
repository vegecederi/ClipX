//! Turns inspected media and a download profile into a job. Smart Download in the
//! interface and the API both build their jobs here.

use clipx_core::{Format, Job, JobMeta, Media, Settings, profiles};
use clipx_media::SmartPlan;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum PlanError {
    /// The user has to choose something.
    Ambiguous {
        reason: &'static str,
        media: Box<Media>,
    },
    Cancelled(&'static str),
    Destination(profiles::DestinationError),
}

pub fn job_meta_from_media(m: &Media, f: &Format) -> JobMeta {
    JobMeta {
        video_codec: if f.audio {
            String::new()
        } else {
            f.vcodec.clone()
        },
        audio_codec: f.acodec.clone(),
        height: if f.audio || f.height == 0 {
            None
        } else {
            Some(f.height)
        },
        fps: if f.audio { None } else { f.fps },
        bitrate_kbps: f.bitrate_kbps,
        size_bytes: f.bytes,
        duration: (m.duration > 0).then_some(m.duration),
        author: m.author.clone(),
        platform: m.site.clone(),
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64),
        completed_at: None,
    }
}

/// The profile is stored in the job, so later changes to it do not affect the download.
pub fn plan_job(
    m: Media,
    profile: profiles::DownloadProfile,
    prefs: &Settings,
    default_root: &Path,
    thumbnail: PathBuf,
) -> Result<Job, PlanError> {
    let (format_index, output, name) = match clipx_media::smart_plan_with_profile(&m, &profile) {
        SmartPlan::Ready {
            format_index,
            output,
            name,
        } => (format_index, output, name),
        SmartPlan::Ambiguous(reason) => {
            return Err(PlanError::Ambiguous {
                reason,
                media: Box::new(m),
            });
        }
        SmartPlan::Cancelled(reason) => return Err(PlanError::Cancelled(reason)),
    };
    let Some(format) = m.formats.get(format_index).cloned() else {
        return Err(PlanError::Ambiguous {
            reason: "No compatible format available",
            media: Box::new(m),
        });
    };
    let meta = job_meta_from_media(&m, &format);
    let temp_job = Job {
        format: format.clone(),
        output: output.clone(),
        playlist: m.playlist,
        ..Default::default()
    };
    let (_, folder) = profiles::resolve_download_destination(
        prefs,
        default_root,
        Some(&profile),
        None,
        None,
        temp_job.media_kind(),
        m.playlist.then_some(name.as_str()),
    )
    .map_err(PlanError::Destination)?;
    let playlist_total = m.entries.len();
    let sub = if profile.download_subtitles && !format.audio {
        profile.subtitle_lang.trim().to_string()
    } else {
        String::new()
    };
    Ok(Job {
        url: m.url,
        name,
        folder,
        thumbnail,
        format,
        output,
        sub,
        priority: profile.priority,
        playlist: m.playlist,
        playlist_total,
        playlist_selected_count: playlist_total,
        meta,
        profile_snapshot: Some(profile),
        ..Default::default()
    })
}
