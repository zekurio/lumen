//! What Lumen shows, shaped after Silo's `/api/v2` responses.
//!
//! Every type here is plain owned data. A view reads it through [`Catalog`], which answers the
//! questions a screen asks so the view never joins anything itself. Field names follow Silo's
//! schemas where they read well in Rust. Silo fills a signed-in catalogue.
//! [`fixtures::catalog`] supplies the sample and headless scenes.

mod catalog;
#[cfg(any(debug_assertions, test))]
pub mod fixtures;
pub mod format;

use std::collections::HashMap;

pub use catalog::{Catalog, HomeSection};

use crate::i18n::{self, tr, trf};
use crate::ui::picture::Picture;

/// A Silo id, such as `content_id` or a library's `id`. Ids are opaque strings.
pub type Id = String;

/// A calendar date. Silo sends dates as ISO strings such as `2023-02-21`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub const fn new(year: u16, month: u8, day: u8) -> Self {
        Date { year, month, day }
    }

    /// Reads the date at the start of an ISO string, so `2023-02-21T20:00:00Z` works too.
    pub fn parse(s: &str) -> Option<Self> {
        let year = s.get(0..4)?.parse().ok()?;
        let month: u8 = s.get(5..7)?.parse().ok()?;
        let day: u8 = s.get(8..10)?.parse().ok()?;
        if s.get(4..5)? != "-" || s.get(7..8)? != "-" || !(1..=12).contains(&month) {
            return None;
        }
        if !(1..=31).contains(&day) {
            return None;
        }
        Some(Date { year, month, day })
    }
}

/// A wall clock time, for "Ends at 22:14".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay {
    pub hour: u8,
    pub minute: u8,
}

impl TimeOfDay {
    pub const fn new(hour: u8, minute: u8) -> Self {
        TimeOfDay { hour, minute }
    }
}

/// What kind of thing an item is. Silo's `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Movie,
    Series,
    Season,
    Episode,
    Audiobook,
    Ebook,
    Podcast,
    Manga,
}

impl Kind {
    /// Silo's spelling of the kind.
    #[cfg(any(debug_assertions, test))]
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Series => "series",
            Kind::Season => "season",
            Kind::Episode => "episode",
            Kind::Audiobook => "audiobook",
            Kind::Ebook => "ebook",
            Kind::Podcast => "podcast",
            Kind::Manga => "manga",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "movie" => Kind::Movie,
            "series" => Kind::Series,
            "season" => Kind::Season,
            "episode" => Kind::Episode,
            "audiobook" => Kind::Audiobook,
            "ebook" => Kind::Ebook,
            "podcast" => Kind::Podcast,
            "manga" => Kind::Manga,
            _ => return None,
        })
    }

    /// True for what a library lists at its top level: not seasons and not episodes.
    pub fn is_top_level(self) -> bool {
        !matches!(self, Kind::Season | Kind::Episode)
    }

    /// True for what plays as video.
    pub fn is_video(self) -> bool {
        matches!(
            self,
            Kind::Movie | Kind::Series | Kind::Season | Kind::Episode
        )
    }
}

/// What a library holds. Silo's `Library.type`, which the server still treats as free form.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LibraryKind {
    Movies,
    Series,
    Mixed,
    Audiobooks,
    Ebooks,
    Podcasts,
    Manga,
    /// A kind this client does not know yet.
    Other(String),
}

impl LibraryKind {
    pub fn parse(s: &str) -> Self {
        match s {
            "movies" => LibraryKind::Movies,
            "series" => LibraryKind::Series,
            "mixed" => LibraryKind::Mixed,
            "audiobooks" => LibraryKind::Audiobooks,
            "ebooks" => LibraryKind::Ebooks,
            "podcasts" => LibraryKind::Podcasts,
            "manga" => LibraryKind::Manga,
            other => LibraryKind::Other(other.to_owned()),
        }
    }
}

/// One library, as `GET /api/v2/libraries` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub id: Id,
    /// The name the header shows, such as "Movies".
    pub name: String,
    pub kind: LibraryKind,
    /// The server's order. The header lists libraries by it, lowest first.
    pub sort_order: u32,
    /// How many top-level items the library holds, from Silo's paginated total. It is right
    /// before the grid has loaded past the first page, so it can exceed what the catalogue holds.
    pub total_count: u32,
}

/// Whether a series still airs. Silo's `show_status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowStatus {
    Continuing,
    Ended,
}

/// Whether an episode can be played. Silo lists missing and future episodes separately from
/// the ones on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Availability {
    /// On the server and playable.
    Available,
    /// Announced and not aired yet. The row reads "Airs 14 March".
    Upcoming,
    /// Aired but not on the server.
    Missing,
}

/// One external rating. Silo's `CatalogRating`, which it sends in display order.
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Rating {
    /// The source as the page names it, such as "IMDb" or "RT critics".
    pub name: String,
    /// The number as the page shows it, such as "8.4" or "93".
    pub display: String,
    /// The source-independent score Silo sends, on a scale of 0 to 100.
    pub score: f32,
}

#[derive(Default)]
pub struct Person {
    pub name: String,
    pub bio: Option<String>,
    pub birthplace: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub photo: Option<crate::backend::Image>,
    pub titles: Vec<Id>,
}

/// One person in the cast. Silo's `CastCredit`.
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub struct CastCredit {
    #[serde(default)]
    pub person_id: Id,
    pub name: String,
    pub character: String,
    #[serde(skip)]
    pub photo: Option<crate::backend::Image>,
    /// Billing order, lowest first.
    pub order: u32,
}

/// One person in the crew. Silo's `CrewCredit`.
#[derive(serde::Deserialize, Clone, Debug, PartialEq)]
pub struct CrewCredit {
    #[serde(default)]
    pub person_id: Id,
    pub name: String,
    #[serde(skip)]
    pub photo: Option<crate::backend::Image>,
    /// The job as Silo spells it, such as "Creator", "Director" or "Original Music Composer".
    pub job: String,
}

/// What the profile has done with an item. Silo's `user_state` with `position_seconds` and
/// `progress_updated_at`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserData {
    /// Watched, read or heard to the end. A watched item carries the grain.
    pub played: bool,
    /// Where playback stopped. Only meaningful while `played` is false.
    pub position_seconds: Option<u32>,
    /// When the position or the played mark last changed, as Unix seconds. Orders the
    /// continue watching shelf.
    pub progress_updated_at: Option<i64>,
    pub is_favorite: bool,
    pub in_watchlist: bool,
    /// For a series or a season: how many episodes are not played yet. The tile shows it.
    pub unplayed_count: Option<u32>,
    /// For a series or a season: how many episodes are played.
    pub watched_count: Option<u32>,
}

/// A stretch of the timeline Silo marks, such as the intro. Silo's `Marker`.
#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    #[serde(alias = "start_seconds")]
    pub start: f32,
    #[serde(alias = "end_seconds")]
    pub end: f32,
}

/// One chapter. Silo's `VersionChapter`. The seek bar draws a tick at each start but the first.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub index: u32,
    pub title: String,
    pub start_seconds: f32,
    pub end_seconds: f32,
    /// What the seek preview shows inside this chapter.
    pub thumbnail: Picture,
}

/// How a video track is graded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoRange {
    Sdr,
    Hdr10,
    Hdr10Plus,
    Hlg,
    DolbyVision,
}

/// One audio track. Silo's `AudioTrack`.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioTrack {
    pub index: u32,
    /// ISO 639-2 code, such as `eng` or `deu`.
    pub language: String,
    /// Codec as FFmpeg names it, such as `truehd`, `eac3` or `aac`.
    pub codec: String,
    /// Channel layout as the menu shows it, such as "7.1", "5.1" or "Stereo".
    pub layout: String,
    pub channels: u8,
    /// Carries Dolby Atmos. Silo puts this in the track's `profile`.
    pub atmos: bool,
    /// A name the file gives the track, such as "Commentary".
    pub title: Option<String>,
    pub default: bool,
}

/// One subtitle track. Silo's `VersionSubtitleTrack`.
#[derive(Clone, Debug, PartialEq)]
pub struct SubtitleTrack {
    pub index: u32,
    /// Stable if the server renumbers the downloaded tracks during a replan.
    pub stored_id: Option<Id>,
    pub unavailable: bool,
    /// ISO 639-2 code, such as `eng` or `deu`.
    pub language: String,
    /// Codec as FFmpeg names it, such as `subrip`, `hdmv_pgs_subtitle` or `ass`.
    pub codec: String,
    pub forced: bool,
    pub hearing_impaired: bool,
    /// A sidecar file rather than a track inside the container.
    pub external: bool,
    pub default: bool,
}

/// One file of an item. Silo's `FileVersion`, which lists versions in the server's preference
/// order, so the first is the one "Your version" shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaVersion {
    pub file_id: Id,
    /// Such as "2160p", "1080p" or "720p".
    pub resolution: String,
    /// Codec as FFmpeg names it, such as `hevc`, `h264` or `av1`.
    pub codec_video: String,
    pub video_range: VideoRange,
    pub duration_seconds: u32,
    /// An edition such as "Director's cut".
    pub edition: Option<String>,
    pub audio_tracks: Vec<AudioTrack>,
    pub subtitle_tracks: Vec<SubtitleTrack>,
    pub chapters: Vec<Chapter>,
    pub trickplay_available: bool,
    pub intro: Option<Marker>,
    pub credits: Option<Marker>,
}

/// A technical badge, the capitals on a tile or a hero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Badge {
    /// 2160p.
    Uhd,
    Hdr,
    DolbyVision,
    Atmos,
    Surround71,
    Surround51,
}

impl Badge {
    /// The text on the badge, such as "4K".
    pub fn label(self) -> &'static str {
        match self {
            Badge::Uhd => "4K",
            Badge::Hdr => "HDR",
            Badge::DolbyVision => "DV",
            Badge::Atmos => "ATMOS",
            Badge::Surround71 => "7.1",
            Badge::Surround51 => "5.1",
        }
    }
}

/// How the server decided to play a file. The player's pill names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayMethod {
    DirectPlay,
    DirectStream,
    Transcode,
}

impl PlayMethod {
    /// The playback method shown in the video quality menu.
    pub fn label(self) -> &'static str {
        match self {
            PlayMethod::DirectPlay => tr("method.direct_play"),
            PlayMethod::DirectStream => tr("method.direct_stream"),
            PlayMethod::Transcode => tr("method.transcode"),
        }
    }

    /// "Direct play on this device", as the version card reads.
    #[cfg(test)]
    pub fn on_this_device(self) -> String {
        format!("{} on this device", self.label())
    }
}

/// One film, series, season, episode, book or show. Silo's `CatalogItem` and
/// `CatalogItemDetail`, with seasons and episodes folded in so every item resolves by id.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Silo's `content_id`.
    pub id: Id,
    pub kind: Kind,
    pub library_id: Id,
    /// For an episode, its own title, such as "The Breakwater". For a season, "Season 2".
    pub title: String,
    /// What title sorting uses, such as "Long Harvest" for "The Long Harvest".
    pub sort_title: String,
    /// Pre-lowercased titles for allocation-free sorting and search.
    pub(crate) title_lower: String,
    pub(crate) sort_title_lower: String,
    /// The release year. `None` when the server does not know it.
    pub year: Option<u16>,
    /// The year of the last episode, for a series.
    pub end_year: Option<u16>,
    /// Release date for a film, air date for an episode.
    pub release_date: Option<Date>,
    pub added_at: Date,
    /// Length in seconds. Silo sends minutes as `runtime` and seconds per version.
    pub runtime_seconds: Option<u32>,
    /// Such as "FSK 12".
    pub content_rating: Option<String>,
    pub genres: Vec<String>,
    /// The synopsis.
    pub overview: Option<String>,
    pub original_title: Option<String>,
    pub tagline: Option<String>,
    pub ratings: Vec<Rating>,
    pub studios: Vec<String>,
    pub networks: Vec<String>,
    pub cast: Vec<CastCredit>,
    pub crew: Vec<CrewCredit>,
    pub show_status: Option<ShowStatus>,
    pub availability: Availability,
    /// Portrait artwork. Carries the title.
    pub poster: Picture,
    /// Landscape artwork without lettering. An episode carries its series' backdrop, as Silo's
    /// `series_backdrop_url`, so a shelf tile for it shows the series.
    pub backdrop: Picture,
    /// An episode's own frame. `None` until the server has one.
    pub still: Option<Picture>,
    pub series_id: Option<Id>,
    pub series_title: Option<String>,
    /// For a season or an episode. Season 0 is the specials.
    pub season_number: Option<u32>,
    pub episode_number: Option<u32>,
    /// For an episode, the id of its season.
    pub season_id: Option<Id>,
    /// What Silo picked for a series, even before its episodes are fetched.
    pub play_content_id: Option<Id>,
    pub user: UserData,
    pub summary_badges: Vec<Badge>,
    /// Resolution and audio from Silo's card projection, before files load.
    pub card_quality: Vec<String>,
    pub versions: Vec<MediaVersion>,
}

impl Item {
    /// A blank item of a kind. Fixtures and clients fill in the rest.
    pub fn new(id: &str, kind: Kind, library_id: &str, title: &str) -> Self {
        let sort = sort_title(title);
        let title_lower = title.to_lowercase();
        let sort_title_lower = sort.to_lowercase();
        Item {
            id: id.to_owned(),
            kind,
            library_id: library_id.to_owned(),
            title: title.to_owned(),
            sort_title: sort,
            title_lower,
            sort_title_lower,
            year: None,
            end_year: None,
            release_date: None,
            added_at: Date::new(2000, 1, 1),
            runtime_seconds: None,
            content_rating: None,
            genres: Vec::new(),
            overview: None,
            original_title: None,
            tagline: None,
            ratings: Vec::new(),
            studios: Vec::new(),
            networks: Vec::new(),
            cast: Vec::new(),
            crew: Vec::new(),
            show_status: None,
            availability: Availability::Available,
            poster: Picture::poster(title),
            backdrop: Picture::still(title),
            still: None,
            series_id: None,
            series_title: None,
            season_number: None,
            episode_number: None,
            season_id: None,
            play_content_id: None,
            user: UserData::default(),
            summary_badges: Vec::new(),
            card_quality: Vec::new(),
            versions: Vec::new(),
        }
    }

    /// The name a tile or a hero leads with: the series for an episode, the title otherwise.
    pub fn heading(&self) -> &str {
        match (self.kind, &self.series_title) {
            (Kind::Episode | Kind::Season, Some(series)) => series,
            _ => &self.title,
        }
    }

    /// "S2 E7" for an episode.
    pub fn episode_code(&self) -> Option<String> {
        Some(format::episode_code(
            self.season_number?,
            self.episode_number?,
        ))
    }

    /// The length, from the item or else from its first version.
    pub fn duration_seconds(&self) -> Option<u32> {
        self.versions
            .first()
            .map(|v| v.duration_seconds)
            .filter(|n| *n > 0)
            .or(self.runtime_seconds)
    }

    /// Where playback stopped, when it stopped part way.
    pub fn position_seconds(&self) -> Option<u32> {
        match self.user.position_seconds {
            Some(p) if p > 0 && !self.user.played => Some(p),
            _ => None,
        }
    }

    /// How far playback got, from 0 to 1. `None` when not started or already played.
    pub fn progress(&self) -> Option<f32> {
        let pos = self.position_seconds()?;
        let len = self.duration_seconds()?.max(1);
        Some((pos as f32 / len as f32).clamp(0.0, 1.0))
    }

    /// Seconds left to play, when playback stopped part way.
    pub fn remaining_seconds(&self) -> Option<u32> {
        let pos = self.position_seconds()?;
        Some(self.duration_seconds()?.saturating_sub(pos))
    }

    pub fn is_played(&self) -> bool {
        self.user.played
    }

    pub fn is_in_progress(&self) -> bool {
        self.position_seconds().is_some()
    }

    /// The technical badges of the preferred version, in display order.
    // No view uses this yet.
    #[allow(dead_code)]
    pub fn badges(&self) -> Vec<Badge> {
        self.versions
            .first()
            .map(MediaVersion::badges)
            .unwrap_or_else(|| self.summary_badges.clone())
    }

    /// True when the preferred version is 2160p. The one badge the library grid always shows.
    pub fn is_uhd(&self) -> bool {
        self.versions.first().map_or_else(
            || self.summary_badges.contains(&Badge::Uhd),
            MediaVersion::is_uhd,
        )
    }

    pub fn quality_labels(&self) -> Vec<String> {
        self.versions
            .first()
            .map(MediaVersion::quality_labels)
            .filter(|labels| !labels.is_empty())
            .unwrap_or_else(|| self.card_quality.clone())
    }

    /// Silo orders the sources by preference. Show the first valid score
    /// on a ten-point scale, irrespective of how its provider formats it.
    pub fn rating(&self) -> Option<f32> {
        self.ratings
            .iter()
            .map(|r| r.score)
            .find(|score| (0.0..=100.0).contains(score))
            .map(|score| score / 10.)
    }

    /// The line under a continue watching tile: "S1 E4, 31 min left", "1 h 12 min left" or
    /// "Next up: S3 E1".
    #[cfg(test)]
    pub fn continue_line(&self) -> String {
        match (self.remaining_seconds(), self.episode_code()) {
            (Some(left), Some(code)) => format!("{code}, {}", format::remaining(left)),
            (Some(left), None) => format::remaining(left),
            (None, Some(code)) => format!("Next up: {code}"),
            (None, None) => String::new(),
        }
    }

    /// The button that plays an episode: "Resume S2 E7" or "Play S2 E8".
    pub fn play_label(&self) -> String {
        match (self.is_in_progress(), self.episode_code()) {
            (true, Some(code)) => trf!("item.resume_code", code),
            (false, Some(code)) => trf!("item.play_code", code),
            (true, None) => tr("common.resume").to_owned(),
            (false, None) => tr("common.play").to_owned(),
        }
    }

    /// The player's second line: "S2 E7, The Breakwater".
    pub fn player_subtitle(&self) -> Option<String> {
        Some(format!("{}, {}", self.episode_code()?, self.title))
    }

    /// The hero's episode line: "Season 2, episode 7".
    pub fn episode_long(&self) -> Option<String> {
        Some(format::episode_long(
            self.season_number?,
            self.episode_number?,
        ))
    }

    /// The trailing line of an episode row: "49 min", "18 min left" or "Airs 14 March".
    pub fn row_length(&self) -> String {
        match self.availability {
            Availability::Upcoming => self
                .release_date
                .map(format::airs)
                .unwrap_or_else(|| tr("item.coming_soon").to_owned()),
            Availability::Missing => tr("item.missing").to_owned(),
            Availability::Available => match (self.remaining_seconds(), self.duration_seconds()) {
                (Some(left), _) => format::remaining(left),
                (None, Some(len)) => format::runtime(len),
                (None, None) => String::new(),
            },
        }
    }

    /// The air or release date as an episode row writes it: "21 Feb 2023". `None` for an
    /// upcoming episode, whose date is already in `row_length`.
    pub fn row_date(&self) -> Option<String> {
        if self.availability == Availability::Upcoming {
            return None;
        }
        self.release_date.map(format::date)
    }
}

impl MediaVersion {
    /// A pair of short labels for artwork. A stereo track can still
    /// identify its codec even when there is no surround badge.
    pub fn quality_labels(&self) -> Vec<String> {
        let sound = self
            .audio_tracks
            .iter()
            .find(|a| a.default)
            .or_else(|| self.audio_tracks.first())
            .map(|a| {
                if a.atmos {
                    "ATMOS".to_owned()
                } else {
                    format::audio_codec(&a.codec)
                }
            })
            .unwrap_or_default();
        let resolution = if self.resolution == "2160p" {
            "4K"
        } else {
            &self.resolution
        };
        [resolution, sound.as_str()]
            .into_iter()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("unknown"))
            .map(str::to_uppercase)
            .collect()
    }

    /// The same edition and video description in the card and the picker.
    pub fn label(&self) -> String {
        match &self.edition {
            Some(edition) => format!("{edition}, {}", self.video_label()),
            None => self.video_label(),
        }
    }

    pub fn is_uhd(&self) -> bool {
        self.resolution == "2160p" || self.resolution == "4320p"
    }

    /// The technical badges in display order: resolution, range, then sound.
    pub fn badges(&self) -> Vec<Badge> {
        let mut out = Vec::new();
        if self.is_uhd() {
            out.push(Badge::Uhd);
        }
        match self.video_range {
            VideoRange::DolbyVision => out.push(Badge::DolbyVision),
            VideoRange::Hdr10 | VideoRange::Hdr10Plus | VideoRange::Hlg => out.push(Badge::Hdr),
            VideoRange::Sdr => {}
        }
        if let Some(audio) = self.audio_tracks.iter().find(|a| a.default) {
            if audio.atmos {
                out.push(Badge::Atmos);
            } else if audio.channels >= 8 {
                out.push(Badge::Surround71);
            } else if audio.channels >= 6 {
                out.push(Badge::Surround51);
            }
        }
        out
    }

    /// "2160p Dolby Vision, HEVC".
    pub fn video_label(&self) -> String {
        let range = match self.video_range {
            VideoRange::Sdr => "",
            VideoRange::Hdr10 => " HDR10",
            VideoRange::Hdr10Plus => " HDR10+",
            VideoRange::Hlg => " HLG",
            VideoRange::DolbyVision => " Dolby Vision",
        };
        format!(
            "{}{range}, {}",
            self.resolution,
            format::video_codec(&self.codec_video)
        )
    }

    /// The default audio track, or the first.
    pub fn default_audio(&self) -> Option<&AudioTrack> {
        self.audio_tracks
            .iter()
            .find(|a| a.default)
            .or(self.audio_tracks.first())
    }

    /// "Subtitles: English, Deutsch", each language once, in track order.
    pub fn subtitles_line(&self) -> Option<String> {
        let mut langs: Vec<&str> = Vec::new();
        for track in &self.subtitle_tracks {
            let name = format::language(&track.language);
            if !langs.contains(&name) {
                langs.push(name);
            }
        }
        (!langs.is_empty()).then(|| trf!("item.subtitles", languages = langs.join(", ")))
    }

    /// The chapter that holds a moment of the timeline.
    pub fn chapter_at(&self, seconds: f32) -> Option<&Chapter> {
        self.chapters
            .iter()
            .rev()
            .find(|c| c.start_seconds <= seconds)
    }

    /// Where the seek bar draws chapter ticks, as fractions of the length. The first chapter
    /// starts at zero and draws none.
    // No view uses this yet.
    #[allow(dead_code)]
    pub fn chapter_ticks(&self) -> Vec<f32> {
        let len = self.duration_seconds.max(1) as f32;
        self.chapters
            .iter()
            .filter(|c| c.start_seconds > 0.0)
            .map(|c| c.start_seconds / len)
            .collect()
    }
}

impl AudioTrack {
    /// "TrueHD 7.1 Atmos, English", as the version card and the audio menu write it.
    pub fn label(&self) -> String {
        let atmos = if self.atmos { " Atmos" } else { "" };
        let mut out = format!(
            "{} {}{atmos}, {}",
            format::audio_codec(&self.codec),
            self.layout,
            format::language(&self.language)
        );
        if let Some(title) = &self.title {
            out.push_str(", ");
            out.push_str(title);
        }
        out
    }
}

impl SubtitleTrack {
    /// "English", "English SDH" or "Deutsch (forced)", as the subtitle menu writes it.
    pub fn label(&self) -> String {
        let mut out = format::language(&self.language).to_owned();
        if self.hearing_impaired {
            out.push_str(" SDH");
        }
        if self.forced {
            out = trf!("item.forced", language = out);
        }
        out
    }

    /// "SRT" or "PGS", the format at the end of a subtitle menu row.
    pub fn format_label(&self) -> String {
        format::subtitle_codec(&self.codec)
    }
}

/// What kind of row Silo sends. `section_type` in Silo, whose set grows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SectionType {
    /// Shown as the hero. Silo marks it `featured`.
    Featured,
    ContinueWatching,
    NextUp,
    RecentlyAdded,
    /// A recipe this client does not know. Shown as a plain shelf.
    Other(String),
}

/// One home row. Silo's `Section`. Items are ids, resolved by [`Catalog::home`].
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub id: Id,
    pub section_type: SectionType,
    /// The heading in the server's words, such as "Recently added in Movies".
    pub title: String,
    /// Names the heading in Silo's translation catalogue, with the values it needs. `None` for
    /// a heading someone typed.
    pub title_key: Option<(String, HashMap<String, String>)>,
    /// The library the row belongs to. The heading then offers "See all".
    pub library_id: Option<Id>,
    pub item_ids: Vec<Id>,
    /// More items exist than the row carries.
    pub has_more: bool,
}

impl Section {
    /// The heading in the window's language, or in the server's words without a translation.
    pub fn heading(&self) -> String {
        self.title_key
            .as_ref()
            .and_then(|(key, values)| i18n::keyed(key, values))
            .unwrap_or_else(|| self.title.clone())
    }
}

/// One profile on the account. Silo's `Profile`.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: Id,
    pub name: String,
    /// The preset or uploaded image returned by Silo, relative to the server.
    pub avatar_url: Option<String>,
    /// The avatar colour as an OKLCH hue in degrees. The view picks lightness and chroma from
    /// the theme, so the colour fits both modes.
    pub hue: f32,
    pub is_primary: bool,
    pub is_child: bool,
    pub has_pin: bool,
}

impl Profile {
    /// The letters on the avatar: "LH" for "Lena Hartwig", "K" for "Kids".
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// How a library grid is sorted. The sort menu's first group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortBy {
    #[default]
    DateAdded,
    Title,
    ReleaseDate,
    Rating,
    Runtime,
    /// A shuffle that stays put until the seed changes.
    Random,
}

impl SortBy {
    pub const ALL: [SortBy; 6] = [
        SortBy::DateAdded,
        SortBy::Title,
        SortBy::ReleaseDate,
        SortBy::Rating,
        SortBy::Runtime,
        SortBy::Random,
    ];

    /// The menu item, such as "Date added".
    pub fn label(self) -> &'static str {
        match self {
            SortBy::DateAdded => tr("sort.added"),
            SortBy::Title => tr("sort.title"),
            SortBy::ReleaseDate => tr("sort.release"),
            SortBy::Rating => tr("sort.rating"),
            SortBy::Runtime => tr("sort.runtime"),
            SortBy::Random => tr("sort.random"),
        }
    }

    /// The direction a new sort starts in: newest, best and longest first, titles A to Z.
    pub fn default_order(self) -> SortOrder {
        match self {
            SortBy::Title => SortOrder::Ascending,
            _ => SortOrder::Descending,
        }
    }

    /// Whether the menu offers a direction. Random has none.
    pub fn has_order(self) -> bool {
        self != SortBy::Random
    }
}

/// The sort menu's second group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortOrder {
    Ascending,
    #[default]
    Descending,
}

impl SortOrder {
    /// The menu item for this direction under a sort, such as "Newest first" or "A to Z".
    pub fn label(self, by: SortBy) -> &'static str {
        use SortOrder::*;
        match (by, self) {
            (SortBy::Title, Ascending) => tr("sort.title_up"),
            (SortBy::Title, Descending) => tr("sort.title_down"),
            (SortBy::Rating, Descending) => tr("sort.rating_down"),
            (SortBy::Rating, Ascending) => tr("sort.rating_up"),
            (SortBy::Runtime, Descending) => tr("sort.runtime_down"),
            (SortBy::Runtime, Ascending) => tr("sort.runtime_up"),
            (_, Descending) => tr("sort.newest"),
            (_, Ascending) => tr("sort.oldest"),
        }
    }
}

/// The library bar's chips. Empty means everything.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Leave out what is played.
    pub unwatched: bool,
    /// Only 2160p.
    pub uhd: bool,
    pub genre: Option<String>,
    /// An inclusive range of years. Items with no year drop out.
    pub years: Option<(u16, u16)>,
    /// Case-blind text the title must contain.
    pub text: Option<String>,
    /// Only what the profile marked as a favourite.
    pub favourite: bool,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    pub fn matches(&self, item: &Item) -> bool {
        if self.unwatched && item.is_played() {
            return false;
        }
        if self.uhd && !item.is_uhd() {
            return false;
        }
        if self.favourite && !item.user.is_favorite {
            return false;
        }
        if let Some(genre) = &self.genre
            && !item.genres.iter().any(|g| g.eq_ignore_ascii_case(genre))
        {
            return false;
        }
        if let Some((from, to)) = self.years {
            match item.year {
                Some(y) if (from..=to).contains(&y) => {}
                _ => return false,
            }
        }
        if let Some(text) = &self.text
            && !item.title_lower.contains(&text.to_lowercase())
        {
            return false;
        }
        true
    }
}

/// Everything a library grid asks for at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryQuery {
    pub sort: SortBy,
    pub order: SortOrder,
    pub filter: Filter,
    /// Seeds `SortBy::Random`.
    pub seed: u64,
}

/// The title a sort and the jump bar use: leading "The", "A", "An", "Der", "Die" and "Das"
/// drop off.
pub fn sort_title(title: &str) -> String {
    for article in ["The ", "A ", "An ", "Der ", "Die ", "Das "] {
        if let Some(rest) = title.strip_prefix(article)
            && !rest.is_empty()
        {
            return rest.to_owned();
        }
    }
    title.to_owned()
}

/// The jump bar letter a sort title files under: "A" to "Z", or "#" for anything else.
pub fn jump_letter(sort_title: &str) -> char {
    let first = sort_title.chars().next().unwrap_or('#');
    let base = match first.to_ascii_uppercase() {
        'Ä' | 'ä' => 'A',
        'Ö' | 'ö' => 'O',
        'Ü' | 'ü' => 'U',
        c => c,
    };
    if base.is_ascii_alphabetic() {
        base.to_ascii_uppercase()
    } else {
        '#'
    }
}

#[cfg(test)]
mod tests;
