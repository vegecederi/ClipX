//! What each library view contains and how it is filtered and ordered. The interface
//! and the local API both use these rules.

use crate::{HistoryBucket, Job, MediaKind, State, history_bucket};
use std::borrow::Borrow;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Collection {
    /// Every record, as on the Downloads page.
    #[default]
    All,
    Favorites,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SortKey {
    #[default]
    Added,
    Name,
    Size,
    Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HistoryPeriod {
    #[default]
    All,
    Today,
    Yesterday,
    Last7Days,
    Last30Days,
    Earlier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaTypeFilter {
    Video,
    Audio,
    Playlist,
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterState {
    pub kind: Option<MediaTypeFilter>,
    pub format: Option<String>,
    pub state: Option<State>,
    pub platform: Option<String>,
    pub resolution: Option<u32>,
    /// Only applies to the history.
    pub period: HistoryPeriod,
    pub sort: SortKey,
    pub ascending: bool,
}

impl FilterState {
    pub fn active_count(&self) -> usize {
        usize::from(self.kind.is_some())
            + usize::from(self.format.is_some())
            + usize::from(self.state.is_some())
            + usize::from(self.platform.is_some())
            + usize::from(self.resolution.is_some())
            + usize::from(self.period != HistoryPeriod::All)
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl Job {
    /// Whether the record is listed in the history.
    pub fn in_history(&self) -> bool {
        !self.history_hidden
            && matches!(
                self.state,
                State::Completed | State::Failed | State::Cancelled
            )
    }

    /// Only completed downloads whose file still exists can be marked as favorite.
    pub fn can_favorite(&self) -> bool {
        self.state == State::Completed && !self.missing()
    }

    pub fn media_type(&self) -> MediaTypeFilter {
        if self.playlist {
            return MediaTypeFilter::Playlist;
        }
        match self.media_kind() {
            MediaKind::Video => MediaTypeFilter::Video,
            MediaKind::Audio => MediaTypeFilter::Audio,
            MediaKind::Other => MediaTypeFilter::Other,
        }
    }

    pub fn size_bytes(&self) -> Option<u64> {
        if self.playlist && self.playlist_bytes > 0 {
            Some(self.playlist_bytes)
        } else {
            self.meta.size_bytes.or(self.format.bytes)
        }
    }

    pub fn video_height(&self) -> Option<u32> {
        self.meta
            .height
            .or_else(|| (self.format.height > 0).then_some(self.format.height))
    }

    pub fn in_collection(&self, collection: Collection) -> bool {
        match collection {
            Collection::All => true,
            Collection::Favorites => self.favorite && self.state == State::Completed,
            Collection::History => self.in_history(),
        }
    }
}

/// Positions of the matching records. They keep the given order, newest first, unless a
/// filter or sort is set. `query` is a lowercase part of the name; `to_local` turns a
/// UTC timestamp into local time, for the calendar periods.
pub fn select<T: Borrow<Job>>(
    items: &[T],
    collection: Collection,
    filter: &FilterState,
    query: &str,
    now: i64,
    to_local: impl Fn(i64) -> i64,
) -> Vec<usize> {
    let matches = |j: &Job| {
        if !j.in_collection(collection) {
            return false;
        }
        if filter.kind.is_some_and(|kind| j.media_type() != kind) {
            return false;
        }
        if let Some(format) = &filter.format
            && j.effective_extension().as_deref() != Some(format.as_str())
        {
            return false;
        }
        if let Some(state) = filter.state {
            let same = if state == State::Failed {
                matches!(j.state, State::Failed | State::Interrupted)
            } else {
                j.state == state
            };
            if !same {
                return false;
            }
        }
        if let Some(platform) = &filter.platform
            && j.platform_name().as_deref() != Some(platform.as_str())
        {
            return false;
        }
        if filter.resolution.is_some() && j.video_height() != filter.resolution {
            return false;
        }
        if collection == Collection::History && filter.period != HistoryPeriod::All {
            let timestamp = j.meta.completed_at.or(j.meta.created_at).unwrap_or(0);
            let bucket = history_bucket(to_local(timestamp), to_local(now));
            let age = now.saturating_sub(timestamp);
            let within = match filter.period {
                HistoryPeriod::All => true,
                HistoryPeriod::Today => bucket == HistoryBucket::Today,
                HistoryPeriod::Yesterday => bucket == HistoryBucket::Yesterday,
                HistoryPeriod::Last7Days => age <= 7 * 86_400,
                HistoryPeriod::Last30Days => age <= 30 * 86_400,
                HistoryPeriod::Earlier => bucket == HistoryBucket::Earlier,
            };
            if !within {
                return false;
            }
        }
        query.is_empty() || j.name.to_lowercase().contains(query)
    };
    let mut indices: Vec<usize> = (0..items.len())
        .filter(|&i| matches(items[i].borrow()))
        .collect();
    if !filter.is_default() {
        indices.sort_by(|&a, &b| {
            let (a, b): (&Job, &Job) = (items[a].borrow(), items[b].borrow());
            let order = match filter.sort {
                SortKey::Added => a
                    .meta
                    .created_at
                    .unwrap_or(a.id)
                    .cmp(&b.meta.created_at.unwrap_or(b.id)),
                SortKey::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
                SortKey::Size => a
                    .size_bytes()
                    .unwrap_or(0)
                    .cmp(&b.size_bytes().unwrap_or(0)),
                SortKey::Duration => a
                    .meta
                    .duration
                    .unwrap_or(0)
                    .cmp(&b.meta.duration.unwrap_or(0)),
            };
            if filter.ascending {
                order
            } else {
                order.reverse()
            }
        });
    }
    indices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collections_filters_and_sorting() {
        let job = |id: i64, name: &str, state, favorite, hidden| {
            let mut job = Job {
                id,
                name: name.into(),
                state,
                favorite,
                history_hidden: hidden,
                ..Default::default()
            };
            job.meta.created_at = Some(id);
            job
        };
        let jobs = [
            job(3, "Cello", State::Queued, false, false),
            job(2, "alpha", State::Completed, true, false),
            job(1, "Beta", State::Completed, false, true),
        ];
        let ids = |collection, filter: &FilterState, query: &str| {
            select(&jobs, collection, filter, query, 10, |t| t)
                .into_iter()
                .map(|i| jobs[i].id)
                .collect::<Vec<_>>()
        };
        let none = FilterState::default();
        assert_eq!(ids(Collection::All, &none, ""), [3, 2, 1]);
        assert_eq!(ids(Collection::History, &none, ""), [2]);
        assert_eq!(ids(Collection::Favorites, &none, ""), [2]);
        assert_eq!(ids(Collection::All, &none, "et"), [1]);
        let by_name = FilterState {
            sort: SortKey::Name,
            ascending: true,
            ..Default::default()
        };
        assert_eq!(ids(Collection::All, &by_name, ""), [2, 1, 3]);
    }
}
