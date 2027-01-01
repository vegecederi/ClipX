//! Server-Sent Events for downloads and media operations.
//!
//! The stream is pulled by the connection, so a slow client only falls behind in the
//! engine's bounded backlog and is told to resynchronise; nothing waits for it.

use crate::{
    ApiState,
    auth::Revocation,
    error::ApiError,
    routes::{downloads::DownloadView, media::OperationView},
};
use axum::{
    Extension,
    extract::{Query, State, rejection::QueryRejection},
    response::sse::{Event, KeepAlive, Sse},
};
use clipx_core::{
    downloads::{
        Delivery, Download, DownloadError, DownloadEvent, DownloadEventKind, DownloadEvents,
    },
    media_ops::{MediaError, Operation, OperationDelivery, OperationEvent, OperationEvents},
};
use futures_util::{Stream, stream};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    convert::Infallible,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{OwnedSemaphorePermit, watch},
    time::Instant,
};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

pub(super) const MAX_STREAMS: usize = 16;
const MAX_IDS: usize = 100;
const HEARTBEAT: Duration = Duration::from_secs(15);
const DEFAULT_INTERVAL_MS: u64 = 500;
const INTERVAL_MS: std::ops::RangeInclusive<u64> = 100..=10_000;

pub(super) fn router() -> OpenApiRouter<ApiState> {
    OpenApiRouter::new().routes(routes!(subscribe))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    /// Current state of a filtered download or operation, sent on connection and after `resync`.
    Snapshot,
    Created,
    Progress,
    StateChanged,
    Completed,
    Cancelled,
    Failed,
    Removed,
    FavoriteAdded,
    FavoriteRemoved,
    /// Hidden from the history; the record stays in the library.
    HistoryRemoved,
    /// The name, the file or its availability changed.
    Updated,
    /// Events were discarded because the client read too slowly; reload the list.
    Resync,
}

impl From<DownloadEventKind> for EventType {
    fn from(kind: DownloadEventKind) -> Self {
        use DownloadEventKind as K;
        match kind {
            K::Created => Self::Created,
            K::Progress => Self::Progress,
            K::StateChanged => Self::StateChanged,
            K::Completed => Self::Completed,
            K::Cancelled => Self::Cancelled,
            K::Failed => Self::Failed,
            K::Removed => Self::Removed,
            K::FavoriteAdded => Self::FavoriteAdded,
            K::FavoriteRemoved => Self::FavoriteRemoved,
            K::HistoryRemoved => Self::HistoryRemoved,
            K::Updated => Self::Updated,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Resource {
    Download,
    Operation,
}

/// The JSON of every `data:` line.
#[derive(Debug, Serialize, ToSchema)]
pub struct EventPayload {
    /// Same as the SSE `event:` name.
    #[serde(rename = "type")]
    kind: EventType,
    /// What the event is about; null for `resync`.
    resource: Option<Resource>,
    /// Download id, for download events.
    id: Option<i64>,
    /// Operation id such as `convert-1`, for media events.
    operation_id: Option<String>,
    /// Unix time in milliseconds.
    timestamp_ms: u64,
    /// Present for download events other than `removed`.
    download: Option<DownloadView>,
    /// Present for media events other than `removed`.
    operation: Option<OperationView>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub struct EventQuery {
    /// Only these downloads: one id or several separated by commas, at most 100.
    id: Option<String>,
    /// Only these media operations, such as `convert-1,trim-2`, at most 100.
    operation: Option<String>,
    /// Minimum time between `progress` events of one download, 100 to 10000 ms.
    interval_ms: Option<u64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn frame(payload: EventPayload) -> Event {
    let name = serde_json::to_value(payload.kind).ok();
    let name = name.as_ref().and_then(|v| v.as_str()).unwrap_or("message");
    Event::default()
        .event(name)
        .json_data(&payload)
        .unwrap_or_else(|_| Event::default().comment("unserialisable event"))
}

fn payload(kind: EventType, resource: Option<Resource>, timestamp_ms: u64) -> EventPayload {
    EventPayload {
        kind,
        resource,
        id: None,
        operation_id: None,
        timestamp_ms,
        download: None,
        operation: None,
    }
}

fn download_frame(
    kind: EventType,
    id: i64,
    timestamp_ms: u64,
    download: Option<Download>,
) -> Event {
    frame(EventPayload {
        id: Some(id),
        download: download.map(DownloadView::from),
        ..payload(kind, Some(Resource::Download), timestamp_ms)
    })
}

fn operation_frame(kind: EventType, timestamp_ms: u64, operation: Operation) -> Event {
    frame(EventPayload {
        operation_id: Some(operation.id.clone()),
        operation: (kind != EventType::Removed).then(|| operation.into()),
        ..payload(kind, Some(Resource::Operation), timestamp_ms)
    })
}

struct Feed {
    state: ApiState,
    events: Box<dyn DownloadEvents>,
    media: Box<dyn OperationEvents>,
    closing: watch::Receiver<()>,
    /// Both filters empty means everything.
    ids: Vec<i64>,
    operations: Vec<String>,
    interval: Duration,
    /// Keyed by download id or operation id.
    last_progress: HashMap<String, Instant>,
    pending: VecDeque<Event>,
    /// Released when the client disconnects and the stream is dropped.
    _slot: OwnedSemaphorePermit,
}

impl Feed {
    fn snapshots(&mut self) {
        let downloads = self.state.downloads();
        self.pending.extend(self.ids.iter().filter_map(|&id| {
            let found = downloads.get(id)?;
            Some(download_frame(
                EventType::Snapshot,
                id,
                now_ms(),
                Some(found),
            ))
        }));
        let media = self.state.media();
        self.pending.extend(self.operations.iter().filter_map(|id| {
            let found = media.get(id)?;
            Some(operation_frame(EventType::Snapshot, now_ms(), found))
        }));
    }

    fn unfiltered(&self) -> bool {
        self.ids.is_empty() && self.operations.is_empty()
    }

    /// Whether this event is sent, given the progress rate limit.
    fn due(&mut self, kind: DownloadEventKind, key: String) -> bool {
        use DownloadEventKind as K;
        match kind {
            K::Progress => {
                let now = Instant::now();
                if self
                    .last_progress
                    .get(&key)
                    .is_some_and(|last| now.duration_since(*last) < self.interval)
                {
                    return false;
                }
                self.last_progress.insert(key, now);
            }
            K::StateChanged
            | K::Created
            | K::FavoriteAdded
            | K::FavoriteRemoved
            | K::HistoryRemoved
            | K::Updated => {}
            K::Completed | K::Cancelled | K::Failed | K::Removed => {
                self.last_progress.remove(&key);
            }
        }
        true
    }

    fn accept(&mut self, event: DownloadEvent) {
        let wanted = self.unfiltered() || self.ids.contains(&event.id);
        if wanted && self.due(event.kind, event.id.to_string()) {
            self.pending.push_back(download_frame(
                event.kind.into(),
                event.id,
                event.timestamp_ms,
                event.download,
            ));
        }
    }

    fn accept_media(&mut self, event: OperationEvent) {
        let id = &event.operation.id;
        let wanted = self.unfiltered() || self.operations.contains(id);
        if wanted && self.due(event.kind, id.clone()) {
            self.pending.push_back(operation_frame(
                event.kind.into(),
                event.timestamp_ms,
                event.operation,
            ));
        }
    }

    fn resync(&mut self) {
        self.pending
            .push_back(frame(payload(EventType::Resync, None, now_ms())));
        self.snapshots();
    }

    async fn next(&mut self) -> Option<Event> {
        loop {
            if self.closing.has_changed().unwrap_or(true) {
                return None;
            }
            if let Some(event) = self.pending.pop_front() {
                return Some(event);
            }
            tokio::select! {
                biased;
                _ = self.closing.changed() => return None,
                delivery = self.events.next() => match delivery? {
                    Delivery::Event(event) => self.accept(*event),
                    Delivery::Missed(_) => self.resync(),
                },
                delivery = self.media.next() => match delivery? {
                    OperationDelivery::Event(event) => self.accept_media(*event),
                    OperationDelivery::Missed(_) => self.resync(),
                },
            }
        }
    }
}

fn parse_ids(list: Option<&str>) -> Result<Vec<i64>, ApiError> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };
    let ids: Option<Vec<i64>> = list
        .split(',')
        .map(|id| id.parse().ok().filter(|id| *id > 0))
        .collect();
    let mut ids = ids.filter(|ids| ids.len() <= MAX_IDS).ok_or_else(|| {
        DownloadError::InvalidRequest("id must list up to 100 positive numbers".into())
    })?;
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// Streams download and media events as Server-Sent Events.
///
/// Each event has an `event:` name and one `data:` line holding the JSON payload. A
/// comment is sent every 15 seconds while nothing happens. There is no replay: after
/// reconnecting, reload the lists, or filter by `id` or `operation` to get a snapshot.
/// The stream ends when the server is turned off or the token is regenerated.
#[utoipa::path(
    get,
    path = "/api/v1/events",
    tag = "events",
    params(EventQuery),
    security(("bearer" = [])),
    responses(
        (status = OK, content_type = "text/event-stream", body = EventPayload),
        (status = BAD_REQUEST, body = crate::error::ErrorBody),
        (status = UNAUTHORIZED, body = crate::error::ErrorBody),
        (status = NOT_FOUND, description = "A filtered download or operation does not exist", body = crate::error::ErrorBody),
        (status = TOO_MANY_REQUESTS, description = "16 streams are already open", body = crate::error::ErrorBody),
    )
)]
async fn subscribe(
    State(state): State<ApiState>,
    Extension(Revocation(closing)): Extension<Revocation>,
    query: Result<Query<EventQuery>, QueryRejection>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let Query(query) =
        query.map_err(|_| DownloadError::InvalidRequest("invalid query parameters".into()))?;
    let interval = query.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS);
    if !INTERVAL_MS.contains(&interval) {
        return Err(
            DownloadError::InvalidRequest("interval_ms must be 100 to 10000".into()).into(),
        );
    }
    let ids = parse_ids(query.id.as_deref())?;
    if ids.iter().any(|&id| state.downloads().get(id).is_none()) {
        return Err(DownloadError::NotFound.into());
    }
    let operations: Vec<String> = query
        .operation
        .as_deref()
        .map(|list| list.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    if operations.len() > MAX_IDS {
        return Err(DownloadError::InvalidRequest("operation lists at most 100 ids".into()).into());
    }
    if operations.iter().any(|id| state.media().get(id).is_none()) {
        return Err(MediaError::NotFound.into());
    }
    let slot = state.stream_slot().ok_or(ApiError::TooManyStreams)?;
    let mut feed = Feed {
        closing,
        // Subscribed before the snapshot, so no change falls between the two.
        events: state.downloads().subscribe(),
        media: state.media().subscribe(),
        state,
        ids,
        operations,
        interval: Duration::from_millis(interval),
        last_progress: HashMap::new(),
        pending: VecDeque::new(),
        _slot: slot,
    };
    feed.snapshots();
    let events = stream::unfold(feed, |mut feed| async move {
        let event = feed.next().await?;
        Some((Ok(event), feed))
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::new().interval(HEARTBEAT).text("heartbeat")))
}
