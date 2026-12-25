//! Media requests: titles the server does not have, who asked for them and how far along they are.
//! Titles are named by their TMDB id, requests by an opaque Silo id.

use std::collections::{HashMap, HashSet};

use lumen_catalog::{Date, Id, ImageRef};
use reqwest::{Method, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{Client, Error, Rejection, Result, http};

/// TMDB serves no list past this page, whatever total it reports.
const LAST_PAGE: u32 = 500;
/// The most pages of 50 read for My Requests.
const MINE_PAGES: usize = 100;
/// How old a progress report may be before its estimate means nothing.
const ESTIMATE_GOOD_FOR: time::Duration = time::Duration::minutes(10);

const POSTER: &str = "w500";
const BACKDROP: &str = "w1280";
const FACE: &str = "w185";

/// What can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    Movie,
    Series,
}

impl Media {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Series => "series",
        }
    }
}

/// The three kinds of brand rows on the discover page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    Studio,
    Network,
    Genre,
}

impl Shelf {
    /// The path segment that browses one of its brands.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Network => "network",
            Self::Genre => "genre",
        }
    }

    /// The type of its row, which is also the path segment that lists its brands.
    fn row(self) -> &'static str {
        match self {
            Self::Studio => "studios",
            Self::Network => "networks",
            Self::Genre => "genres",
        }
    }
}

/// How the titles of a brand are ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sort {
    #[default]
    Popularity,
    Score,
    Newest,
}

impl Sort {
    pub const ALL: [Self; 3] = [Self::Popularity, Self::Score, Self::Newest];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Popularity => "popularity",
            Self::Score => "vote_average",
            Self::Newest => "release_date",
        }
    }
}

/// What the server and the account let this profile do. An older server leaves flags out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Status {
    pub requests_enabled: bool,
    pub allowed: bool,
    pub state: String,
    pub follow_supported: bool,
    pub remove_failed_supported: bool,
    pub season_requests_supported: bool,
    /// A series in the library can be requested for the seasons it lacks.
    pub missing_seasons_requestable: bool,
    pub download_progress_supported: bool,
    pub discover_rows_supported: bool,
    pub watchlist_titles_supported: bool,
    pub watchlist_requests: bool,
    pub rating_restrictions_enforced: bool,
}

impl Status {
    pub fn available(&self) -> bool {
        self.requests_enabled && self.allowed && self.state == "available"
    }
}

/// How far the server has got with a request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Pending,
    Approved,
    Downloading,
    Completed,
    #[default]
    #[serde(other)]
    Queued,
}

/// Whether a request is still wanted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Declined,
    Cancelled,
    Failed,
    #[default]
    #[serde(other)]
    Active,
}

/// The one state of a request a viewer sees. Silo derives it from the step, the outcome and
/// the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Pending,
    Approved,
    PartiallyAvailable,
    Available,
    Declined,
    Cancelled,
    Failed,
    #[serde(other)]
    Processing,
}

impl Stage {
    /// What an older server means that sends only the two it is derived from.
    fn derive(step: Step, outcome: Outcome, in_library: bool) -> Self {
        match (outcome, step) {
            (Outcome::Declined, _) => Self::Declined,
            (Outcome::Cancelled, _) => Self::Cancelled,
            (Outcome::Failed, _) => Self::Failed,
            (_, Step::Pending) => Self::Pending,
            (_, Step::Approved) => Self::Approved,
            (_, Step::Completed) if in_library => Self::Available,
            _ => Self::Processing,
        }
    }
}

/// Why a title cannot be requested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    AlreadyRequested,
    AlreadyAvailable,
    RequestsDisabled,
    Blocked,
    QuotaExceeded,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Paused,
    Stalled,
    Importing,
    ImportBlocked,
    #[serde(other)]
    Downloading,
}

/// How far the downloads of a request are, as its download server last reported them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Download {
    pub phase: Phase,
    #[serde(default)]
    pub downloads: u32,
    pub percent: Option<u8>,
    pub bytes_total: Option<u64>,
    pub bytes_left: Option<u64>,
    #[serde(default, deserialize_with = "instant")]
    estimated_completion_at: Option<OffsetDateTime>,
    #[serde(default, deserialize_with = "instant")]
    pub updated_at: Option<OffsetDateTime>,
}

impl Download {
    /// When it should be done. `None` once the report is old or the time has passed.
    pub fn expected(&self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        self.estimated_completion_at
            .filter(|at| *at > now && self.updated_at.is_some_and(|u| now - u < ESTIMATE_GOOD_FOR))
    }
}

/// A title's open request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    /// Only the account that made it, and an administrator, learn its id.
    pub id: Option<Id>,
    pub step: Step,
    pub stage: Stage,
    /// Only a title read by itself has it.
    pub download: Option<Download>,
}

/// What the viewer can do about a title and what was already done. Silo leaves out requests
/// that were declined or failed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "RawAsked")]
pub struct Asked {
    pub requestable: bool,
    /// The viewer hears about it when the title is there.
    pub following: bool,
    /// This profile made the open request.
    pub by_viewer: bool,
    pub reason: Option<Reason>,
    pub active: Option<Active>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAsked {
    requestable: bool,
    following: bool,
    requested_by_viewer: bool,
    reason: Option<Reason>,
    status: Option<Step>,
    state: Option<Stage>,
    request_id: Option<Id>,
    download: Option<Download>,
}

impl From<RawAsked> for Asked {
    fn from(raw: RawAsked) -> Self {
        let active = (raw.status.is_some() || raw.state.is_some()).then(|| {
            let step = raw.status.unwrap_or_default();
            Active {
                id: raw.request_id,
                step,
                stage: raw
                    .state
                    .unwrap_or_else(|| Stage::derive(step, Outcome::Active, false)),
                download: raw.download,
            }
        });
        Self {
            requestable: raw.requestable,
            following: raw.following,
            by_viewer: raw.requested_by_viewer,
            reason: raw.reason,
            active,
        }
    }
}

/// A film or series as a card shows it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawTitle")]
pub struct Title {
    pub media: Media,
    pub tmdb_id: i64,
    pub title: String,
    pub year: Option<u16>,
    pub overview: String,
    pub poster: Option<ImageRef>,
    pub backdrop: Option<ImageRef>,
    pub released: Option<Date>,
    /// TMDB's score out of ten.
    pub score: Option<f32>,
    /// Something of it is in the library.
    pub available: bool,
    pub library_id: Option<Id>,
    pub in_watchlist: bool,
    pub request: Asked,
}

#[derive(Deserialize)]
struct RawTitle {
    media_type: Media,
    tmdb_id: i64,
    title: String,
    year: Option<u16>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    release_date: Option<String>,
    vote_average: Option<f32>,
    availability: Option<String>,
    library_content_id: Option<Id>,
    #[serde(default)]
    in_watchlist: bool,
    #[serde(default)]
    request: Asked,
}

impl From<RawTitle> for Title {
    fn from(raw: RawTitle) -> Self {
        Self {
            media: raw.media_type,
            tmdb_id: raw.tmdb_id,
            title: raw.title,
            year: raw.year,
            overview: raw.overview.unwrap_or_default(),
            poster: image(POSTER, raw.poster_path.as_deref()),
            backdrop: image(BACKDROP, raw.backdrop_path.as_deref()),
            released: date(raw.release_date),
            // Nobody has voted yet.
            score: raw.vote_average.filter(|score| *score > 0.),
            available: raw.availability.as_deref() == Some("available"),
            library_id: words(raw.library_content_id),
            in_watchlist: raw.in_watchlist,
            request: raw.request,
        }
    }
}

/// Everything about one title.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawDetail")]
pub struct Detail {
    pub card: Title,
    pub imdb_id: Option<String>,
    pub tvdb_id: Option<i64>,
    pub original_title: Option<String>,
    pub tagline: Option<String>,
    /// Minutes.
    pub runtime: Option<u32>,
    pub genres: Vec<String>,
    pub votes: Option<u32>,
    /// TMDB's word for it, such as "Returning Series".
    pub release_status: Option<String>,
    pub homepage: Option<String>,
    pub content_rating: Option<String>,
    pub companies: Vec<String>,
    pub networks: Vec<String>,
    pub season_count: Option<u32>,
    pub episode_count: Option<u32>,
    pub first_aired: Option<Date>,
    pub last_aired: Option<Date>,
    pub director: Option<String>,
    pub creators: Vec<String>,
    pub cast: Vec<Face>,
    pub recommendations: Vec<Title>,
    /// The regular seasons. Empty for a film.
    pub seasons: Vec<Season>,
}

#[derive(Deserialize)]
struct RawDetail {
    #[serde(flatten)]
    card: RawTitle,
    imdb_id: Option<String>,
    tvdb_id: Option<i64>,
    original_title: Option<String>,
    tagline: Option<String>,
    runtime: Option<u32>,
    #[serde(default)]
    genres: Vec<String>,
    vote_count: Option<u32>,
    status: Option<String>,
    homepage: Option<String>,
    content_rating: Option<String>,
    #[serde(default)]
    production_companies: Vec<String>,
    #[serde(default)]
    networks: Vec<String>,
    number_of_seasons: Option<u32>,
    number_of_episodes: Option<u32>,
    first_air_date: Option<String>,
    last_air_date: Option<String>,
    director: Option<String>,
    #[serde(default)]
    creators: Vec<String>,
    #[serde(default, deserialize_with = "known")]
    cast: Vec<Face>,
    #[serde(default, deserialize_with = "known")]
    recommendations: Vec<Title>,
    #[serde(default, deserialize_with = "known")]
    seasons: Vec<Season>,
}

impl From<RawDetail> for Detail {
    fn from(raw: RawDetail) -> Self {
        Self {
            card: raw.card.into(),
            imdb_id: words(raw.imdb_id),
            tvdb_id: raw.tvdb_id,
            original_title: words(raw.original_title),
            tagline: words(raw.tagline),
            runtime: raw.runtime.filter(|minutes| *minutes > 0),
            genres: raw.genres,
            votes: raw.vote_count,
            release_status: words(raw.status),
            homepage: words(raw.homepage),
            content_rating: words(raw.content_rating),
            companies: raw.production_companies,
            networks: raw.networks,
            season_count: raw.number_of_seasons,
            episode_count: raw.number_of_episodes,
            first_aired: date(raw.first_air_date),
            last_aired: date(raw.last_air_date),
            director: words(raw.director),
            creators: raw.creators,
            cast: raw.cast,
            recommendations: raw.recommendations,
            seasons: raw.seasons,
        }
    }
}

/// Someone in the cast.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawFace")]
pub struct Face {
    pub name: String,
    pub character: Option<String>,
    pub picture: Option<ImageRef>,
}

#[derive(Deserialize)]
struct RawFace {
    name: String,
    character: Option<String>,
    profile_path: Option<String>,
}

impl From<RawFace> for Face {
    fn from(raw: RawFace) -> Self {
        Self {
            name: raw.name,
            character: words(raw.character),
            picture: image(FACE, raw.profile_path.as_deref()),
        }
    }
}

/// How much of a season's aired episodes the library has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Partial,
    Available,
    #[default]
    #[serde(other)]
    Missing,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawSeason")]
pub struct Season {
    pub number: u32,
    pub name: Option<String>,
    /// Those TMDB lists, aired or not.
    pub episodes: u32,
    pub air_date: Option<Date>,
    pub poster: Option<ImageRef>,
    pub presence: Presence,
    /// The open request covers it.
    pub requested: bool,
}

#[derive(Deserialize)]
struct RawSeason {
    season_number: u32,
    name: Option<String>,
    #[serde(default)]
    episode_count: u32,
    air_date: Option<String>,
    poster_path: Option<String>,
    #[serde(default)]
    availability: Presence,
    #[serde(default)]
    requested: bool,
}

impl From<RawSeason> for Season {
    fn from(raw: RawSeason) -> Self {
        Self {
            number: raw.season_number,
            name: words(raw.name),
            episodes: raw.episode_count,
            air_date: date(raw.air_date),
            poster: image(POSTER, raw.poster_path.as_deref()),
            presence: raw.availability,
            requested: raw.requested,
        }
    }
}

/// One copy a request asks for. The server decides how many there are.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Target {
    /// "1080p" or "2160p".
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub status: TargetStep,
    pub download: Option<Download>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetStep {
    Downloading,
    Completed,
    Failed,
    #[default]
    #[serde(other)]
    Queued,
}

/// How much of a requested season has arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct SeasonProgress {
    #[serde(rename = "season_number")]
    pub number: u32,
    #[serde(default, rename = "episodes_aired")]
    pub aired: u32,
    #[serde(default, rename = "episodes_available")]
    pub available: u32,
}

/// Something the account asked for.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawRequest")]
pub struct MediaRequest {
    pub id: Id,
    pub media: Media,
    pub tmdb_id: i64,
    pub tvdb_id: Option<i64>,
    pub imdb_id: Option<String>,
    pub title: String,
    pub year: Option<u16>,
    pub overview: String,
    pub poster: Option<ImageRef>,
    pub backdrop: Option<ImageRef>,
    pub step: Step,
    pub outcome: Outcome,
    pub stage: Stage,
    /// The requested seasons. Empty for a film and for a whole series.
    pub seasons: Vec<u32>,
    pub season_progress: Vec<SeasonProgress>,
    pub targets: Vec<Target>,
    pub download: Option<Download>,
    /// Adding the title to a watchlist made the request.
    pub from_watchlist: bool,
    /// The profile that asked. The list holds those of the whole account.
    pub profile: Option<Id>,
    pub library_id: Option<Id>,
    /// Why it was declined or cancelled, in the administrator's words.
    pub reason: Option<String>,
    pub created_at: Option<OffsetDateTime>,
    pub updated_at: Option<OffsetDateTime>,
    pub approved_at: Option<OffsetDateTime>,
    pub completed_at: Option<OffsetDateTime>,
}

#[derive(Deserialize)]
struct RawRequest {
    id: Id,
    media_type: Media,
    tmdb_id: i64,
    tvdb_id: Option<i64>,
    imdb_id: Option<String>,
    title: String,
    year: Option<u16>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    #[serde(default)]
    status: Step,
    #[serde(default)]
    outcome: Outcome,
    state: Option<Stage>,
    #[serde(default)]
    seasons: Vec<u32>,
    #[serde(default, deserialize_with = "known")]
    season_progress: Vec<SeasonProgress>,
    #[serde(default, deserialize_with = "known")]
    targets: Vec<Target>,
    download: Option<Download>,
    source: Option<String>,
    requested_by_profile_id: Option<Id>,
    library_content_id: Option<Id>,
    outcome_reason: Option<String>,
    #[serde(default, deserialize_with = "instant")]
    created_at: Option<OffsetDateTime>,
    #[serde(default, deserialize_with = "instant")]
    updated_at: Option<OffsetDateTime>,
    #[serde(default, deserialize_with = "instant")]
    approved_at: Option<OffsetDateTime>,
    #[serde(default, deserialize_with = "instant")]
    completed_at: Option<OffsetDateTime>,
}

impl From<RawRequest> for MediaRequest {
    fn from(raw: RawRequest) -> Self {
        let library_id = words(raw.library_content_id);
        Self {
            id: raw.id,
            media: raw.media_type,
            tmdb_id: raw.tmdb_id,
            tvdb_id: raw.tvdb_id,
            imdb_id: words(raw.imdb_id),
            title: raw.title,
            year: raw.year,
            overview: raw.overview.unwrap_or_default(),
            poster: image(POSTER, raw.poster_path.as_deref()),
            backdrop: image(BACKDROP, raw.backdrop_path.as_deref()),
            step: raw.status,
            outcome: raw.outcome,
            stage: raw
                .state
                .unwrap_or_else(|| Stage::derive(raw.status, raw.outcome, library_id.is_some())),
            seasons: raw.seasons,
            season_progress: raw.season_progress,
            targets: raw.targets,
            download: raw.download,
            from_watchlist: raw.source.as_deref() == Some("watchlist"),
            profile: words(raw.requested_by_profile_id),
            library_id,
            reason: words(raw.outcome_reason),
            created_at: raw.created_at,
            updated_at: raw.updated_at,
            approved_at: raw.approved_at,
            completed_at: raw.completed_at,
        }
    }
}

impl MediaRequest {
    /// What a card of the title says while this is its latest request.
    pub fn asked(&self) -> Asked {
        if self.outcome == Outcome::Active && self.stage != Stage::Available {
            return Asked {
                requestable: false,
                following: true,
                by_viewer: true,
                reason: Some(Reason::AlreadyRequested),
                active: Some(Active {
                    id: Some(self.id.clone()),
                    step: self.step,
                    stage: self.stage,
                    download: self.download.clone(),
                }),
            };
        }
        let here = self.stage == Stage::Available;
        Asked {
            requestable: !here,
            reason: here.then_some(Reason::AlreadyAvailable),
            ..Asked::default()
        }
    }
}

/// A title to ask for, in the words its page showed. Silo corrects them from TMDB.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NewRequest {
    #[serde(rename = "media_type")]
    media: Media,
    tmdb_id: i64,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tvdb_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    imdb_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<u16>,
    #[serde(skip_serializing_if = "String::is_empty")]
    overview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backdrop_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seasons: Option<Vec<u32>>,
}

impl NewRequest {
    /// Names the seasons. Without them Silo picks every aired one the library lacks, or the
    /// whole series when none has aired.
    pub fn seasons(mut self, seasons: Option<Vec<u32>>) -> Self {
        self.seasons = seasons;
        self
    }
}

impl From<&Title> for NewRequest {
    fn from(title: &Title) -> Self {
        Self {
            media: title.media,
            tmdb_id: title.tmdb_id,
            title: title.title.clone(),
            tvdb_id: None,
            imdb_id: None,
            year: title.year,
            overview: title.overview.clone(),
            poster_path: title.poster.as_ref().and_then(path),
            backdrop_path: title.backdrop.as_ref().and_then(path),
            seasons: None,
        }
    }
}

impl From<&Detail> for NewRequest {
    fn from(detail: &Detail) -> Self {
        Self {
            tvdb_id: detail.tvdb_id,
            imdb_id: detail.imdb_id.clone(),
            ..Self::from(&detail.card)
        }
    }
}

impl From<&MediaRequest> for NewRequest {
    fn from(request: &MediaRequest) -> Self {
        Self {
            tvdb_id: request.tvdb_id,
            imdb_id: request.imdb_id.clone(),
            ..Self::from(&Title::from(request))
        }
    }
}

impl From<&MediaRequest> for Title {
    fn from(request: &MediaRequest) -> Self {
        Self {
            media: request.media,
            tmdb_id: request.tmdb_id,
            title: request.title.clone(),
            year: request.year,
            overview: request.overview.clone(),
            poster: request.poster.clone(),
            backdrop: request.backdrop.clone(),
            released: None,
            score: None,
            available: request.library_id.is_some(),
            library_id: request.library_id.clone(),
            in_watchlist: false,
            request: request.asked(),
        }
    }
}

/// One page of titles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub titles: Vec<Title>,
    /// The page to ask for next. `None` at the end.
    pub next: Option<u32>,
    pub total: u32,
}

#[derive(Deserialize)]
struct RawPage {
    #[serde(default, deserialize_with = "known")]
    results: Vec<Title>,
    page: Option<u32>,
    #[serde(default)]
    total_pages: u32,
    #[serde(default)]
    total_results: u32,
    next_page: Option<u32>,
}

impl RawPage {
    /// Silo names the next page when it read several of TMDB's to fill this one. A name past
    /// the last page means that there is none.
    fn read(self, asked: u32) -> Page {
        let page = self.page.unwrap_or(asked);
        let last = self.total_pages.min(LAST_PAGE);
        Page {
            titles: self.results,
            next: Some(self.next_page.unwrap_or(page.saturating_add(1)))
                .filter(|next| *next > page && *next <= last),
            total: self.total_results,
        }
    }
}

/// What a row of Discover is called. The server names the ones it brings by a key as well, so
/// they can be translated.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Heading {
    #[serde(default)]
    pub title: String,
    title_key: Option<String>,
    #[serde(default)]
    title_args: Option<HashMap<String, String>>,
}

impl Heading {
    pub fn key(&self) -> Option<(&str, HashMap<String, String>)> {
        Some((
            self.title_key.as_deref()?,
            self.title_args.clone().unwrap_or_default(),
        ))
    }
}

/// A row of Discover, in the order the administrator gave them.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscoverRow {
    pub key: String,
    pub heading: Heading,
    pub content: RowContent,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowContent {
    Titles(Page),
    /// The brands come from a call of their own.
    Brands(Shelf),
}

/// A row by itself, a page at a time.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub heading: Heading,
    pub page: Page,
}

#[derive(Deserialize)]
struct RawSection {
    #[serde(default)]
    key: String,
    #[serde(flatten)]
    heading: Heading,
    #[serde(flatten)]
    page: RawPage,
}

/// A studio, network or genre.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "RawBrand")]
pub struct Brand {
    pub slug: String,
    pub name: String,
    /// White and grey, so it needs a dark ground.
    pub logo: Option<ImageRef>,
    /// Hex colours, for a genre.
    pub gradient: Option<(String, String)>,
    /// A genre that has series as well as films.
    pub series: bool,
}

#[derive(Deserialize)]
struct RawBrand {
    slug: String,
    display_name: String,
    logo_url: Option<String>,
    gradient_from: Option<String>,
    gradient_to: Option<String>,
    #[serde(default)]
    series_supported: bool,
}

impl From<RawBrand> for Brand {
    fn from(raw: RawBrand) -> Self {
        Self {
            slug: raw.slug,
            name: raw.display_name,
            logo: logo(raw.logo_url),
            gradient: words(raw.gradient_from).zip(words(raw.gradient_to)),
            series: raw.series_supported,
        }
    }
}

/// The titles of a brand, a page at a time.
#[derive(Clone, Debug, PartialEq)]
pub struct BrandPage {
    pub name: String,
    pub logo: Option<ImageRef>,
    pub page: Page,
}

/// The part of a URL below `/requests`, for one of these calls.
pub(crate) fn call(url: &Url) -> Option<&str> {
    let (_, rest) = url.path().split_once("/api/v2/requests")?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

/// Whether Silo forbids sending the call a second time. Creating, cancelling and removing a
/// request can reach a download server. Following a title can be repeated.
pub(crate) fn once(method: &Method, url: &Url) -> bool {
    *method != Method::GET && call(url).is_some_and(|rest| !rest.starts_with("/follows/"))
}

/// Seconds to wait for an answer. A new request that needs no approval goes on to the download
/// server before Silo answers, and Discover fills its rows from TMDB after a restart.
pub(crate) fn patience(method: &Method, url: &Url) -> Option<u64> {
    match call(url)? {
        "" if *method == Method::POST => Some(75),
        "/discover" => Some(45),
        _ => None,
    }
}

/// What a refusal means here. Several share one status, and the detail is only good to show.
pub(crate) fn refusal(status: u16, retry: Option<u64>, kind: &str, detail: &str) -> Error {
    let refused = match (status, kind) {
        (_, "capability_disabled" | "capability_not_configured" | "capability_unsupported") => {
            Rejection::RequestsOff
        }
        (403, "permission_denied") => Rejection::RequestsBlocked,
        (409, "conflict") => Rejection::RequestConflict,
        (422, _) => Rejection::RequestInvalid,
        // The server's own rate limit says when to try again. A used-up quota does not.
        (429, "rate_limited") if retry.is_none() => Rejection::RequestQuota(Quota::read(detail)),
        _ => return Error::Status(status, retry),
    };
    Error::Rejected(refused)
}

/// How many requests the account made and may make in a rolling window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    pub used: u32,
    pub limit: u32,
    pub days: u32,
}

impl Quota {
    /// Silo has the numbers only in its sentence, always in this order.
    fn read(detail: &str) -> Option<Self> {
        let numbers: Vec<u32> = detail
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect();
        let [used, limit, days] = numbers[..] else {
            return None;
        };
        Some(Self { used, limit, days })
    }
}

impl Client {
    pub fn request_status(&self) -> Result<Status> {
        self.get(&["requests", "status"], &[])
    }

    /// The rows of Discover. One that is empty or that TMDB did not answer is left out, and so
    /// is one of a type Lumen does not know.
    pub fn discover_rows(&self) -> Result<Vec<DiscoverRow>> {
        #[derive(Deserialize)]
        struct Row {
            key: String,
            #[serde(rename = "type", default)]
            kind: String,
            #[serde(flatten)]
            heading: Heading,
        }
        #[derive(Deserialize)]
        struct Discover {
            #[serde(default, deserialize_with = "known")]
            row_order: Vec<Row>,
            #[serde(default, deserialize_with = "known")]
            items: Vec<RawSection>,
        }
        let Discover {
            mut row_order,
            mut items,
        } = self.get(&["requests", "discover"], &[])?;
        // A server from before the layout could be changed sends only the rows.
        if row_order.is_empty() {
            row_order.extend(items.iter().map(|item| Row {
                key: item.key.clone(),
                kind: "tmdb_chart".into(),
                heading: item.heading.clone(),
            }));
        }
        Ok(row_order
            .into_iter()
            .filter_map(|row| {
                let content = match row.kind.as_str() {
                    "studios" => RowContent::Brands(Shelf::Studio),
                    "networks" => RowContent::Brands(Shelf::Network),
                    "genres" => RowContent::Brands(Shelf::Genre),
                    "tmdb_chart" | "tmdb_discover" | "tmdb_list" | "mdblist" => {
                        let at = items.iter().position(|item| item.key == row.key)?;
                        let page = items.swap_remove(at).page.read(1);
                        if page.titles.is_empty() {
                            return None;
                        }
                        RowContent::Titles(page)
                    }
                    _ => return None,
                };
                Some(DiscoverRow {
                    key: row.key,
                    heading: row.heading,
                    content,
                })
            })
            .collect())
    }

    /// A page of one row. Discover shows only the row's start, so this begins at 1 again.
    pub fn discover_row(&self, key: &str, page: u32) -> Result<Section> {
        let section: RawSection = self.get(
            &["requests", "discover", "rows", key],
            &[("page", &page.to_string())],
        )?;
        Ok(Section {
            heading: section.heading,
            page: section.page.read(page),
        })
    }

    pub fn brands(&self, shelf: Shelf) -> Result<Vec<Brand>> {
        let list: List<Brand> = self.get(&["requests", "discover", shelf.row()], &[])?;
        Ok(list.items)
    }

    /// The titles of a brand. Only a genre has both films and series to choose from.
    pub fn brand(
        &self,
        shelf: Shelf,
        slug: &str,
        media: Media,
        sort: Sort,
        page: u32,
    ) -> Result<BrandPage> {
        #[derive(Deserialize)]
        struct Browse {
            #[serde(default)]
            display_name: String,
            logo_url: Option<String>,
            #[serde(flatten)]
            page: RawPage,
        }
        let number = page.to_string();
        let mut query = vec![("sort", sort.as_str()), ("page", &number)];
        if shelf == Shelf::Genre {
            query.push(("media_type", media.as_str()));
        }
        let browse: Browse = self.get(
            &["requests", "discover", "browse", shelf.as_str(), slug],
            &query,
        )?;
        Ok(BrandPage {
            name: browse.display_name,
            logo: logo(browse.logo_url),
            page: browse.page.read(page),
        })
    }

    /// Titles by name. Without a kind it looks for films and series.
    pub fn find_titles(&self, name: &str, media: Option<Media>, page: u32) -> Result<Page> {
        let found: RawPage = self.get(
            &["requests", "search"],
            &[
                ("q", name),
                ("media_type", media.map_or("all", Media::as_str)),
                ("page", &page.to_string()),
            ],
        )?;
        Ok(found.read(page))
    }

    pub fn title_detail(&self, media: Media, tmdb_id: i64) -> Result<Detail> {
        self.get(
            &["requests", "detail", media.as_str(), &tmdb_id.to_string()],
            &[],
        )
    }

    pub fn create_request(&self, new: &NewRequest) -> Result<MediaRequest> {
        self.write_once(Method::POST, &["requests"], json!(new))
    }

    /// Up to 50 requests of the account, newest first, and the cursor of the next ones.
    pub fn my_requests_from(
        &self,
        cursor: Option<&str>,
    ) -> Result<(Vec<MediaRequest>, Option<String>)> {
        let mut query = vec![("limit", "50")];
        query.extend(cursor.map(|cursor| ("cursor", cursor)));
        let list: List<MediaRequest> = self.get(&["requests", "mine"], &query)?;
        let next = match list.page {
            Some(page) if page.has_more => Some(words(page.next_cursor).ok_or(Error::Response)?),
            _ => None,
        };
        Ok((list.items, next))
    }

    /// Everything the account asked for. A list that stops halfway would hide requests, so it
    /// is an error.
    pub fn my_requests(&self) -> Result<Vec<MediaRequest>> {
        let mut again = true;
        'list: loop {
            let mut all = Vec::new();
            let mut seen = HashSet::new();
            let mut cursor: Option<String> = None;
            for _ in 0..MINE_PAGES {
                let (items, next) = match self.my_requests_from(cursor.as_deref()) {
                    // The cursor has expired.
                    Err(Error::Status(400, _)) if again && cursor.is_some() => {
                        again = false;
                        continue 'list;
                    }
                    page => page?,
                };
                all.extend(items);
                let Some(next) = next else {
                    return Ok(all);
                };
                if !seen.insert(next.clone()) {
                    return Err(Error::Response);
                }
                cursor = Some(next);
            }
            return Err(Error::Response);
        }
    }

    pub fn media_request(&self, id: &str) -> Result<MediaRequest> {
        self.get(&["requests", id], &[])
    }

    pub fn cancel_request(&self, id: &str) -> Result<MediaRequest> {
        self.write_once(Method::POST, &["requests", id, "cancel"], json!({}))
    }

    /// Deletes a failed request that brought nothing.
    pub fn remove_request(&self, id: &str) -> Result<()> {
        match self.mutate(Method::DELETE, &["requests", id], None) {
            Err(Error::Status(404, _)) => Ok(()),
            result => result,
        }
    }

    /// Has Silo tell the viewer when a title someone else asked for is there.
    pub fn follow_title(&self, media: Media, tmdb_id: i64) -> Result<Asked> {
        let id = tmdb_id.to_string();
        let url = self.endpoint(&["requests", "follows", media.as_str(), &id])?;
        http::decode(self.authorized(Method::PUT, url, None, None)?)
    }

    pub fn unfollow_title(&self, media: Media, tmdb_id: i64) -> Result<()> {
        let id = tmdb_id.to_string();
        self.mutate(
            Method::DELETE,
            &["requests", "follows", media.as_str(), &id],
            None,
        )
    }

    /// Silo did the work once it sends a success, even one that breaks off.
    fn write_once<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &[&str],
        body: Value,
    ) -> Result<T> {
        let answer = self.authorized(method, self.endpoint(path)?, Some(body), None)?;
        http::decode(answer).map_err(|_| Error::Rejected(Rejection::RequestUnconfirmed))
    }
}

#[derive(Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct List<T> {
    #[serde(default, deserialize_with = "known")]
    items: Vec<T>,
    page: Option<Cursor>,
}

#[derive(Deserialize)]
struct Cursor {
    #[serde(default)]
    has_more: bool,
    next_cursor: Option<String>,
}

/// Leaves out what a newer server sends that Lumen cannot place, such as a kind of media it
/// does not know, and keeps the rest of the list.
fn known<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> std::result::Result<Vec<T>, D::Error> {
    let items = Option::<Vec<Value>>::deserialize(deserializer)?.unwrap_or_default();
    Ok(items
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect())
}

fn instant<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<OffsetDateTime>, D::Error> {
    let at = Option::<String>::deserialize(deserializer)?;
    Ok(at.and_then(|at| OffsetDateTime::parse(&at, &Rfc3339).ok()))
}

fn date(day: Option<String>) -> Option<Date> {
    Date::parse(&day?)
}

fn words(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

/// The address of a picture TMDB names by its file. The name comes from Silo's database, so
/// only a plain one becomes part of an address.
pub(crate) fn image(size: &str, path: Option<&str>) -> Option<ImageRef> {
    let (name, kind) = path?.trim().strip_prefix('/')?.rsplit_once('.')?;
    let plain = (1..=128).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    let picture = ["jpg", "jpeg", "png", "webp"]
        .iter()
        .any(|known| kind.eq_ignore_ascii_case(known));
    (plain && picture)
        .then(|| ImageRef::new(format!("https://image.tmdb.org/t/p/{size}/{name}.{kind}")))
}

/// The poster of a notice about a request.
pub(crate) fn poster(path: Option<&str>) -> Option<ImageRef> {
    image(POSTER, path)
}

/// The file name of a picture, as TMDB gave it.
fn path(image: &ImageRef) -> Option<String> {
    let (_, name) = image.address().rsplit_once('/')?;
    Some(format!("/{name}"))
}

/// A logo is a whole address, with the filter that colours it.
fn logo(url: Option<String>) -> Option<ImageRef> {
    url.filter(|url| url.starts_with("https://"))
        .map(ImageRef::new)
}

#[cfg(test)]
mod tests;
