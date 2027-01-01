//! Conversion, compression and trimming of local files.

use crate::{ApiState, error::ApiError};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
};
use clipx_core::media_ops::{
    MediaError, MediaRequest, NewCompression, NewConversion, NewTrim, Operation, OperationKind,
    OperationState,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

const TAG: &str = "media";

pub(super) fn router() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(convert))
        .routes(routes!(compress))
        .routes(routes!(trim))
        .routes(routes!(list))
        .routes(routes!(show))
        .routes(routes!(cancel))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Convert,
    Compress,
    Trim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    Pending,
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl From<OperationKind> for Kind {
    fn from(kind: OperationKind) -> Self {
        match kind {
            OperationKind::Convert => Self::Convert,
            OperationKind::Compress => Self::Compress,
            OperationKind::Trim => Self::Trim,
        }
    }
}

impl From<OperationState> for RunState {
    fn from(state: OperationState) -> Self {
        use OperationState as S;
        match state {
            S::Pending => Self::Pending,
            S::Queued => Self::Queued,
            S::Running => Self::Running,
            S::Completed => Self::Completed,
            S::Failed => Self::Failed,
            S::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OperationView {
    /// `<type>-<number>`, unique while ClipX runs.
    #[schema(example = "convert-1")]
    id: String,
    #[serde(rename = "type")]
    kind: Kind,
    /// `pending` files were added in the application and not started.
    state: RunState,
    input: String,
    /// Set once completed.
    output: Option<String>,
    /// From 0 to 100.
    percent: f32,
    speed: Option<String>,
    elapsed_seconds: u64,
    eta_seconds: Option<u64>,
    error: Option<String>,
}

impl From<Operation> for OperationView {
    fn from(o: Operation) -> Self {
        Self {
            id: o.id,
            kind: o.kind.into(),
            state: o.state.into(),
            input: o.input.display().to_string(),
            output: o.output.map(|p| p.display().to_string()),
            percent: (o.progress * 100.0).clamp(0.0, 100.0),
            speed: o.speed,
            elapsed_seconds: o.elapsed_secs,
            eta_seconds: o.eta_secs,
            error: o.error.as_deref().map(clipx_core::redact_sensitive),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OperationList {
    items: Vec<OperationView>,
    total: usize,
}

/// Only `input` and `format` are required. Which other options apply depends on the
/// format.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    /// Absolute path of a video or audio file in a folder the API may read.
    input: String,
    /// `mp4`, `mkv`, `webm`, `mov`, `avi`, `mp3`, `wav`, `flac`, `aac`, `ogg`, `opus`,
    /// `gif` or `webp`.
    #[schema(example = "mp3")]
    format: String,
    /// `original`, `2160`, `1440`, `1080`, `720`, `480` or `360`.
    resolution: Option<String>,
    /// `original`, `60`, `30`, `24` or `15`.
    fps: Option<String>,
    /// One of the format's codecs, such as `auto`, `h264`, `hevc`, `vp9` or `av1`.
    video_codec: Option<String>,
    /// One of the format's codecs, such as `auto`, `aac`, `mp3` or `opus`.
    audio_codec: Option<String>,
    /// `original`, `16M`, `8M`, `4M`, `2M` or `1M`.
    video_bitrate: Option<String>,
    /// `original`, `320k`, `256k`, `192k`, `128k`, `96k` or `64k`.
    audio_bitrate: Option<String>,
    /// CRF from 0 to 51 for video (lower is better); 1 to 100 for `webp`.
    quality: Option<u32>,
    /// Copy streams without re-encoding when they are compatible.
    remux_only: Option<bool>,
    preserve_metadata: Option<bool>,
    preserve_subtitles: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Compression {
    /// Absolute path of a video or audio file in a folder the API may read.
    input: String,
    /// `quality`, `balanced` (default) or `max_compression`.
    mode: Option<String>,
    /// `auto`, `h264`, `hevc`, `av1` or `vp9`. Video only.
    video_codec: Option<String>,
    /// `original`, `8M`, `4M`, `2M`, `1M` or `500k`. Video only.
    video_bitrate: Option<String>,
    /// Aim for this size instead of a quality level. Video only.
    target_size_mb: Option<f32>,
    /// `original`, `2160`, `1440`, `1080`, `720`, `480` or `360`. Video only.
    resolution: Option<String>,
    /// `original`, `60`, `30`, `24` or `15`. Video only.
    fps: Option<String>,
    /// Video: `copy`, `auto`, `aac`, `opus`, `mp3`. Audio: `auto`, `mp3`, `aac`,
    /// `opus`, `vorbis`, `flac`.
    audio_codec: Option<String>,
    /// `original`, `320k`, `256k`, `192k`, `128k`, `96k`, `64k` or `48k`.
    audio_bitrate: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrimMethod {
    /// Re-encodes so the cut lands on the requested instants.
    #[default]
    Accurate,
    /// Copies streams; the start moves to a keyframe.
    Lossless,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Trim {
    /// Absolute path of a video or audio file in a folder the API may read.
    input: String,
    /// Seconds.
    start: f64,
    /// Seconds; after `start` and within the duration.
    end: f64,
    #[serde(default)]
    method: TrimMethod,
    /// Output file name without folder; defaults to `<input> (trim)`.
    name: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    #[serde(rename = "type")]
    #[param(rename = "type")]
    kind: Option<Kind>,
    state: Option<RunState>,
}

async fn submit(state: ApiState, request: MediaRequest) -> Result<impl IntoResponse, ApiError> {
    let operation = OperationView::from(state.media().start(request).await?);
    let location = format!("/api/v1/media/operations/{}", operation.id);
    Ok((
        StatusCode::ACCEPTED,
        [(header::LOCATION, location)],
        Json(operation),
    ))
}

/// Converts a file into the converter's output folder.
#[utoipa::path(
    post,
    path = "/api/v1/media/conversions",
    tag = TAG,
    request_body = Conversion,
    security(("bearer" = [])),
    responses(
        (status = ACCEPTED, body = OperationView),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = FORBIDDEN, description = "The file may not be read", body = crate::error::ErrorBody),
        (status = CONFLICT, description = "Already queued, or the tool is turned off", body = crate::error::ErrorBody),
        (status = UNPROCESSABLE_ENTITY, description = "Not usable media", body = crate::error::ErrorBody),
        (status = TOO_MANY_REQUESTS, body = crate::error::ErrorBody),
    )
)]
async fn convert(
    State(state): State<ApiState>,
    body: Result<Json<Conversion>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(b) = body.map_err(ApiError::Body)?;
    let request = NewConversion {
        input: b.input.into(),
        format: b.format,
        resolution: b.resolution,
        fps: b.fps,
        video_codec: b.video_codec,
        audio_codec: b.audio_codec,
        video_bitrate: b.video_bitrate,
        audio_bitrate: b.audio_bitrate,
        quality: b.quality,
        remux_only: b.remux_only,
        preserve_metadata: b.preserve_metadata,
        preserve_subtitles: b.preserve_subtitles,
    };
    submit(state, MediaRequest::Convert(request)).await
}

/// Compresses a file into the compressor's output folder.
#[utoipa::path(
    post,
    path = "/api/v1/media/compressions",
    tag = TAG,
    request_body = Compression,
    security(("bearer" = [])),
    responses(
        (status = ACCEPTED, body = OperationView),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = FORBIDDEN, body = crate::error::ErrorBody),
        (status = CONFLICT, body = crate::error::ErrorBody),
        (status = UNPROCESSABLE_ENTITY, body = crate::error::ErrorBody),
        (status = TOO_MANY_REQUESTS, body = crate::error::ErrorBody),
    )
)]
async fn compress(
    State(state): State<ApiState>,
    body: Result<Json<Compression>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(b) = body.map_err(ApiError::Body)?;
    let request = NewCompression {
        input: b.input.into(),
        mode: b.mode,
        video_codec: b.video_codec,
        video_bitrate: b.video_bitrate,
        target_size_mb: b.target_size_mb,
        resolution: b.resolution,
        fps: b.fps,
        audio_codec: b.audio_codec,
        audio_bitrate: b.audio_bitrate,
    };
    submit(state, MediaRequest::Compress(request)).await
}

/// Cuts a range out of a file into the trimmer's output folder.
#[utoipa::path(
    post,
    path = "/api/v1/media/trims",
    tag = TAG,
    request_body = Trim,
    security(("bearer" = [])),
    responses(
        (status = ACCEPTED, body = OperationView),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = FORBIDDEN, body = crate::error::ErrorBody),
        (status = CONFLICT, body = crate::error::ErrorBody),
        (status = UNPROCESSABLE_ENTITY, body = crate::error::ErrorBody),
        (status = TOO_MANY_REQUESTS, body = crate::error::ErrorBody),
    )
)]
async fn trim(
    State(state): State<ApiState>,
    body: Result<Json<Trim>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(b) = body.map_err(ApiError::Body)?;
    let request = NewTrim {
        input: b.input.into(),
        start_secs: b.start,
        end_secs: b.end,
        lossless: matches!(b.method, TrimMethod::Lossless),
        name: b.name,
    };
    submit(state, MediaRequest::Trim(request)).await
}

/// Lists media operations, including conversions and compressions added in the
/// application. The history is cleared when ClipX closes.
#[utoipa::path(
    get,
    path = "/api/v1/media/operations",
    tag = TAG,
    params(ListQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, body = OperationList),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
    )
)]
async fn list(
    State(state): State<ApiState>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<OperationList>, ApiError> {
    let Query(query) =
        query.map_err(|_| MediaError::InvalidRequest("invalid query parameters".into()))?;
    let items: Vec<OperationView> = state
        .media()
        .list()
        .into_iter()
        .map(OperationView::from)
        .filter(|o| query.kind.is_none_or(|k| o.kind == k))
        .filter(|o| query.state.is_none_or(|s| o.state == s))
        .collect();
    let total = items.len();
    Ok(Json(OperationList { items, total }))
}

/// Returns one operation.
#[utoipa::path(
    get,
    path = "/api/v1/media/operations/{id}",
    tag = TAG,
    params(("id" = String, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = OperationView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
    )
)]
async fn show(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<OperationView>, ApiError> {
    let found = state.media().get(&id);
    Ok(Json(found.ok_or(MediaError::NotFound)?.into()))
}

/// Cancels a queued or running operation.
#[utoipa::path(
    post,
    path = "/api/v1/media/operations/{id}/cancel",
    tag = TAG,
    params(("id" = String, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = OperationView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
        (status = CONFLICT, body = crate::error::ErrorBody),
    )
)]
async fn cancel(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<OperationView>, ApiError> {
    Ok(Json(state.media().cancel(id).await?.into()))
}
