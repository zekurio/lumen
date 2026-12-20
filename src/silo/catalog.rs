//! Translate Silo's card, detail, season, episode and watch projections. A
//! summary is deliberately smaller than a detail and must not erase it when
//! the same title subsequently arrives through search or another shelf.

use serde::Deserialize;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{Artwork, Client, Error, Result};
use crate::model::{
    AudioTrack, Availability, CastCredit, Chapter, CrewCredit, Date, Id, Item, Kind, Library,
    LibraryKind, Marker, MediaVersion, Rating, Section, SectionType, ShowStatus, SubtitleTrack,
    UserData, VideoRange,
};
use crate::ui::picture::Picture;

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

#[derive(Deserialize)]
struct LibraryRow {
    id: String,
    name: String,
    r#type: String,
    sort_order: i32,
}

#[derive(Deserialize)]
struct Sections {
    sections: Vec<Shelf>,
}

#[derive(Deserialize)]
struct Shelf {
    id: Id,
    section_type: String,
    featured: bool,
    title: String,
    library_id: Option<Id>,
    items: Vec<Card>,
    total_count: u32,
    has_more: Option<bool>,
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
struct Card {
    content_id: Id,
    title: String,
    r#type: Option<String>,
    series_id: Option<String>,
    series_title: Option<String>,
    season_number: Option<u32>,
    episode_number: Option<u32>,
    play_content_id: Option<String>,
    year: Option<u16>,
    added_at: Option<String>,
    air_date: Option<String>,
    first_air_date: Option<String>,
    release_date: Option<String>,
    last_air_date: Option<String>,
    show_status: Option<String>,
    content_rating: Option<String>,
    overview: Option<String>,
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
    cast: Vec<CastCredit>,
    #[serde(default)]
    crew: Vec<CrewCredit>,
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
    fn build(self, art: &Artwork, seed: &str) -> MediaVersion {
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
                let mut thumbnail = Picture::still(seed);
                thumbnail.remote = c.thumbnail_url.map(|url| art.image(&url));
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
    fn build(self, library: &str, art: &Artwork, kind: Option<Kind>) -> Option<Item> {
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
        item.overview = self.overview.filter(|v| !v.is_empty());
        item.studios = self.studios;
        item.networks = self.networks;
        item.genres = self.genres;
        item.cast = self.cast;
        item.crew = self.crew;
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
                        score: if percent { n / 10. } else { n },
                    });
                }
            }
        }
        item.series_id = self.series_id;
        item.series_title = self.series_title;
        item.season_number = self.season_number;
        item.episode_number = self.episode_number;
        item.play_content_id = self.play_content_id.filter(|v| !v.is_empty());
        let poster = self.series_poster_url.or(self.poster_url);
        item.poster.remote = poster.map(|url| art.image(&url));
        let still = self.still_url.or_else(|| {
            self.backdrop_is_episode_still
                .then(|| self.backdrop_url.clone())
                .flatten()
        });
        item.still = still.map(|url| {
            let mut image = Picture::still(&self.title);
            image.remote = Some(art.image(&url));
            image
        });
        item.backdrop.remote = self
            .series_backdrop_url
            .or(self.backdrop_url)
            .map(|url| art.image(&url));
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
                let mut version = v.build(art, &self.title);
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
            .build(art, &self.title);
            version.video_range = video_range(&overlay.hdr.unwrap_or_default(), false);
            item.summary_badges = version.badges();
        }
        Some(item)
    }
}

pub struct Home {
    pub libraries: Vec<Library>,
    pub sections: Vec<Section>,
    pub items: Vec<Item>,
}

pub struct Batch {
    pub items: Vec<Item>,
    pub total: Option<u32>,
    pub next: Option<String>,
}

impl Client {
    pub fn home(&self, art: &Artwork) -> Result<Home> {
        let rows: Rows<LibraryRow> = self.get(&["user", "libraries"], &[])?;
        let libraries = rows
            .items
            .into_iter()
            .map(|row| Library {
                id: row.id,
                name: row.name,
                kind: LibraryKind::parse(&row.r#type),
                sort_order: row.sort_order.max(0) as u32,
                total_count: 0,
            })
            .collect();
        let home: Sections = self.get(
            &["home", "sections"],
            &[("poster_width", "320"), ("backdrop_width", "1280")],
        )?;
        let mut sections = Vec::new();
        let mut items = Vec::new();
        for row in home.sections {
            let section_type = match row.section_type.as_str() {
                _ if row.featured => SectionType::Featured,
                "continue_watching" => SectionType::ContinueWatching,
                "next_up" => SectionType::NextUp,
                "recently_added" => SectionType::RecentlyAdded,
                _ => SectionType::Other(row.section_type),
            };
            let mut ids = Vec::new();
            for card in row.items {
                if let Some(item) =
                    card.build(row.library_id.as_deref().unwrap_or_default(), art, None)
                {
                    ids.push(item.id.clone());
                    items.push(item);
                }
            }
            sections.push(Section {
                id: row.id,
                section_type,
                title: row.title,
                library_id: row.library_id,
                has_more: row.has_more.unwrap_or(row.total_count as usize > ids.len()),
                item_ids: ids,
            });
        }
        Ok(Home {
            libraries,
            sections,
            items,
        })
    }

    pub fn browse(
        &self,
        art: &Artwork,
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
        let library = match library {
            WATCHLIST => {
                query.push(("source", "watchlist"));
                ""
            }
            FAVOURITES => {
                query.push(("source", "favorites"));
                ""
            }
            "" => "",
            _ => {
                query.push(("library_id", library));
                library
            }
        };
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
                .filter_map(|c| c.build(library, art, None))
                .collect(),
            total: page.total,
            next,
        })
    }

    pub fn detail(&self, art: &Artwork, id: &str, library: &str) -> Result<Vec<Item>> {
        let mut query = vec![("poster_width", "500"), ("backdrop_width", "1920")];
        if !library.is_empty() {
            query.push(("library_id", library));
        }
        let card: Card = self.get(&["catalog", "items", id], &query)?;
        let root = card.build(library, art, None).ok_or(Error::Response)?;
        let mut items = Vec::new();
        if root.kind == Kind::Series {
            let seasons: Rows<Card> = self.get(&["catalog", "series", id, "seasons"], &query)?;
            for season in seasons.items {
                let mut season = season
                    .build(library, art, Some(Kind::Season))
                    .ok_or(Error::Response)?;
                season.series_id = Some(root.id.clone());
                season.series_title = Some(root.title.clone());
                items.push(season);
            }
        }
        items.push(root);
        Ok(items)
    }

    pub fn episodes(&self, art: &Artwork, season: &Item) -> Result<Vec<Item>> {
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
                let mut item = card.build(&season.library_id, art, Some(Kind::Episode))?;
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

    pub fn watch(
        &self,
        art: &Artwork,
        id: &str,
        library: &str,
        file: Option<&str>,
    ) -> Result<Item> {
        let mut query = Vec::new();
        if !library.is_empty() {
            query.push(("library_id", library));
        }
        if let Some(file) = file {
            query.push(("file_id", file));
        }
        let card: Card = self.get(&["watch", id], &query)?;
        let mut item = card.build(library, art, None).ok_or(Error::Response)?;
        if let Some(file) = file {
            let i = item
                .versions
                .iter()
                .position(|v| v.file_id == file)
                .ok_or_else(|| Error::Message("This version is no longer available.".into()))?;
            item.versions.swap(0, i);
        }
        if item.versions.is_empty() {
            return Err(Error::Message(
                "Silo has no playable file for this title.".into(),
            ));
        }
        Ok(item)
    }
}

pub const WATCHLIST: &str = "korn:watchlist";
pub const FAVOURITES: &str = "korn:favorites";

#[derive(Clone, Copy)]
pub enum Change {
    Watched(bool),
    Favourite(bool),
    Watchlist(bool),
    ClearProgress,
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
        let mut url = self.endpoint(&[])?;
        url.path_segments_mut()
            .map_err(|_| Error::Address)?
            .pop()
            .pop()
            .extend(["item", id]);
        Ok(url.into())
    }
}
