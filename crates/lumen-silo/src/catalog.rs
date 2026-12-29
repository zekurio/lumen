//! Translate Silo's card, detail, season, episode and watch projections. A
//! summary is deliberately smaller than a detail and must not erase it when
//! the same title subsequently arrives through search or another shelf.

mod home;
pub use home::{Home, Remaining};

use serde::Deserialize;
use serde_json::json;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{Client, Error, Result};
use crate::{Change, FAVOURITES, WATCHLIST};
use lumen_catalog::{
    AudioTrack, Availability, CastCredit, Chapter, CrewCredit, Date, Filter, Id, ImageRef, Item,
    Kind, Marker, MediaVersion, PictureRef, Production, Rating, ShowStatus, Span, SubtitleTrack,
    UserData, VideoRange,
};

/// The languages of the audio tracks and of the subtitles in a list.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Languages {
    #[serde(rename = "audio_languages")]
    pub audio: Vec<String>,
    #[serde(rename = "subtitle_languages")]
    pub subtitles: Vec<String>,
}

/// The library a card belongs to and any production rule for the catalogue query.
/// The language facets take the same scope but do not accept rules.
fn scope<'a>(
    list: &'a str,
    query: &mut Vec<(&str, &'a str)>,
) -> (&'a str, Option<(Production, String)>) {
    if let Some(credit) = Production::parse(list) {
        return ("", Some(credit));
    }
    match list {
        WATCHLIST => query.push(("source", "watchlist")),
        FAVOURITES => query.push(("source", "favorites")),
        "" => {}
        _ => {
            let library = match Span::parse(list) {
                Some(span) => {
                    query.push(("type", span.kind.as_str()));
                    span.library.unwrap_or_default()
                }
                None => list,
            };
            if !library.is_empty() {
                query.push(("library_id", library));
            }
            return (library, None);
        }
    }
    ("", None)
}

#[derive(Deserialize)]
struct Rows<T> {
    items: Vec<T>,
    page: Option<Page>,
    total: Option<u32>,
}

#[derive(Deserialize)]
struct Page {
    has_more: bool,
    next_cursor: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Progress {
    played: bool,
    is_favorite: bool,
    in_watchlist: bool,
    watched_count: Option<u32>,
    unplayed_count: Option<u32>,
    position_seconds: Option<f64>,
    duration_seconds: Option<f64>,
    last_file_id: Option<Id>,
}

#[derive(Deserialize)]
struct Credit<T> {
    #[serde(flatten)]
    credit: T,
    photo_url: Option<String>,
}

#[derive(Deserialize)]
struct Card {
    content_id: Id,
    title: String,
    r#type: Option<String>,
    series_id: Option<String>,
    series_title: Option<String>,
    season_number: Option<u32>,
    episode_number: Option<u32>,
    play_content_id: Option<String>,
    tmdb_id: Option<String>,
    year: Option<u16>,
    added_at: Option<String>,
    air_date: Option<String>,
    first_air_date: Option<String>,
    release_date: Option<String>,
    last_air_date: Option<String>,
    show_status: Option<String>,
    content_rating: Option<String>,
    original_language: Option<String>,
    overview: Option<String>,
    original_title: Option<String>,
    tagline: Option<String>,
    poster_url: Option<String>,
    series_poster_url: Option<String>,
    backdrop_url: Option<String>,
    series_backdrop_url: Option<String>,
    still_url: Option<String>,
    #[serde(default)]
    backdrop_is_episode_still: bool,
    position_seconds: Option<f64>,
    duration_seconds: Option<f64>,
    progress_updated_at: Option<String>,
    runtime: Option<u32>,
    user_state: Option<Progress>,
    user_data: Option<Progress>,
    rating_imdb: Option<f32>,
    rating_tmdb: Option<f32>,
    rating_rt_critic: Option<f32>,
    #[serde(default)]
    ratings: Vec<Rating>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    studios: Vec<String>,
    #[serde(default)]
    networks: Vec<String>,
    #[serde(default)]
    cast: Vec<Credit<CastCredit>>,
    #[serde(default)]
    crew: Vec<Credit<CrewCredit>>,
    #[serde(default, alias = "files")]
    versions: Vec<Version>,
    intro: Option<Marker>,
    credits: Option<Marker>,
    overlay_summary: Option<Overlay>,
}

#[derive(Deserialize)]
struct Overlay {
    resolution: Option<String>,
    hdr: Option<String>,
    video_codec: Option<String>,
    audio: Option<String>,
    audio_channels: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Version {
    file_id: Id,
    resolution: String,
    codec_video: String,
    hdr: bool,
    #[serde(alias = "duration")]
    duration_seconds: u32,
    edition_raw: Option<String>,
    edition_key: Option<String>,
    audio_tracks: Vec<Audio>,
    subtitle_tracks: Vec<Sub>,
    video_tracks: Vec<Video>,
    chapters: Vec<Cue>,
    trickplay_available: bool,
    intro: Option<Marker>,
    credits: Option<Marker>,
    effective_audio_track_index: Option<usize>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Video {
    video_range_type: String,
    dv_config_present: bool,
    hdr10_plus: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Audio {
    language: String,
    codec: String,
    layout: String,
    channels: u8,
    profile: String,
    embedded_title: Option<String>,
    default: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Sub {
    language: String,
    codec: String,
    forced: bool,
    hearing_impaired: bool,
    external: bool,
    default: bool,
}

#[derive(Deserialize)]
struct Cue {
    index: u32,
    title: String,
    start_seconds: f32,
    end_seconds: f32,
    thumbnail_url: Option<String>,
}

fn video_range(range: &str, hdr: bool) -> VideoRange {
    match range.to_ascii_lowercase().as_str() {
        "dv" | "dolby vision" | "dolby_vision" | "dovi" => VideoRange::DolbyVision,
        "hlg" => VideoRange::Hlg,
        "hdr10+" | "hdr10plus" => VideoRange::Hdr10Plus,
        "hdr10" | "hdr" => VideoRange::Hdr10,
        _ if hdr => VideoRange::Hdr10,
        _ => VideoRange::Sdr,
    }
}

impl Version {
    fn build(self, seed: &str) -> MediaVersion {
        let range = match self.video_tracks.first() {
            Some(video) if video.dv_config_present => VideoRange::DolbyVision,
            Some(video) if video.hdr10_plus => VideoRange::Hdr10Plus,
            Some(video) => video_range(&video.video_range_type, self.hdr),
            None => video_range("", self.hdr),
        };
        let audio_tracks = self
            .audio_tracks
            .into_iter()
            .enumerate()
            .map(|(i, a)| AudioTrack {
                index: i as u32,
                language: a.language,
                codec: a.codec,
                layout: a.layout,
                channels: a.channels,
                atmos: a.profile.to_ascii_lowercase().contains("atmos"),
                title: a.embedded_title.filter(|s| !s.is_empty()),
                default: self
                    .effective_audio_track_index
                    .map_or(a.default, |index| index == i),
            })
            .collect();
        // Track.index on the wire is a stream index. The selection API uses
        // the combined inventory position, refined by the playback plan.
        let subtitle_tracks = self
            .subtitle_tracks
            .into_iter()
            .enumerate()
            .map(|(i, s)| SubtitleTrack {
                index: i as u32,
                stored_id: None,
                unavailable: false,
                language: s.language,
                codec: s.codec,
                forced: s.forced,
                hearing_impaired: s.hearing_impaired,
                external: s.external,
                default: s.default,
            })
            .collect();
        let chapters = self
            .chapters
            .into_iter()
            .map(|c| {
                let mut thumbnail = PictureRef::new(seed);
                thumbnail.remote = c.thumbnail_url.map(ImageRef::new);
                Chapter {
                    index: c.index,
                    title: c.title,
                    start_seconds: c.start_seconds,
                    end_seconds: c.end_seconds,
                    thumbnail,
                }
            })
            .collect();
        MediaVersion {
            file_id: self.file_id,
            resolution: self.resolution,
            codec_video: self.codec_video,
            video_range: range,
            duration_seconds: self.duration_seconds,
            edition: self
                .edition_raw
                .or(self.edition_key)
                .filter(|s| !s.is_empty()),
            audio_tracks,
            subtitle_tracks,
            chapters,
            trickplay_available: self.trickplay_available,
            intro: self.intro,
            credits: self.credits,
        }
    }
}

fn seconds(value: f64) -> Option<u32> {
    (value.is_finite() && value > 0.0).then(|| (value.round() as u32).max(1))
}

impl Card {
    fn build(self, library: &str, kind: Option<Kind>) -> Option<Item> {
        let kind = kind.or_else(|| self.r#type.as_deref().and_then(Kind::parse))?;
        let mut item = Item::new(&self.content_id, kind, library, &self.title);
        item.year = self.year.filter(|n| *n != 0);
        item.release_date = self
            .release_date
            .or(self.air_date)
            .or(self.first_air_date)
            .as_deref()
            .and_then(Date::parse);
        if let Some(added) = self.added_at.as_deref().and_then(Date::parse) {
            item.added_at = added;
        }
        item.show_status =
            self.show_status
                .as_deref()
                .map(|status| match status.to_lowercase().as_str() {
                    "ended" | "canceled" | "cancelled" => ShowStatus::Ended,
                    _ => ShowStatus::Continuing,
                });
        if item.show_status == Some(ShowStatus::Ended) {
            item.end_year = self
                .last_air_date
                .as_deref()
                .and_then(Date::parse)
                .map(|d| d.year);
        }
        item.content_rating = self.content_rating.filter(|v| !v.is_empty());
        item.original_language = self.original_language.filter(|v| !v.is_empty());
        item.overview = self.overview.filter(|v| !v.is_empty());
        item.original_title = self
            .original_title
            .filter(|v| !v.trim().is_empty() && !v.trim().eq_ignore_ascii_case(item.title.trim()));
        item.tagline = self.tagline.filter(|v| {
            !v.trim().is_empty() && v != &item.title && Some(v) != item.overview.as_ref()
        });
        item.studios = self.studios;
        item.networks = self.networks;
        item.genres = self.genres;
        let photo = |url: String| (!url.trim().is_empty()).then(|| ImageRef::new(url));
        item.cast = self
            .cast
            .into_iter()
            .map(|row| CastCredit {
                photo: row.photo_url.and_then(photo),
                ..row.credit
            })
            .collect();
        item.crew = self
            .crew
            .into_iter()
            .map(|row| CrewCredit {
                photo: row.photo_url.and_then(photo),
                ..row.credit
            })
            .collect();
        item.ratings = self.ratings;
        if item.ratings.is_empty() {
            for (name, value, percent) in [
                ("IMDb", self.rating_imdb, false),
                ("TMDB", self.rating_tmdb, false),
                ("RT critics", self.rating_rt_critic, true),
            ] {
                if let Some(n) = value {
                    item.ratings.push(Rating {
                        name: name.into(),
                        display: if percent {
                            format!("{n:.0}")
                        } else {
                            format!("{n:.1}")
                        },
                        score: if percent { n } else { n * 10. },
                    });
                }
            }
        }
        item.series_id = self.series_id;
        item.series_title = self.series_title;
        item.season_number = self.season_number;
        item.episode_number = self.episode_number;
        item.play_content_id = self.play_content_id.filter(|v| !v.is_empty());
        item.tmdb_id = self.tmdb_id.and_then(|id| id.parse().ok());
        let poster = self.series_poster_url.or(self.poster_url);
        item.poster.remote = poster.map(ImageRef::new);
        let still = self.still_url.or_else(|| {
            self.backdrop_is_episode_still
                .then(|| self.backdrop_url.clone())
                .flatten()
        });
        item.still = still.map(|url| {
            let mut image = PictureRef::new(&self.title);
            image.remote = Some(ImageRef::new(url));
            image
        });
        item.backdrop.remote = self
            .series_backdrop_url
            .or(self.backdrop_url)
            .map(ImageRef::new);
        let user = self.user_state.unwrap_or_default();
        let data = self.user_data.unwrap_or_default();
        item.user = UserData {
            played: user.played || data.played,
            is_favorite: user.is_favorite,
            in_watchlist: user.in_watchlist,
            watched_count: user.watched_count.or(data.watched_count),
            unplayed_count: user.unplayed_count.or(data.unplayed_count),
            position_seconds: self
                .position_seconds
                .or(data.position_seconds)
                .and_then(seconds),
            progress_updated_at: self
                .progress_updated_at
                .and_then(|s| OffsetDateTime::parse(&s, &Rfc3339).ok())
                .map(|d| d.unix_timestamp()),
        };
        item.runtime_seconds = self
            .duration_seconds
            .or(data.duration_seconds)
            .and_then(seconds)
            .or_else(|| {
                self.runtime
                    .filter(|n| *n > 0)
                    .map(|n| n.saturating_mul(60))
            });
        item.versions = self
            .versions
            .into_iter()
            .map(|v| {
                let mut version = v.build(&self.title);
                version.intro = version.intro.or(self.intro);
                version.credits = version.credits.or(self.credits);
                version
            })
            .collect();
        if let Some(last) = data.last_file_id
            && let Some(i) = item.versions.iter().position(|v| v.file_id == last)
        {
            item.versions.swap(0, i);
        }
        if item.versions.is_empty()
            && let Some(overlay) = self.overlay_summary
        {
            // Summary badges describe a title, never a playable file.
            let layout = overlay.audio_channels.unwrap_or_default();
            let audio = overlay.audio.unwrap_or_default();
            let mut version = Version {
                resolution: overlay.resolution.unwrap_or_default(),
                codec_video: overlay.video_codec.unwrap_or_default(),
                audio_tracks: vec![Audio {
                    channels: match layout.as_str() {
                        "7.1" => 8,
                        "5.1" => 6,
                        "Stereo" => 2,
                        _ => 0,
                    },
                    layout,
                    profile: audio.clone(),
                    codec: audio,
                    ..Default::default()
                }],
                ..Default::default()
            }
            .build(&self.title);
            version.video_range = video_range(&overlay.hdr.unwrap_or_default(), false);
            item.card_quality = version.quality_labels();
            item.summary_badges = version.badges();
        }
        Some(item)
    }
}

pub struct Batch {
    pub items: Vec<Item>,
    pub total: Option<u32>,
    pub next: Option<String>,
}

impl Client {
    pub fn person(&self, id: &str) -> Result<(lumen_catalog::Person, Vec<Item>)> {
        #[derive(Deserialize)]
        struct Bio {
            name: String,
            bio: Option<String>,
            birthplace: Option<String>,
            birth_date: Option<String>,
            death_date: Option<String>,
            photo_url: Option<String>,
        }
        let bio: Bio = self.get(&["catalog", "people", id], &[])?;
        let mut items = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut cursor = None::<String>;
        loop {
            let mut query = vec![
                ("source", "person"),
                ("person_id", id),
                ("poster_width", "320"),
                ("limit", "200"),
            ];
            if let Some(value) = cursor.as_deref() {
                query.push(("cursor", value));
            }
            let page: Rows<Card> = self.get(&["catalog"], &query)?;
            items.extend(page.items.into_iter().filter_map(|c| c.build("", None)));
            let Some(Page {
                has_more: true,
                next_cursor,
            }) = page.page
            else {
                break;
            };
            cursor = Some(
                next_cursor
                    .filter(|v| !v.is_empty() && seen.insert(v.clone()))
                    .ok_or(Error::Response)?,
            );
        }
        items.sort_by_key(|item| std::cmp::Reverse(item.year));
        let person = lumen_catalog::Person {
            name: bio.name,
            bio: bio.bio,
            birthplace: bio.birthplace,
            birth_date: bio.birth_date,
            death_date: bio.death_date,
            photo: bio.photo_url.filter(|v| !v.is_empty()).map(ImageRef::new),
            titles: items.iter().map(|item| item.id.clone()).collect(),
        };
        Ok((person, items))
    }

    /// One page of a library, of a personal list, or of a list that spans libraries, or of the
    /// part of one that has the tracks a [`Filter`] asks for.
    pub fn browse(
        &self,

        library: &str,
        cursor: Option<&str>,
        search: Option<&str>,
    ) -> Result<Batch> {
        let mut query = vec![
            ("limit", if search.is_some() { "10" } else { "200" }),
            ("poster_width", "320"),
            ("backdrop_width", "480"),
        ];
        if let Some(term) = search {
            query.push(("q", term));
        }
        if let Some(cursor) = cursor {
            query.push(("cursor", cursor));
        }
        let (list, audio, subtitles) = Filter::split_list(library);
        let (library, production) = scope(list, &mut query);
        // One language can have several tags on the server.
        let mut groups: Vec<_> = [("audio_language", audio), ("subtitle_language", subtitles)]
            .into_iter()
            .filter_map(|(field, tags)| {
                let rules: Vec<_> = tags?
                    .split(',')
                    .map(|tag| json!({"field": field, "op": "is", "value": tag}))
                    .collect();
                Some(json!({"match": "any", "rules": rules}))
            })
            .collect();
        if let Some((kind, name)) = production {
            let field = match kind {
                Production::Studio => "studio",
                Production::Network => "network",
            };
            groups.push(json!({
                "match": "all",
                "rules": [{"field": field, "op": "is", "value": name}],
            }));
        }
        let any = !groups.is_empty();
        let groups = json!(groups).to_string();
        if any {
            query.push(("groups", &groups));
        }
        let page: Rows<Card> = self.get(&["catalog"], &query)?;
        let next = match page.page {
            Some(Page {
                has_more: true,
                next_cursor,
            }) => Some(
                next_cursor
                    .filter(|c| !c.is_empty())
                    .ok_or(Error::Response)?,
            ),
            _ => None,
        };
        Ok(Batch {
            items: page
                .items
                .into_iter()
                .filter_map(|c| c.build(library, None))
                .collect(),
            total: page.total,
            next,
        })
    }

    /// The languages the files of a list have, as the tags the server filters by.
    pub fn languages(&self, list: &str) -> Result<Languages> {
        #[derive(Deserialize)]
        struct Facets {
            #[serde(default)]
            technical: Languages,
        }
        let mut query = Vec::new();
        scope(list, &mut query);
        let mut found = self
            .get::<Facets>(&["catalog", "filters"], &query)?
            .technical;
        // Old scans can leave behind whatever a file said.
        let is_tag = |tag: &String| {
            !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        found.audio.retain(is_tag);
        found.subtitles.retain(is_tag);
        Ok(found)
    }

    /// Recommendations are profile-scoped, may span libraries and are
    /// optional even when the title itself is accessible.
    pub fn similar(&self, id: &str) -> Result<Vec<Item>> {
        let page: Rows<Card> = self.get(
            &["recommendations", "similar", id],
            &[("poster_width", "320"), ("limit", "20")],
        )?;
        let mut seen = std::collections::HashSet::new();
        Ok(page
            .items
            .into_iter()
            .filter(|c| {
                !c.content_id.is_empty() && c.content_id != id && seen.insert(c.content_id.clone())
            })
            .filter_map(|c| c.build("", None))
            .collect())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn detail(&self, id: &str, library: &str) -> Result<Vec<Item>> {
        self.detail_with_hint(id, library, false)
    }

    /// When the caller already knows from the summary card that `id` is a series, fetch its
    /// seasons alongside the item detail to save a full network round trip.
    pub fn detail_with_hint(
        &self,

        id: &str,
        library: &str,
        known_series: bool,
    ) -> Result<Vec<Item>> {
        let mut query = vec![
            ("poster_width", "500"),
            ("backdrop_width", "1920"),
            ("photo_width", "240"),
        ];
        if !library.is_empty() {
            query.push(("library_id", library));
        }
        let (card, prefetched_seasons) = if known_series {
            std::thread::scope(|scope| {
                let item = scope.spawn(|| self.get::<Card>(&["catalog", "items", id], &query));
                let seasons = scope.spawn(|| {
                    self.get::<Rows<Card>>(&["catalog", "series", id, "seasons"], &query)
                });
                (item.join().unwrap(), Some(seasons.join().unwrap()))
            })
        } else {
            (self.get::<Card>(&["catalog", "items", id], &query), None)
        };
        let root = card?.build(library, None).ok_or(Error::Response)?;
        let mut items = Vec::new();
        if root.kind == Kind::Series {
            let seasons: Rows<Card> = match prefetched_seasons {
                Some(result) => result?,
                None => self.get(&["catalog", "series", id, "seasons"], &query)?,
            };
            for season in seasons.items {
                let mut season = season
                    .build(library, Some(Kind::Season))
                    .ok_or(Error::Response)?;
                season.series_id = Some(root.id.clone());
                season.series_title = Some(root.title.clone());
                items.push(season);
            }
        }
        items.push(root);
        Ok(items)
    }

    pub fn episodes(&self, season: &Item) -> Result<Vec<Item>> {
        let series = season.series_id.as_deref().ok_or(Error::Response)?;
        let number = season.season_number.ok_or(Error::Response)?.to_string();
        let mut query = vec![("still_width", "480")];
        if !season.library_id.is_empty() {
            query.push(("library_id", &season.library_id));
        }
        let rows: Rows<Card> = self.get(
            &["catalog", "series", series, "seasons", &number, "episodes"],
            &query,
        )?;
        let today = OffsetDateTime::now_utc().date();
        let date = Date::new(today.year() as u16, today.month() as u8, today.day());
        Ok(rows
            .items
            .into_iter()
            .filter_map(|card| {
                let mut item = card.build(&season.library_id, Some(Kind::Episode))?;
                item.series_id = Some(series.into());
                item.series_title = season.series_title.clone();
                item.season_id = Some(season.id.clone());
                if item.versions.is_empty() {
                    item.availability = if item.release_date.is_some_and(|d| d > date) {
                        Availability::Upcoming
                    } else {
                        Availability::Missing
                    };
                }
                Some(item)
            })
            .collect())
    }

    pub fn watch(&self, id: &str, library: &str, file: Option<&str>) -> Result<Item> {
        let mut query = Vec::new();
        if !library.is_empty() {
            query.push(("library_id", library));
        }
        if let Some(file) = file {
            query.push(("file_id", file));
        }
        let card: Card = self.get(&["watch", id], &query)?;
        let mut item = card.build(library, None).ok_or(Error::Response)?;
        if let Some(file) = file {
            let i = item
                .versions
                .iter()
                .position(|v| v.file_id == file)
                .ok_or(Error::Rejected(crate::Rejection::VersionGone))?;
            item.versions.swap(0, i);
        }
        if item.versions.is_empty() {
            return Err(Error::Rejected(crate::Rejection::NoFile));
        }
        Ok(item)
    }
}

impl Client {
    pub fn change(&self, id: &str, change: Change) -> Result<()> {
        use reqwest::Method;
        let (method, resource) = match change {
            Change::Watched(on) => (if on { Method::POST } else { Method::DELETE }, "watched"),
            Change::Favourite(on) => (if on { Method::PUT } else { Method::DELETE }, "favorites"),
            Change::Watchlist(on) => (if on { Method::PUT } else { Method::DELETE }, "watchlist"),
            Change::ClearProgress => {
                return self.mutate(Method::DELETE, &["progress", id, "position"], None);
            }
        };
        self.mutate(method, &[resource, id], None)
    }

    pub fn item_link(&self, id: &str) -> Result<String> {
        Ok(self.web_page(&["item", id])?.into())
    }

    /// The address of a page in Silo's web client.
    pub(crate) fn web_page(&self, path: &[&str]) -> Result<reqwest::Url> {
        let mut url = self.endpoint(&[])?;
        url.path_segments_mut()
            .map_err(|_| Error::Address)?
            .pop()
            .pop()
            .extend(path);
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::Server;

    #[test]
    fn person_loads_biography_and_all_pages_for_the_current_profile() {
        let server = Server::new(|target, headers, _| {
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("x-profile-id: viewer")
            );
            let body = if target.starts_with("/api/v2/catalog/people/actor") {
                json!({"id":"actor","name":"Alex","bio":"Writer and director.","photo_url":"/actor"})
            } else {
                assert!(target.contains("source=person") && target.contains("person_id=actor"));
                if target.contains("cursor=next") {
                    json!({"items":[{"content_id":"b","title":"Second","type":"series"}]})
                } else {
                    json!({"items":[{"content_id":"a","title":"First","type":"movie"}],"page":{"has_more":true,"next_cursor":"next"}})
                }
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        let (person, items) = client.person("actor").unwrap();
        assert_eq!(person.name, "Alex");
        assert!(person.photo.is_some());
        assert_eq!(person.titles, ["a", "b"]);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn a_list_across_libraries_asks_for_its_kind() {
        let server = Server::new(|target, _, _| {
            let has = |wanted: &str| target.contains(wanted);
            let id = match (has("type=movie"), has("library_id=7")) {
                (true, true) => "part",
                (true, false) => "all",
                (false, _) => "library",
            };
            let body = json!({"items":[{"content_id":id,"title":"Film","type":"movie"}]});
            (200, serde_json::to_vec(&body).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        let part = Span::part(lumen_catalog::MOVIES, "7");
        for (list, id, library) in [
            (lumen_catalog::MOVIES, "all", ""),
            (&part, "part", "7"),
            ("7", "library", "7"),
        ] {
            let found = client.browse(list, None, None).unwrap().items;
            assert_eq!((&*found[0].id, &*found[0].library_id), (id, library));
        }
    }

    #[test]
    fn production_credits_filter_by_exact_name_alongside_track_languages() {
        let server = Server::new(|target, _, _| {
            let url = reqwest::Url::parse(&format!("http://silo{target}")).unwrap();
            let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
            assert!(!query.contains_key("library_id"));
            if url.path().ends_with("/filters") {
                return (200, b"{}".to_vec());
            }
            let groups: serde_json::Value = serde_json::from_str(&query["groups"]).unwrap();
            let rules = groups.as_array().unwrap();
            assert_eq!(rules.len(), 2);
            assert_eq!(
                rules[0]["rules"],
                json!([{"field":"audio_language","op":"is","value":"de"}])
            );
            let rule = &rules[1]["rules"][0];
            assert_eq!(rule["op"], "is");
            assert_eq!(rule["value"], "A&B, 100%3F?");
            let page =
                json!({"items":[{"content_id":rule["field"],"title":"Film","type":"movie"}]});
            (200, serde_json::to_vec(&page).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        let filter = Filter {
            audio: Some("de".into()),
            ..Filter::default()
        };
        for (kind, field) in [
            (Production::Studio, "studio"),
            (Production::Network, "network"),
        ] {
            let list = kind.list("A&B, 100%3F?");
            client.languages(&list).unwrap();
            let page = client.browse(&filter.list(&list), None, None).unwrap();
            assert_eq!(page.items[0].id, field);
            assert!(page.items[0].library_id.is_empty());
        }
    }

    #[test]
    fn a_language_narrows_a_list_on_the_server() {
        let server = Server::new(|target, _, _| {
            let url = reqwest::Url::parse(&format!("http://silo{target}")).unwrap();
            let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
            assert_eq!(query["type"], "movie");
            assert_eq!(query["library_id"], "7");
            let body = if url.path().ends_with("/filters") {
                json!({"genres":[],"technical":{"resolutions":[],
                    "audio_languages":["de","pt-br","Deutsch (5.1)"],"subtitle_languages":["en"]}})
            } else {
                let groups: serde_json::Value = serde_json::from_str(&query["groups"]).unwrap();
                let is = |field, tag| json!({"field":field,"op":"is","value":tag});
                assert_eq!(
                    groups,
                    json!([
                        {"match":"any","rules":[is("audio_language","de"),is("audio_language","ger")]},
                        {"match":"any","rules":[is("subtitle_language","en")]},
                    ])
                );
                json!({"items":[{"content_id":"a","title":"Film","type":"movie",
                    "original_language":"ko"}]})
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        let part = Span::part(lumen_catalog::MOVIES, "7");
        let found = client.languages(&part).unwrap();
        assert_eq!(found.audio, ["de", "pt-br"]);
        assert_eq!(found.subtitles, ["en"]);
        let filter = Filter {
            audio: Some("de,ger".into()),
            subtitles: Some("en".into()),
            ..Filter::default()
        };
        let film = &client
            .browse(&filter.list(&part), None, None)
            .unwrap()
            .items[0];
        assert_eq!(film.original_language.as_deref(), Some("ko"));
        assert_eq!(film.library_id, "7");
    }

    #[test]
    fn a_title_has_portraits_and_independent_profile_recommendations() {
        let server = Server::new(|target, headers, _| {
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("x-profile-id: viewer")
            );
            let body = match target.split('?').next().unwrap() {
                "/api/v2/catalog/items/film" => {
                    assert!(target.contains("photo_width=240"));
                    json!({"content_id":"film","title":"Film","type":"movie",
                        "tagline":"At the drive-in.", "original_title":"Film",
                        "cast":[{"person_id":"actor","name":"Alex","order":1,
                            "character":"Sam", "photo_url":"/actor"}],
                        "crew":[{"person_id":"director","name":"Kim","job":"Director",
                            "photo_url":"/director"}]})
                }
                "/api/v2/recommendations/similar/film" => {
                    assert!(target.contains("poster_width=320"));
                    json!({"items":[
                        {"content_id":"film","title":"Film","type":"movie"},
                        {"content_id":"second","title":"Second","type":"movie",
                            "overlay_summary":{"resolution":"1080p","audio":"Dolby Atmos"}},
                        {"content_id":"second","title":"Second","type":"movie"},
                        {"content_id":"third","title":"Third","type":"series",
                            "overlay_summary":{"resolution":"2160p","audio":"aac"}}
                    ]})
                }
                path => panic!("unexpected fetch of {path}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);

        let detail = client.detail("film", "movies").unwrap();
        let film = &detail[0];
        assert!(film.cast[0].photo.is_some() && film.crew[0].photo.is_some());
        assert_eq!(film.cast[0].character, "Sam");
        assert_eq!(film.crew[0].job, "Director");
        assert_eq!(film.tagline.as_deref(), Some("At the drive-in."));
        assert!(film.original_title.is_none());
        let cards = client.similar("film").unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].id, "second");
        assert_eq!(cards[0].quality_labels(), ["1080P", "ATMOS"]);
        assert_eq!(cards[1].quality_labels(), ["4K", "AAC"]);
        assert!(cards.iter().all(|i| i.versions.is_empty()));
    }

    #[test]
    fn normalizes_native_scores_and_legacy_columns_on_the_same_ten_point_scale() {
        let score = |data: serde_json::Value| {
            let mut item = json!({"content_id":"movie", "type":"movie", "title":"Film"});
            item.as_object_mut()
                .unwrap()
                .extend(data.as_object().unwrap().clone());
            serde_json::from_value::<Card>(item)
                .unwrap()
                .build("", None)
                .unwrap()
                .rating()
        };
        let native = json!({"ratings":[
            {"source":"tmdb","name":"TMDB","display":"8.7","score":87.0},
            {"source":"rt_critic","name":"RT","display":"96%","score":96.0}
        ],"rating_imdb":6.2});
        assert_eq!(score(native), Some(8.7));
        assert_eq!(
            score(json!({"ratings":[{"name":"RT","display":"7%","score":7.0}]})),
            Some(0.7)
        );
        assert_eq!(score(json!({"rating_tmdb":8.7})), Some(8.7));
        assert_eq!(score(json!({"rating_rt_critic":87})), Some(8.7));
        assert_eq!(score(json!({"rating_imdb":8.7})), Some(8.7));
        assert_eq!(score(json!({})), None);
    }
}
