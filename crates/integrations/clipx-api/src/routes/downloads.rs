use crate::{ApiState, error::ApiError};
use axum::{
    Json,
    extract::{DefaultBodyLimit, Path, Query, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
};
use clipx_core::{
    DownloadPriority, MediaKind,
    downloads::{Download, DownloadError, NewDownload},
    library::MediaTypeFilter,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

const TAG: &str = "downloads";
const BODY_LIMIT: usize = 8 * 1024;
const DEFAULT_PAGE: usize = 100;
const MAX_PAGE: usize = 500;

pub(super) fn router() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(list, start))
        .routes(routes!(show))
        .routes(routes!(cancel))
        .routes(routes!(retry))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Queued,
    Downloading,
    Processing,
    Paused,
    Interrupted,
    Cancelled,
    Failed,
    Completed,
}

impl From<clipx_core::State> for DownloadState {
    fn from(state: clipx_core::State) -> Self {
        use clipx_core::State as S;
        match state {
            S::Queued => Self::Queued,
            S::Downloading => Self::Downloading,
            S::Processing => Self::Processing,
            S::Paused => Self::Paused,
            S::Interrupted => Self::Interrupted,
            S::Cancelled => Self::Cancelled,
            S::Failed => Self::Failed,
            S::Completed => Self::Completed,
        }
    }
}

impl From<DownloadState> for clipx_core::State {
    fn from(state: DownloadState) -> Self {
        use DownloadState as S;
        match state {
            S::Queued => Self::Queued,
            S::Downloading => Self::Downloading,
            S::Processing => Self::Processing,
            S::Paused => Self::Paused,
            S::Interrupted => Self::Interrupted,
            S::Cancelled => Self::Cancelled,
            S::Failed => Self::Failed,
            S::Completed => Self::Completed,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum MediaType {
    Video,
    Audio,
    Playlist,
    Other,
}

impl From<MediaTypeFilter> for MediaType {
    fn from(kind: MediaTypeFilter) -> Self {
        match kind {
            MediaTypeFilter::Video => Self::Video,
            MediaTypeFilter::Audio => Self::Audio,
            MediaTypeFilter::Playlist => Self::Playlist,
            MediaTypeFilter::Other => Self::Other,
        }
    }
}

/// A download to start. Only `url` is required; the rest comes from the profile.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartDownload {
    /// Public `http` or `https` address on a supported site.
    #[schema(example = "https://www.youtube.com/watch?v=jNQXAC9IVRw")]
    url: String,
    /// Id of a ClipX download profile. Defaults to the active one.
    profile_id: Option<String>,
    kind: Option<Kind>,
    /// Upper limit for video height, from 144 to 4320.
    #[schema(example = 1080)]
    max_height: Option<u32>,
    priority: Option<Priority>,
    /// Must be true to download a playlist.
    #[serde(default)]
    playlist: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProgressView {
    /// From 0 to 100.
    percent: f32,
    speed_bytes_per_second: f64,
    eta_seconds: Option<u64>,
    downloaded_bytes: Option<u64>,
    total_bytes: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DownloadView {
    /// The same id the application uses; stable across restarts.
    id: i64,
    url: String,
    name: String,
    state: DownloadState,
    kind: Kind,
    /// Chosen quality, such as `1080p`.
    quality: String,
    output_format: String,
    priority: Priority,
    progress: Option<ProgressView>,
    /// Why the download failed.
    error: Option<String>,
    /// Where the file was saved, once completed.
    file: Option<String>,
    playlist: bool,
    playlist_total: usize,
    playlist_completed: usize,
    playlist_failed: usize,
    /// Seconds until an automatic retry.
    retry_in_seconds: Option<u32>,
    /// Unix time.
    created_at: Option<i64>,
    completed_at: Option<i64>,
    media_type: MediaType,
    favorite: bool,
    /// Listed in the history.
    in_history: bool,
    /// The saved file was moved or deleted.
    file_missing: bool,
    platform: Option<String>,
    author: Option<String>,
    size_bytes: Option<u64>,
    duration_seconds: Option<u64>,
    /// Video height in pixels.
    height: Option<u32>,
}

impl From<Download> for DownloadView {
    fn from(Download { job, progress }: Download) -> Self {
        let state = DownloadState::from(job.state);
        Self {
            media_type: job.media_type().into(),
            favorite: job.favorite,
            in_history: job.in_history(),
            file_missing: job.missing(),
            platform: job.platform_name(),
            author: Some(job.meta.author.clone()).filter(|a| !a.is_empty()),
            size_bytes: job.size_bytes(),
            duration_seconds: job.meta.duration,
            height: job.video_height(),
            id: job.id,
            kind: match job.media_kind() {
                MediaKind::Audio => Kind::Audio,
                _ => Kind::Video,
            },
            priority: match job.priority {
                DownloadPriority::Low => Priority::Low,
                DownloadPriority::Normal => Priority::Normal,
                DownloadPriority::High => Priority::High,
            },
            progress: progress.map(|p| ProgressView {
                percent: (p.fraction * 100.0).clamp(0.0, 100.0),
                speed_bytes_per_second: p.speed,
                eta_seconds: p.eta,
                downloaded_bytes: p.downloaded_bytes,
                total_bytes: p.total_bytes,
            }),
            error: (!job.error.is_empty()).then(|| clipx_core::redact_sensitive(&job.error)),
            file: (state == DownloadState::Completed && !job.file.as_os_str().is_empty())
                .then(|| job.file.display().to_string()),
            url: job.url,
            name: job.name,
            state,
            quality: job.format.quality,
            output_format: job.output,
            playlist: job.playlist,
            playlist_total: if job.playlist_selected_count > 0 {
                job.playlist_selected_count
            } else {
                job.playlist_total
            },
            playlist_completed: job.playlist_done,
            playlist_failed: job.playlist_failed,
            retry_in_seconds: job.retry_in_secs,
            created_at: job.meta.created_at,
            completed_at: job.meta.completed_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DownloadList {
    pub(super) items: Vec<DownloadView>,
    /// How many downloads match, ignoring `limit` and `offset`.
    pub(super) total: usize,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    state: Option<DownloadState>,
    /// From 1 to 500; 100 by default.
    limit: Option<usize>,
    offset: Option<usize>,
}

pub(super) fn job_id(id: &str) -> Result<i64, ApiError> {
    id.parse()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| DownloadError::InvalidRequest("id must be a positive number".into()).into())
}

/// Lists downloads, newest first, including those started in the application.
#[utoipa::path(
    get,
    path = "/api/v1/downloads",
    tag = TAG,
    params(ListQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadList),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
    )
)]
async fn list(
    State(state): State<ApiState>,
    query: Result<Query<ListQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<DownloadList>, ApiError> {
    let Query(query) =
        query.map_err(|_| DownloadError::InvalidRequest("invalid query parameters".into()))?;
    let limit = query.limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(DownloadError::InvalidRequest("limit must be between 1 and 500".into()).into());
    }
    let mut all = state.downloads().list();
    if let Some(wanted) = query.state {
        all.retain(|d| DownloadState::from(d.job.state) == wanted);
    }
    let total = all.len();
    let items = all
        .into_iter()
        .skip(query.offset.unwrap_or(0))
        .take(limit)
        .map(DownloadView::from)
        .collect();
    Ok(Json(DownloadList { items, total }))
}

/// Looks up the media and adds it to the download queue.
///
/// The response arrives after the lookup, which can take several seconds.
#[utoipa::path(
    post,
    path = "/api/v1/downloads",
    tag = TAG,
    request_body = StartDownload,
    security(("bearer" = [])),
    responses(
        (status = CREATED, body = DownloadView),
        (status = BAD_REQUEST, description = "Invalid URL or option", body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = FORBIDDEN, description = "The destination is not a public address", body = crate::error::ErrorBody),
        (status = CONFLICT, description = "Already being downloaded", body = crate::error::ErrorBody),
        (status = UNSUPPORTED_MEDIA_TYPE, body = crate::error::ErrorBody),
        (status = UNPROCESSABLE_ENTITY, description = "No downloadable media", body = crate::error::ErrorBody),
        (status = TOO_MANY_REQUESTS, body = crate::error::ErrorBody),
        (status = GATEWAY_TIMEOUT, body = crate::error::ErrorBody),
    )
)]
async fn start(
    State(state): State<ApiState>,
    body: Result<Json<StartDownload>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body.map_err(ApiError::Body)?;
    let request = NewDownload {
        url: body.url,
        profile_id: body.profile_id,
        kind: body.kind.map(|k| match k {
            Kind::Video => MediaKind::Video,
            Kind::Audio => MediaKind::Audio,
        }),
        max_height: body.max_height,
        priority: body.priority.map(|p| match p {
            Priority::Low => DownloadPriority::Low,
            Priority::Normal => DownloadPriority::Normal,
            Priority::High => DownloadPriority::High,
        }),
        playlist: body.playlist,
        ..Default::default()
    };
    let download = DownloadView::from(state.downloads().start(request).await?);
    let location = format!("/api/v1/downloads/{}", download.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(download),
    ))
}

/// Returns one download.
#[utoipa::path(
    get,
    path = "/api/v1/downloads/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
    )
)]
async fn show(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    let found = state.downloads().get(job_id(&id)?);
    Ok(Json(found.ok_or(DownloadError::NotFound)?.into()))
}

/// Cancels a queued or running download, or a pending automatic retry.
#[utoipa::path(
    post,
    path = "/api/v1/downloads/{id}/cancel",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
        (status = CONFLICT, body = crate::error::ErrorBody),
    )
)]
async fn cancel(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    Ok(Json(state.downloads().cancel(job_id(&id)?).await?.into()))
}

/// Queues a paused, interrupted, failed or cancelled download again.
#[utoipa::path(
    post,
    path = "/api/v1/downloads/{id}/retry",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
        (status = CONFLICT, body = crate::error::ErrorBody),
    )
)]
async fn retry(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    Ok(Json(state.downloads().retry(job_id(&id)?).await?.into()))
}
