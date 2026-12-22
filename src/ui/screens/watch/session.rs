//! What the player reads from the catalogue and what it writes back: which item plays, its
//! tracks and chapters, its neighbours in the series, and where playback stopped.

use crate::model::SubtitleTrackText;
use crate::model::{Availability, Catalog, Id, Item, Kind, MediaVersion, SubtitleTrack};
use crate::ui::kit::player::{Chapter, Marker, MarkerKind, Track};

/// A share of the length after which an item without a credits marker counts as played.
const PLAYED_AT: f64 = 0.9;

/// The item the id names, when the player can play it: a film or an episode the server has,
/// with a length.
pub fn playable<'a>(catalog: &'a Catalog, id: &str) -> Option<&'a Item> {
    catalog.item(id).filter(|item| {
        matches!(item.kind, Kind::Movie | Kind::Episode)
            && item.availability == Availability::Available
            && item.duration_seconds().is_some_and(|d| d > 0)
    })
}

/// The length in seconds.
pub fn duration(item: &Item) -> f64 {
    f64::from(item.duration_seconds().unwrap_or(0))
}

/// The version the player shows: the first.
pub fn version(item: &Item) -> Option<&MediaVersion> {
    item.versions.first()
}

/// Where playback starts: the resume point, else the beginning.
pub fn start(item: &Item) -> f64 {
    item.position_seconds().map_or(0.0, f64::from)
}

/// The episodes on either side of this one that the server has, in viewing order. A film has
/// none.
pub fn neighbours(catalog: &Catalog, item: &Item) -> (Option<Id>, Option<Id>) {
    let Some(series) = item.series_id.as_deref() else {
        return (None, None);
    };
    let episodes: Vec<&Item> = catalog
        .series_episodes(series)
        .into_iter()
        .filter(|e| e.availability == Availability::Available)
        .collect();
    let Some(at) = episodes.iter().position(|e| e.id == item.id) else {
        return (None, None);
    };
    let previous = at.checked_sub(1).map(|i| episodes[i].id.clone());
    let next = episodes.get(at + 1).map(|e| e.id.clone());
    (previous, next)
}

/// The audio tracks as the list shows them: "English" over "7.1 Atmos".
pub fn audio_tracks(version: Option<&MediaVersion>) -> Vec<Track> {
    let Some(v) = version else {
        return Vec::new();
    };
    v.audio_tracks
        .iter()
        .map(|a| {
            let mut label = crate::model::format::language(&a.language).to_owned();
            if let Some(title) = &a.title {
                label.push_str(", ");
                label.push_str(title);
            }
            let detail = if a.atmos {
                format!("{} Atmos", a.layout)
            } else {
                a.layout.clone()
            };
            Track::new(&label, &detail)
        })
        .collect()
}

/// Use the plan's order even if it offers no tracks. Only the offline
/// player reads the catalogue's subtitle list directly.
pub fn subtitle_tracks(
    version: Option<&MediaVersion>,
    plan: Option<&[SubtitleTrack]>,
) -> Vec<Track> {
    plan.or_else(|| version.map(|v| v.subtitle_tracks.as_slice()))
        .unwrap_or_default()
        .iter()
        .map(|s| {
            let mut track = Track::new(&s.label(), &s.format_label());
            track.unavailable = s.unavailable;
            track
        })
        .collect()
}

/// The audio track that plays first: the default one, else the first.
pub fn default_audio(version: Option<&MediaVersion>) -> usize {
    version
        .and_then(|v| v.audio_tracks.iter().position(|a| a.default))
        .unwrap_or(0)
}

/// The subtitle track that shows first: the default one, else none.
pub fn default_subtitle(version: Option<&MediaVersion>) -> Option<usize> {
    version.and_then(|v| v.subtitle_tracks.iter().position(|s| s.default))
}

pub fn chapters(version: Option<&MediaVersion>) -> Vec<Chapter> {
    version.map_or_else(Vec::new, |v| {
        v.chapters
            .iter()
            .map(|c| Chapter {
                start: f64::from(c.start_seconds),
                title: c.title.clone(),
            })
            .collect()
    })
}

pub fn markers(version: Option<&MediaVersion>) -> Vec<Marker> {
    let Some(v) = version else {
        return Vec::new();
    };
    [
        (MarkerKind::Intro, v.intro),
        (MarkerKind::Credits, v.credits),
    ]
    .into_iter()
    .filter_map(|(kind, m)| {
        m.map(|m| Marker {
            kind,
            start: f64::from(m.start),
            end: f64::from(m.end),
        })
    })
    .collect()
}

/// Whether stopping at `position` counts as watched: inside the credits when the server marks
/// them, else past nine tenths of the length.
pub fn finished(item: &Item, position: f64) -> bool {
    let length = duration(item);
    let credits = version(item)
        .and_then(|v| v.credits)
        .map(|m| f64::from(m.start));
    match credits {
        Some(start) if start > 0.0 && start < length => position >= start,
        _ => position >= length * PLAYED_AT,
    }
}

/// Writes where playback stopped into the item's user data, as Silo would after
/// `POST /api/v2/playback/stop`: near the end the item is played and loses its resume point,
/// otherwise the position becomes the resume point. The change is stamped newest, so Continue
/// watching lists the item first.
pub fn record(catalog: &mut Catalog, id: &str, position: f64) {
    let Some(item) = catalog.item(id) else {
        return;
    };
    let done = finished(item, position);
    catalog.set_progress(id, position.max(0.0).floor() as u32, done);
}
