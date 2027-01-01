//! The engine as offered to remote callers: it validates their input and then sends the
//! same requests to the same worker the interface uses.

use crate::{
    Command, CommandError, EventBus, Request,
    plan::{PlanError, plan_job},
    process,
};
use async_channel::Sender;
use clipx_core::{
    Job, MediaKind, Settings,
    downloads::{
        Download, DownloadError, DownloadEvents, DownloadFuture, Downloads, NewDownload, Profiles,
        RemovalFuture, check_remote_url, is_public_ip, search_downloads,
    },
    library::{Collection, FilterState},
    profiles::{
        AUDIO_BITRATE_OPTIONS, AUDIO_CODEC_OPTIONS, AUDIO_FORMAT_OPTIONS, DownloadProfile,
        FPS_OPTIONS, PlaylistBehavior, ProfileMediaType, VIDEO_CODEC_OPTIONS, VIDEO_FORMAT_OPTIONS,
    },
    removal::{PlannedItem, Removal, RemovalError},
};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

/// Metadata lookups start a yt-dlp process each, so only a few may run at once.
const CONCURRENT_LOOKUPS: usize = 2;
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(90);
/// Unfinished downloads requested through the API before more are refused.
const MAX_PENDING: usize = 100;

#[derive(Clone)]
pub struct DownloadService {
    bus: EventBus,
    requests: Sender<Request>,
    cache: PathBuf,
    lookups: Arc<Semaphore>,
}

impl DownloadService {
    pub(crate) fn new(bus: EventBus, requests: Sender<Request>, cache: PathBuf) -> Self {
        Self {
            bus,
            requests,
            cache,
            lookups: Arc::new(Semaphore::new(CONCURRENT_LOOKUPS)),
        }
    }

    async fn command(&self, command: Command) -> Result<Download, DownloadError> {
        let (reply, answer) = async_channel::bounded(1);
        self.requests
            .send(Request::Command(command, reply))
            .await
            .map_err(|_| DownloadError::Unavailable)?;
        let id = answer
            .recv()
            .await
            .map_err(|_| DownloadError::Unavailable)?
            .map_err(|err| match err {
                CommandError::Removal(why) => DownloadError::Conflict(why.to_string()),
                CommandError::NotFound => DownloadError::NotFound,
                CommandError::Duplicate => {
                    DownloadError::Conflict("this URL is already being downloaded".into())
                }
                CommandError::NotAllowed(state) => DownloadError::Conflict(format!(
                    "not possible while the download is {}",
                    format!("{state:?}").to_lowercase()
                )),
            })?;
        self.bus.download(id).ok_or(DownloadError::NotFound)
    }

    async fn create(&self, request: NewDownload) -> Result<Download, DownloadError> {
        let settings = self.bus.settings();
        let profile = profile_for(&settings, &request)?;
        require_public_host(&request.url).await?;
        // Rejected again by the worker; this only avoids a useless lookup.
        let jobs: Vec<Job> = self.bus.downloads().into_iter().map(|d| d.job).collect();
        if clipx_core::is_duplicate_active(&jobs, &request.url) {
            return Err(DownloadError::Conflict(
                "this URL is already being downloaded".into(),
            ));
        }
        let pending = jobs
            .iter()
            .filter(|j| j.restricted && (j.state == clipx_core::State::Queued || j.state.running()))
            .count();
        if pending >= MAX_PENDING {
            return Err(DownloadError::Busy);
        }
        let _permit = self
            .lookups
            .try_acquire()
            .map_err(|_| DownloadError::Busy)?;
        let media = tokio::time::timeout(
            LOOKUP_TIMEOUT,
            process::inspect_restricted(&settings, request.url.clone()),
        )
        .await
        .map_err(|_| DownloadError::TimedOut)?
        .map_err(|err| {
            let err = clipx_core::redact_sensitive(&format!("{err:#}"));
            tracing::warn!(%err, "API metadata lookup failed");
            DownloadError::Unprocessable("no supported media was found at this URL".into())
        })?;
        if media.playlist && !request.playlist {
            return Err(DownloadError::Unprocessable(
                "this URL is a playlist; set \"playlist\": true to download all of it".into(),
            ));
        }
        let thumbnail = if require_public_host(&media.thumb).await.is_ok() {
            process::thumbnail_restricted(self.cache.clone(), media.thumb.clone()).await
        } else {
            PathBuf::new()
        };
        let default_root = clipx_platform::directories().1;
        let mut job =
            plan_job(media, profile, &settings, &default_root, thumbnail).map_err(|err| {
                DownloadError::Unprocessable(match err {
                    PlanError::Ambiguous { reason, .. } | PlanError::Cancelled(reason) => {
                        reason.into()
                    }
                    PlanError::Destination(_) => "the profile has no usable folder".into(),
                })
            })?;
        job.restricted = true;
        let folder = job.folder.clone();
        tokio::task::spawn_blocking(move || clipx_platform::storage::ensure_writable_dir(&folder))
            .await
            .map_err(|_| DownloadError::Unavailable)?
            .map_err(|_| {
                DownloadError::Unprocessable("the destination folder is not writable".into())
            })?;
        self.command(Command::Add(Box::new(job))).await
    }
}

/// The user's profile with the caller's choices applied to a copy of it.
fn profile_for(
    settings: &Settings,
    request: &NewDownload,
) -> Result<DownloadProfile, DownloadError> {
    let invalid = |why: &str| DownloadError::InvalidRequest(why.into());
    let mut profile = match &request.profile_id {
        None => settings.active_profile().clone(),
        Some(id) => settings
            .download_profiles
            .iter()
            .find(|p| p.id == *id)
            .cloned()
            .ok_or_else(|| invalid("unknown profile_id"))?,
    };
    match request.kind {
        Some(MediaKind::Audio) if profile.media_type != ProfileMediaType::Audio => {
            profile.media_type = ProfileMediaType::Audio;
            profile.output_format = "mp3".into();
        }
        Some(MediaKind::Video) if profile.media_type != ProfileMediaType::Video => {
            profile.media_type = ProfileMediaType::Video;
            profile.output_format = "mp4".into();
        }
        _ => {}
    }
    if let Some(format) = request.format.as_deref() {
        let media_type = if AUDIO_FORMAT_OPTIONS.contains(&format) {
            ProfileMediaType::Audio
        } else if VIDEO_FORMAT_OPTIONS.contains(&format) {
            ProfileMediaType::Video
        } else {
            return Err(invalid("unsupported download format"));
        };
        if request.kind.is_some_and(|kind| {
            (kind == MediaKind::Audio) != (media_type == ProfileMediaType::Audio)
        }) {
            return Err(invalid("format does not match kind"));
        }
        profile.media_type = media_type;
        profile.output_format = format.into();
    }
    if let Some(codec) = request.video_codec.as_deref() {
        if profile.media_type == ProfileMediaType::Audio {
            return Err(invalid("video_codec does not apply to audio"));
        }
        if !VIDEO_CODEC_OPTIONS.contains(&codec) {
            return Err(invalid("unsupported video_codec"));
        }
        profile.video_codec = codec.into();
    }
    if let Some(codec) = request.audio_codec.as_deref() {
        if !AUDIO_CODEC_OPTIONS.contains(&codec) {
            return Err(invalid("unsupported audio_codec"));
        }
        profile.audio_codec = codec.into();
    }
    if let Some(bitrate) = request.audio_bitrate {
        if profile.media_type != ProfileMediaType::Audio
            || matches!(profile.output_format.as_str(), "flac" | "wav")
        {
            return Err(invalid("audio_bitrate applies to lossy audio only"));
        }
        if !AUDIO_BITRATE_OPTIONS.contains(&bitrate) {
            return Err(invalid("unsupported audio_bitrate"));
        }
        profile.audio_bitrate = bitrate;
    }
    if let Some(fps) = request.fps_limit {
        if profile.media_type == ProfileMediaType::Audio || !FPS_OPTIONS.contains(&fps) {
            return Err(invalid("unsupported fps_limit"));
        }
        profile.fps_limit = fps;
    }
    if let Some(height) = request.max_height {
        if !(144..=4320).contains(&height) {
            return Err(invalid("max_height must be between 144 and 4320"));
        }
        if profile.media_type == ProfileMediaType::Audio {
            return Err(invalid("max_height does not apply to audio"));
        }
        profile.max_resolution = height;
    }
    if let Some(priority) = request.priority {
        profile.priority = priority;
    }
    if request.playlist {
        profile.playlist_behavior = PlaylistBehavior::DownloadAll;
    }
    Ok(profile)
}

async fn require_public_host(url: &str) -> Result<(), DownloadError> {
    let host = check_remote_url(url)?;
    let addresses = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::net::lookup_host((host.as_str(), 443)),
    )
    .await
    .map_err(|_| DownloadError::TimedOut)?
    .map_err(|_| DownloadError::Unprocessable("the host name could not be resolved".into()))?;
    let mut any = false;
    for address in addresses {
        if !is_public_ip(address.ip()) {
            return Err(DownloadError::ForbiddenDestination);
        }
        any = true;
    }
    if any {
        Ok(())
    } else {
        Err(DownloadError::Unprocessable(
            "the host name could not be resolved".into(),
        ))
    }
}

impl DownloadService {
    /// The preferences the engine is currently working with.
    pub fn settings(&self) -> clipx_core::Settings {
        self.bus.settings()
    }

    /// Where completed downloads were saved.
    pub fn completed_files(&self) -> Vec<std::path::PathBuf> {
        self.bus
            .downloads()
            .into_iter()
            .filter(|d| d.job.state == clipx_core::State::Completed)
            .flat_map(|d| {
                let items = d.job.playlist_files.into_iter().map(|item| item.file);
                std::iter::once(d.job.file).chain(items)
            })
            .filter(|file| file.is_absolute())
            .collect()
    }
}

impl Downloads for DownloadService {
    fn list(&self) -> Vec<Download> {
        self.bus.downloads()
    }

    fn get(&self, id: i64) -> Option<Download> {
        self.bus.download(id)
    }

    fn profiles(&self) -> Profiles {
        let settings = self.bus.settings();
        Profiles {
            list: settings.download_profiles,
            active: settings.active_profile_id,
        }
    }

    fn start(&self, request: NewDownload) -> DownloadFuture {
        let service = self.clone();
        Box::pin(async move { service.create(request).await })
    }

    fn cancel(&self, id: i64) -> DownloadFuture {
        let service = self.clone();
        Box::pin(async move { service.command(Command::Cancel(id)).await })
    }

    fn retry(&self, id: i64) -> DownloadFuture {
        let service = self.clone();
        Box::pin(async move { service.command(Command::Retry(id)).await })
    }

    fn search(&self, collection: Collection, filter: &FilterState, query: &str) -> Vec<Download> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        search_downloads(
            self.bus.downloads(),
            collection,
            filter,
            query,
            now,
            clipx_platform::utc_to_local_secs,
        )
    }

    fn set_favorite(&self, id: i64, favorite: bool) -> DownloadFuture {
        let service = self.clone();
        Box::pin(async move {
            service
                .command(Command::SetFavorite(id, favorite))
                .await
                .map_err(|err| match err {
                    DownloadError::Conflict(_) => DownloadError::Conflict(
                        "only completed downloads whose file exists can be favorites".into(),
                    ),
                    other => other,
                })
        })
    }

    fn remove_from_history(&self, id: i64) -> DownloadFuture {
        let service = self.clone();
        Box::pin(async move { service.command(Command::RemoveFromHistory(id)).await })
    }

    fn remove_media(&self, item: PlannedItem, removal: Removal) -> RemovalFuture {
        let requests = self.requests.clone();
        Box::pin(async move {
            let (reply, answer) = async_channel::bounded(1);
            let command = Command::RemoveMedia(Box::new(item), removal);
            requests
                .send(Request::Command(command, reply))
                .await
                .map_err(|_| RemovalError::Unavailable)?;
            match answer.recv().await {
                Ok(Ok(_)) => Ok(()),
                Ok(Err(CommandError::Removal(why))) => Err(why),
                _ => Err(RemovalError::Unavailable),
            }
        })
    }

    fn subscribe(&self) -> Box<dyn DownloadEvents> {
        self.bus.subscribe_downloads()
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn a_requested_format_reaches_the_profile() {
        let settings = Settings::default();
        let ask = |format: &str| NewDownload {
            format: Some(format.into()),
            ..Default::default()
        };
        for (format, media_type) in [
            ("flac", ProfileMediaType::Audio),
            ("wav", ProfileMediaType::Audio),
            ("mkv", ProfileMediaType::Video),
        ] {
            let profile = profile_for(&settings, &ask(format)).unwrap();
            assert_eq!(
                (profile.output_format.as_str(), profile.media_type),
                (format, media_type)
            );
        }
        assert!(profile_for(&settings, &ask("exe")).is_err());
        let conflicting = NewDownload {
            kind: Some(MediaKind::Video),
            ..ask("mp3")
        };
        assert!(profile_for(&settings, &conflicting).is_err());
        let lossless_bitrate = NewDownload {
            audio_bitrate: Some(320),
            ..ask("flac")
        };
        assert!(profile_for(&settings, &lossless_bitrate).is_err());
    }
}
