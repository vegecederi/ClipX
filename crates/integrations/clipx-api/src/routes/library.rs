//! The library, its history and its favorites. All three are views of the download
//! records, so they share ids with `/api/v1/downloads`. Nothing here touches files.

use crate::{
    ApiState,
    error::ApiError,
    routes::downloads::{DownloadList, DownloadState, DownloadView, MediaType, job_id},
};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
};
use clipx_core::{
    State as JobState,
    downloads::{Download, DownloadError},
    library::{Collection, FilterState, HistoryPeriod, MediaTypeFilter, SortKey},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

const TAG: &str = "library";
const DEFAULT_PAGE: usize = 100;
const MAX_PAGE: usize = 500;
const MAX_QUERY: usize = 200;

pub(super) fn router() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new()
        .routes(routes!(library))
        .routes(routes!(record))
        .routes(routes!(history))
        .routes(routes!(history_record, remove_from_history))
        .routes(routes!(favorites))
        .routes(routes!(add_favorite, remove_favorite))
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Added,
    Name,
    Size,
    Duration,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Today,
    Yesterday,
    Last7Days,
    Last30Days,
    Earlier,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct LibraryQuery {
    /// Part of the name, ignoring case; up to 200 characters.
    q: Option<String>,
    media_type: Option<MediaType>,
    /// File extension, such as `mp4`.
    format: Option<String>,
    /// `failed` includes interrupted downloads.
    state: Option<DownloadState>,
    /// Exact platform name, as returned in `platform`.
    platform: Option<String>,
    /// Exact video height, such as `1080`.
    resolution: Option<u32>,
    /// By default the newest come first, in the order the application shows.
    sort: Option<Sort>,
    /// `desc` by default.
    order: Option<Order>,
    /// From 1 to 500; 100 by default.
    limit: Option<usize>,
    offset: Option<usize>,
}

/// `period` only makes sense for the history.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct HistoryQuery {
    q: Option<String>,
    media_type: Option<MediaType>,
    format: Option<String>,
    state: Option<DownloadState>,
    platform: Option<String>,
    resolution: Option<u32>,
    sort: Option<Sort>,
    order: Option<Order>,
    limit: Option<usize>,
    offset: Option<usize>,
    /// When the download finished, in local time.
    period: Option<Period>,
}

type Parsed<T> = Result<Query<T>, QueryRejection>;

fn parse<T>(query: Parsed<T>) -> Result<T, ApiError> {
    query
        .map(|Query(q)| q)
        .map_err(|_| DownloadError::InvalidRequest("invalid query parameters".into()).into())
}

fn page(
    state: &ApiState,
    collection: Collection,
    query: LibraryQuery,
    period: Option<Period>,
) -> Result<Json<DownloadList>, ApiError> {
    let invalid = |why: &str| ApiError::from(DownloadError::InvalidRequest(why.into()));
    let limit = query.limit.unwrap_or(DEFAULT_PAGE);
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(invalid("limit must be between 1 and 500"));
    }
    let text = query.q.unwrap_or_default().to_lowercase();
    if [Some(&text), query.format.as_ref(), query.platform.as_ref()]
        .into_iter()
        .flatten()
        .any(|value| value.chars().count() > MAX_QUERY)
    {
        return Err(invalid("text filters are limited to 200 characters"));
    }
    let filter = FilterState {
        kind: query.media_type.map(|kind| match kind {
            MediaType::Video => MediaTypeFilter::Video,
            MediaType::Audio => MediaTypeFilter::Audio,
            MediaType::Playlist => MediaTypeFilter::Playlist,
            MediaType::Other => MediaTypeFilter::Other,
        }),
        format: query.format.map(|f| f.to_ascii_lowercase()),
        state: query.state.map(JobState::from),
        platform: query.platform,
        resolution: query.resolution,
        period: match period {
            None => HistoryPeriod::All,
            Some(Period::Today) => HistoryPeriod::Today,
            Some(Period::Yesterday) => HistoryPeriod::Yesterday,
            Some(Period::Last7Days) => HistoryPeriod::Last7Days,
            Some(Period::Last30Days) => HistoryPeriod::Last30Days,
            Some(Period::Earlier) => HistoryPeriod::Earlier,
        },
        sort: match query.sort {
            None | Some(Sort::Added) => SortKey::Added,
            Some(Sort::Name) => SortKey::Name,
            Some(Sort::Size) => SortKey::Size,
            Some(Sort::Duration) => SortKey::Duration,
        },
        ascending: matches!(query.order, Some(Order::Asc)),
    };
    let found = state.downloads().search(collection, &filter, &text);
    let total = found.len();
    let items = found
        .into_iter()
        .skip(query.offset.unwrap_or(0))
        .take(limit)
        .map(DownloadView::from)
        .collect();
    Ok(Json(DownloadList { items, total }))
}

fn find(state: &ApiState, collection: Collection, id: &str) -> Result<Download, ApiError> {
    Ok(state
        .downloads()
        .get(job_id(id)?)
        .filter(|d| d.job.in_collection(collection))
        .ok_or(DownloadError::NotFound)?)
}

/// Lists every library record.
#[utoipa::path(
    get,
    path = "/api/v1/library",
    tag = TAG,
    params(LibraryQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadList),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
    )
)]
async fn library(
    State(state): State<ApiState>,
    query: Parsed<LibraryQuery>,
) -> Result<Json<DownloadList>, ApiError> {
    page(&state, Collection::All, parse(query)?, None)
}

/// Returns one library record.
#[utoipa::path(
    get,
    path = "/api/v1/library/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
    )
)]
async fn record(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    Ok(Json(find(&state, Collection::All, &id)?.into()))
}

/// Lists the history: finished, failed and cancelled downloads not removed from it.
#[utoipa::path(
    get,
    path = "/api/v1/history",
    tag = TAG,
    params(HistoryQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadList),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
    )
)]
async fn history(
    State(state): State<ApiState>,
    query: Parsed<HistoryQuery>,
) -> Result<Json<DownloadList>, ApiError> {
    let q = parse(query)?;
    let period = q.period;
    let query = LibraryQuery {
        q: q.q,
        media_type: q.media_type,
        format: q.format,
        state: q.state,
        platform: q.platform,
        resolution: q.resolution,
        sort: q.sort,
        order: q.order,
        limit: q.limit,
        offset: q.offset,
    };
    page(&state, Collection::History, query, period)
}

/// Returns one history record.
#[utoipa::path(
    get,
    path = "/api/v1/history/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
    )
)]
async fn history_record(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    Ok(Json(find(&state, Collection::History, &id)?.into()))
}

/// Removes a record from the history. The library record and the file are kept.
#[utoipa::path(
    delete,
    path = "/api/v1/history/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, description = "Not in the history", body = crate::error::ErrorBody),
        (status = CONFLICT, description = "Still queued or running", body = crate::error::ErrorBody),
    )
)]
async fn remove_from_history(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    let changed = state.downloads().remove_from_history(job_id(&id)?).await?;
    Ok(Json(changed.into()))
}

/// Lists the favorites.
#[utoipa::path(
    get,
    path = "/api/v1/favorites",
    tag = TAG,
    params(LibraryQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadList),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
    )
)]
async fn favorites(
    State(state): State<ApiState>,
    query: Parsed<LibraryQuery>,
) -> Result<Json<DownloadList>, ApiError> {
    page(&state, Collection::Favorites, parse(query)?, None)
}

/// Marks a completed download as favorite. Repeating it changes nothing.
#[utoipa::path(
    put,
    path = "/api/v1/favorites/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
        (status = CONFLICT, description = "Not completed, or the file is gone", body = crate::error::ErrorBody),
    )
)]
async fn add_favorite(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    let changed = state.downloads().set_favorite(job_id(&id)?, true).await?;
    Ok(Json(changed.into()))
}

/// Removes a favorite. Repeating it changes nothing.
#[utoipa::path(
    delete,
    path = "/api/v1/favorites/{id}",
    tag = TAG,
    params(("id" = i64, Path)),
    security(("bearer" = [])),
    responses(
        (status = OK, body = DownloadView),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, body = crate::error::ErrorBody),
    )
)]
async fn remove_favorite(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<DownloadView>, ApiError> {
    let changed = state.downloads().set_favorite(job_id(&id)?, false).await?;
    Ok(Json(changed.into()))
}
