//! A catalogue that holds everything the design boards show, with the same titles, numbers and
//! text, so a screen built on it can be held against its board. All of it is made up.
//!
//! It also holds the awkward cases a real server sends: a very long title, a film with no
//! year, a series nobody started, a series watched to the end and an empty library.

use super::{
    AudioTrack, Availability, CastCredit, Catalog, Chapter, CrewCredit, Date, Item, Kind, Library,
    LibraryKind, Marker, MediaVersion, Profile, Rating, Section, SectionType, ShowStatus,
    SubtitleTrack, VideoRange,
};
use crate::ui::picture::Picture;

/// Library ids, for views and tests that open one.
pub const MOVIES: &str = "lib-movies";
pub const SERIES: &str = "lib-series";
pub const ANIME: &str = "lib-anime";
pub const AUDIOBOOKS: &str = "lib-audiobooks";
pub const DOCUMENTARIES: &str = "lib-documentaries";
pub const PODCASTS: &str = "lib-podcasts";
pub const BOOKS: &str = "lib-books";
pub const MANGA: &str = "lib-manga";
pub const CONCERTS: &str = "lib-concerts";
pub const HOME_VIDEOS: &str = "lib-home-videos";

/// Item ids the boards are built around.
pub const TIDEWATER: &str = "series-tidewater";
/// Tidewater S2 E7, "The Breakwater": the home hero and the item in the player.
pub const BREAKWATER: &str = "tidewater-s02e07";
#[cfg(any(debug_assertions, test))]
#[cfg(test)]
pub const TIDEWATER_S2: &str = "tidewater-s02";
/// A film with a title long enough to need two type steps down.
#[cfg(any(debug_assertions, test))]
pub const LONG_TITLE: &str =
    "movie-the-remarkable-and-entirely-unhurried-voyage-of-the-lighthouse-keepers-second-daughter";
/// A film the server has no year for.
#[cfg(any(debug_assertions, test))]
pub const NO_YEAR: &str = "movie-untitled-dune-tape";
/// A series that ended and is watched to the end.
pub const FINISHED_SERIES: &str = "series-ferngrund";
/// A series nobody has started.
pub const UNSTARTED_SERIES: &str = "series-moorlicht";

/// The moment of the most recent activity, in Unix seconds. Earlier activity counts back.
const STAMP: i64 = 1_677_700_000;

/// The catalogue the boards show.
pub fn catalog() -> Catalog {
    let mut items = Vec::new();
    movies(&mut items);
    tidewater(&mut items);
    other_series(&mut items);
    books_and_shows(&mut items);
    Catalog::new(libraries(), items, sections(), profiles())
}

fn libraries() -> Vec<Library> {
    let lib =
        |id: &str, name: &str, kind: LibraryKind, sort_order: u32, total_count: u32| Library {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            sort_order,
            total_count,
        };
    vec![
        // Enough names to exercise overflow at common window sizes.
        lib(MOVIES, "Movies", LibraryKind::Movies, 1, 1204),
        lib(SERIES, "Series", LibraryKind::Series, 2, 5),
        lib(ANIME, "Anime", LibraryKind::Series, 3, 2),
        lib(AUDIOBOOKS, "Audiobooks", LibraryKind::Audiobooks, 4, 3),
        lib(DOCUMENTARIES, "Documentaries", LibraryKind::Movies, 5, 2),
        lib(PODCASTS, "Podcasts", LibraryKind::Podcasts, 6, 2),
        lib(BOOKS, "Books", LibraryKind::Ebooks, 7, 2),
        lib(MANGA, "Manga", LibraryKind::Manga, 8, 2),
        lib(CONCERTS, "Concerts", LibraryKind::Movies, 9, 2),
        lib(HOME_VIDEOS, "Home videos", LibraryKind::Mixed, 10, 4),
    ]
}

fn sections() -> Vec<Section> {
    let ids = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    vec![
        Section {
            id: "sec-featured".into(),
            section_type: SectionType::Featured,
            title: "Featured".into(),
            title_key: None,
            library_id: None,
            item_ids: ids(&[BREAKWATER]),
            has_more: false,
        },
        Section {
            id: "sec-continue".into(),
            section_type: SectionType::ContinueWatching,
            title: "Continue watching".into(),
            title_key: None,
            library_id: None,
            item_ids: ids(&[
                "die-wache-s01e04",
                "movie-the-quiet-mile",
                "ember-station-s03e01",
                "movie-low-tide-club",
                "movie-the-long-harvest",
                "movie-nachtzug",
                "movie-the-weir",
            ]),
            has_more: false,
        },
        Section {
            id: "sec-recent-movies".into(),
            section_type: SectionType::RecentlyAdded,
            title: "Recently added in Movies".into(),
            title_key: None,
            library_id: Some(MOVIES.into()),
            item_ids: ids(&[
                "movie-salt-road",
                "movie-nachtzug",
                "movie-orbit-nine",
                "movie-glashaus",
                "movie-paper-tigers",
                "movie-kaltes-wasser",
                "movie-feldweg",
                "movie-marrow",
                "movie-seven-kilometres-north",
            ]),
            has_more: true,
        },
        Section {
            id: "sec-recent-series".into(),
            section_type: SectionType::RecentlyAdded,
            title: "Recently added in Series".into(),
            title_key: None,
            library_id: Some(SERIES.into()),
            item_ids: ids(&[
                UNSTARTED_SERIES,
                TIDEWATER,
                "series-ember-station",
                "series-die-wache",
                FINISHED_SERIES,
            ]),
            has_more: false,
        },
        Section {
            id: "sec-recent-audiobooks".into(),
            section_type: SectionType::RecentlyAdded,
            title: "Recently added in Audiobooks".into(),
            title_key: None,
            library_id: Some(AUDIOBOOKS.into()),
            item_ids: ids(&[
                "audiobook-the-salt-archivist",
                "audiobook-nine-winters",
                "audiobook-a-field-guide-to-small-harbours",
            ]),
            has_more: false,
        },
    ]
}

fn profiles() -> Vec<Profile> {
    let p = |id: &str, name: &str, hue: f32, is_primary, is_child, has_pin| Profile {
        id: id.to_owned(),
        name: name.to_owned(),
        avatar_url: None,
        hue,
        is_primary,
        is_child,
        has_pin,
    };
    vec![
        p("profile-lena", "Lena Hartwig", 25.0, true, false, false),
        p("profile-mika", "Mika", 250.0, false, false, false),
        p("profile-grete", "Oma Grete", 85.0, false, false, true),
        p("profile-kids", "Kids", 145.0, false, true, false),
    ]
}

// ---- building blocks --------------------------------------------------------------------

fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => out.push(c),
            'ä' => out.push('a'),
            'ö' => out.push('o'),
            'ü' => out.push('u'),
            'ß' => out.push_str("ss"),
            '\'' | '’' => {}
            _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            _ => {}
        }
    }
    out.trim_end_matches('-').to_owned()
}

fn person(name: &str) -> String {
    format!("person-{}", slug(name))
}

fn cast(list: &[(&str, &str)]) -> Vec<CastCredit> {
    list.iter()
        .enumerate()
        .map(|(i, (name, character))| CastCredit {
            photo: None,
            person_id: person(name),
            name: (*name).to_owned(),
            character: (*character).to_owned(),
            order: i as u32,
        })
        .collect()
}

fn crew(list: &[(&str, &str)]) -> Vec<CrewCredit> {
    list.iter()
        .map(|(job, name)| CrewCredit {
            photo: None,
            person_id: person(name),
            name: (*name).to_owned(),
            job: (*job).to_owned(),
        })
        .collect()
}

fn rating(name: &str, display: &str, out_of_ten: f32) -> Rating {
    Rating {
        name: name.to_owned(),
        display: display.to_owned(),
        score: out_of_ten * 10.,
    }
}

/// IMDb and TMDB, the two sources every page carries.
fn ratings(imdb: f32) -> Vec<Rating> {
    let tmdb = (imdb * 10.0 - 3.0).round();
    vec![
        rating("IMDb", &format!("{imdb:.1}"), imdb),
        rating("TMDB", &format!("{tmdb}"), tmdb / 10.0),
    ]
}

fn audio(index: u32, language: &str, codec: &str, layout: &str, atmos: bool) -> AudioTrack {
    let channels = match layout {
        "7.1" => 8,
        "5.1" => 6,
        "Stereo" => 2,
        _ => 1,
    };
    AudioTrack {
        index,
        language: language.to_owned(),
        codec: codec.to_owned(),
        layout: layout.to_owned(),
        channels,
        atmos,
        title: None,
        default: index == 0,
    }
}

fn subtitle(index: u32, language: &str, codec: &str, forced: bool, sdh: bool) -> SubtitleTrack {
    SubtitleTrack {
        index,
        stored_id: None,
        unavailable: false,
        language: language.to_owned(),
        codec: codec.to_owned(),
        forced,
        hearing_impaired: sdh,
        external: codec == "subrip",
        default: false,
    }
}

fn version(id: &str, resolution: &str, range: VideoRange, seconds: u32) -> MediaVersion {
    MediaVersion {
        file_id: format!("file-{id}"),
        resolution: resolution.to_owned(),
        codec_video: "hevc".to_owned(),
        video_range: range,
        duration_seconds: seconds,
        edition: None,
        audio_tracks: vec![audio(0, "eng", "eac3", "5.1", false)],
        subtitle_tracks: vec![subtitle(0, "eng", "subrip", false, false)],
        chapters: Vec::new(),
        trickplay_available: false,
        intro: None,
        credits: None,
    }
}

/// A date `n` days before 30 November 2024, for the order things were added in.
fn added(n: u32) -> Date {
    let month = 11 - (n / 28) as u8;
    let day = 28 - (n % 28) as u8;
    Date::new(2024, month, day)
}

// ---- movies -----------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct Film {
    uhd: bool,
    dv: bool,
    played: bool,
    /// Per cent played.
    progress: Option<u32>,
    minutes: Option<u32>,
    /// The placeholder scene for the backdrop, where a board sets one.
    scene: Option<u8>,
    /// Position in the continue watching shelf, 0 first. Orders activity.
    recent: Option<u32>,
}

const GENRES: [&[&str]; 8] = [
    &["Drama"],
    &["Thriller", "Mystery"],
    &["Science fiction"],
    &["Comedy", "Drama"],
    &["Romance"],
    &["Thriller"],
    &["Western", "Drama"],
    &["Horror"],
];

fn movies(items: &mut Vec<Item>) {
    let f = Film::default();
    // The board's library grid, in its order, which is newest added first.
    let grid: Vec<(&str, Option<u16>, Film)> = vec![
        (
            "The Long Harvest",
            Some(2024),
            Film {
                uhd: true,
                progress: Some(46),
                recent: Some(4),
                scene: Some(0),
                ..f
            },
        ),
        ("Salt Road", Some(2019), Film { played: true, ..f }),
        (
            "Orbit Nine",
            Some(2022),
            Film {
                uhd: true,
                dv: true,
                ..f
            },
        ),
        (
            "Nachtzug",
            Some(2021),
            Film {
                progress: Some(46),
                recent: Some(5),
                ..f
            },
        ),
        ("Glashaus", Some(2023), Film { uhd: true, ..f }),
        ("Paper Tigers", Some(2018), f),
        ("Kaltes Wasser", Some(2020), Film { uhd: true, ..f }),
        (
            "The Quiet Mile",
            Some(2017),
            Film {
                progress: Some(36),
                minutes: Some(112),
                recent: Some(1),
                scene: Some(1),
                ..f
            },
        ),
        ("Feldweg", Some(2022), Film { uhd: true, ..f }),
        (
            "Low Tide Club",
            Some(2016),
            Film {
                progress: Some(54),
                minutes: Some(104),
                recent: Some(3),
                scene: Some(0),
                ..f
            },
        ),
        ("Marrow", Some(2023), f),
        (
            "Seven Kilometres North",
            Some(2021),
            Film { uhd: true, ..f },
        ),
        (
            "The Weir",
            Some(2019),
            Film {
                progress: Some(20),
                recent: Some(6),
                ..f
            },
        ),
        ("Hollow Season", Some(2015), f),
        ("Brine", Some(2024), f),
        ("Die Mühle", Some(2012), f),
        ("Static Garden", Some(2020), f),
        ("Northbound", Some(2023), Film { uhd: true, ..f }),
        ("Kiln", Some(2018), f),
        ("Copperhead Bay", Some(2014), f),
        ("Winterkorn", Some(2022), f),
        ("Second Sun", Some(2021), f),
        ("Ashfall", Some(2019), f),
        ("Rust Belt Hymn", Some(2013), f),
        // Past the board, so the grid scrolls and the awkward cases show.
        (
            "The Remarkable and Entirely Unhurried Voyage of the Lighthouse Keeper's Second Daughter",
            Some(2022),
            f,
        ),
        ("Untitled Dune Tape", None, f),
        ("Graupel", Some(2011), Film { played: true, ..f }),
        ("Ninefold", Some(2020), Film { uhd: true, ..f }),
        ("Lanternfish", Some(2017), f),
        ("Dovetail Street", Some(2010), f),
        (
            "Quartz Harbour",
            Some(2023),
            Film {
                uhd: true,
                dv: true,
                ..f
            },
        ),
        ("Eleven Bells", Some(2009), f),
    ];
    for (i, (title, year, film)) in grid.into_iter().enumerate() {
        let i = i as u32;
        let id = format!("movie-{}", slug(title));
        let mut item = Item::new(&id, Kind::Movie, MOVIES, title);
        item.year = year;
        item.release_date = year.map(|y| Date::new(y, (i % 12 + 1) as u8, (i % 27 + 1) as u8));
        item.added_at = added(i);
        let minutes = film.minutes.unwrap_or(88 + (i * 7) % 49);
        item.runtime_seconds = Some(minutes * 60);
        item.content_rating =
            Some(["FSK 12", "FSK 16", "FSK 6", "FSK 12", "FSK 0"][i as usize % 5].into());
        item.genres = GENRES[i as usize % GENRES.len()]
            .iter()
            .map(|g| (*g).to_owned())
            .collect();
        item.overview = (year.is_some())
            .then(|| format!("{title} is a fictional film made up for Lumen's design boards."));
        item.ratings = if year.is_some() {
            ratings(5.8 + (i * 3 % 30) as f32 / 10.0)
        } else {
            Vec::new()
        };
        item.crew = crew(&[(
            "Director",
            [
                "Ines Vartanian",
                "Odo Kessler",
                "Rhea Mbeki",
                "Jarl Fenwick",
            ][i as usize % 4],
        )]);
        item.cast = cast(&[("Leila Haddad", "Marit"), ("Per Aaltonen", "Sander")]);
        if let Some(scene) = film.scene {
            item.backdrop = Picture::still(title).scene(scene);
        }
        let range = if film.dv {
            VideoRange::DolbyVision
        } else {
            VideoRange::Sdr
        };
        let res = if film.uhd { "2160p" } else { "1080p" };
        let mut v = version(&id, res, range, minutes * 60);
        if film.dv || title == "Northbound" {
            v.audio_tracks = vec![
                audio(0, "eng", "eac3", "5.1", false),
                audio(1, "deu", "eac3", "5.1", false),
            ];
        }
        if title == "Northbound" {
            v.video_range = VideoRange::Hdr10;
            v.audio_tracks[0] = audio(0, "eng", "truehd", "7.1", true);
        }
        item.versions = vec![v];
        item.user.played = film.played;
        if let Some(p) = film.progress {
            item.user.position_seconds = Some(minutes * 60 * p / 100);
        }
        if let Some(r) = film.recent {
            item.user.progress_updated_at = Some(STAMP - 3600 * i64::from(r));
        } else if film.played {
            item.user.progress_updated_at = Some(STAMP - 86_400 * 30);
        }
        items.push(item);
    }

    // Documentaries and concerts are films in other libraries.
    for (i, (lib, title, year, minutes)) in [
        (DOCUMENTARIES, "Mudflat Hours", 2022, 74),
        (DOCUMENTARIES, "Twelve Lighthouses", 2019, 96),
        (CONCERTS, "Brass at Midnight", 2023, 118),
        (CONCERTS, "Orgel", 2018, 62),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("movie-{}", slug(title));
        let mut item = Item::new(&id, Kind::Movie, lib, title);
        item.year = Some(year);
        item.added_at = added(i as u32 * 3);
        item.runtime_seconds = Some(minutes * 60);
        item.genres = vec![
            if lib == CONCERTS {
                "Music"
            } else {
                "Documentary"
            }
            .to_owned(),
        ];
        item.ratings = ratings(7.1 + i as f32 / 10.0);
        item.versions = vec![version(&id, "1080p", VideoRange::Sdr, minutes * 60)];
        items.push(item);
    }
}

// ---- Tidewater --------------------------------------------------------------------------

struct Ep<'a> {
    title: &'a str,
    overview: Option<&'a str>,
    minutes: u32,
    aired: Date,
}

fn tidewater_version(id: &str, seconds: u32) -> MediaVersion {
    let mut v = version(id, "2160p", VideoRange::DolbyVision, seconds);
    let mut commentary = audio(2, "eng", "aac", "Stereo", false);
    commentary.title = Some("Commentary".to_owned());
    v.audio_tracks = vec![
        audio(0, "eng", "truehd", "7.1", true),
        audio(1, "deu", "eac3", "5.1", false),
        commentary,
    ];
    let mut english = subtitle(0, "eng", "subrip", false, false);
    english.default = true;
    v.subtitle_tracks = vec![
        english,
        subtitle(1, "eng", "hdmv_pgs_subtitle", false, true),
        subtitle(2, "deu", "subrip", false, false),
        subtitle(3, "deu", "subrip", true, false),
    ];
    v
}

#[allow(clippy::too_many_arguments)]
fn episode(
    series: &Item,
    season: &Item,
    number: u32,
    ep: &Ep<'_>,
    still_scene: Option<u8>,
    played: bool,
    stamp: Option<i64>,
    tech: impl Fn(&str, u32) -> MediaVersion,
) -> Item {
    let sn = season.season_number.unwrap_or(0);
    let id = format!(
        "{}-s{sn:02}e{number:02}",
        series.id.trim_start_matches("series-")
    );
    let mut item = Item::new(&id, Kind::Episode, &series.library_id, ep.title);
    item.series_id = Some(series.id.clone());
    item.series_title = Some(series.title.clone());
    item.season_id = Some(season.id.clone());
    item.season_number = Some(sn);
    item.episode_number = Some(number);
    item.release_date = Some(ep.aired);
    item.year = Some(ep.aired.year);
    item.added_at = ep.aired;
    item.overview = ep.overview.map(str::to_owned);
    item.poster = series.poster.clone();
    item.backdrop = series.backdrop.clone();
    item.still =
        still_scene.map(|s| Picture::still(&format!("{} {sn}x{number:02}", series.title)).scene(s));
    item.content_rating = series.content_rating.clone();
    if ep.minutes > 0 {
        item.runtime_seconds = Some(ep.minutes * 60);
        item.versions = vec![tech(&id, ep.minutes * 60)];
    } else {
        item.availability = Availability::Upcoming;
        item.still = None;
    }
    item.user.played = played;
    item.user.progress_updated_at = stamp;
    item
}

fn season(series: &Item, number: u32, year: u16) -> Item {
    let id = format!("{}-s{number:02}", series.id.trim_start_matches("series-"));
    let title = super::format::season_name(number);
    let mut item = Item::new(&id, Kind::Season, &series.library_id, &title);
    item.series_id = Some(series.id.clone());
    item.series_title = Some(series.title.clone());
    item.season_number = Some(number);
    item.year = Some(year);
    item.poster = Picture::poster(&format!("{} {title}", series.title));
    item.backdrop = series.backdrop.clone();
    item
}

fn tidewater(items: &mut Vec<Item>) {
    let mut s = Item::new(TIDEWATER, Kind::Series, SERIES, "Tidewater");
    s.year = Some(2021);
    s.end_year = Some(2024);
    s.release_date = Some(Date::new(2021, 1, 12));
    s.added_at = added(1);
    s.content_rating = Some("FSK 12".into());
    s.genres = vec!["Drama".into(), "Mystery".into()];
    s.overview = Some(
        "On a tidal island off the Frisian coast, the harbourmaster's daughter comes home for a \
         funeral and stays for the inquest. Each season follows one winter, one storm and one \
         secret the village has agreed to keep."
            .into(),
    );
    s.ratings = vec![
        rating("IMDb", "8.4", 8.4),
        rating("TMDB", "81", 8.1),
        rating("RT critics", "93", 9.3),
        rating("RT audience", "88", 8.8),
    ];
    s.studios = vec!["Grauwerk Film".into()];
    s.networks = vec!["Nordlicht".into()];
    s.crew = crew(&[
        ("Creator", "Mara Lindqvist"),
        ("Original Music Composer", "Ilse Brandt"),
        ("Director", "Mara Lindqvist"),
    ]);
    s.cast = cast(&[
        ("Leila Haddad", "Ruth Brandes"),
        ("Tomasz Oren", "Jonas Brandes"),
        ("Per Aaltonen", "Henrik Voss"),
        ("Anke Mertens", "Inspector Wolde"),
        ("Bram Okafor", "Pastor Jelle"),
    ]);
    s.show_status = Some(ShowStatus::Continuing);
    s.backdrop = Picture::still("Tidewater").scene(0);
    s.user.in_watchlist = false;

    let s1 = season(&s, 1, 2021);
    let s2 = season(&s, 2, 2023);
    let s3 = season(&s, 3, 2024);
    let sp = season(&s, 0, 2022);

    let ep = |title, minutes, aired| Ep {
        title,
        overview: None,
        minutes,
        aired,
    };

    // Season 1: watched to the end, two years ago.
    let season1 = [
        ep("Ebb and Flood", 52, Date::new(2021, 1, 12)),
        ep("The Harbourmaster", 48, Date::new(2021, 1, 19)),
        ep("Causeway", 50, Date::new(2021, 1, 26)),
        ep("Driftwood", 47, Date::new(2021, 2, 2)),
        ep("Fog Bell", 49, Date::new(2021, 2, 9)),
        ep("The Dyke Road", 51, Date::new(2021, 2, 16)),
        ep("Salt Marsh", 46, Date::new(2021, 2, 23)),
        ep("Neap Tide", 58, Date::new(2021, 3, 2)),
    ];
    for (i, e) in season1.iter().enumerate() {
        let n = i as u32 + 1;
        let stamp = STAMP - 86_400 * (700 - i64::from(n));
        items.push(episode(
            &s,
            &s1,
            n,
            e,
            Some((n % 6) as u8),
            true,
            Some(stamp),
            tidewater_version,
        ));
    }

    // Season 2: the board's season.
    let season2 = [
        Ep {
            title: "Ebb",
            overview: Some(
                "A year after the inquest, Ruth is back on the island to sell her father's house.",
            ),
            minutes: 50,
            aired: Date::new(2023, 1, 17),
        },
        Ep {
            title: "The Inquest",
            overview: Some("The coroner reopens the case, and the village closes ranks."),
            minutes: 48,
            aired: Date::new(2023, 1, 24),
        },
        Ep {
            title: "Harbour Dues",
            overview: Some("Henrik calls in a debt that Ruth did not know her father owed."),
            minutes: 47,
            aired: Date::new(2023, 1, 31),
        },
        Ep {
            title: "Salt in the Ledger",
            overview: Some("Jonas finds two sets of books in the harbour office."),
            minutes: 52,
            aired: Date::new(2023, 2, 7),
        },
        Ep {
            title: "Low Water Mark",
            overview: Some(
                "A body washes up on the mudflats on the night of the lowest tide in years.",
            ),
            minutes: 49,
            aired: Date::new(2023, 2, 14),
        },
        Ep {
            title: "Slack Water",
            overview: Some(
                "Ruth finds the logbook Henrik swore he burned, and the dates in it do not match the harbour records.",
            ),
            minutes: 49,
            aired: Date::new(2023, 2, 21),
        },
        Ep {
            title: "The Breakwater",
            overview: Some(
                "The storm closes the causeway, and Ruth has one night to get the ledger off the island before the inspector arrives.",
            ),
            minutes: 48,
            aired: Date::new(2023, 2, 28),
        },
        Ep {
            title: "Spring Tide",
            overview: Some(
                "Tomasz takes the last ferry to the mainland. Leila stays behind to wait for the inspector, and for her brother.",
            ),
            minutes: 51,
            aired: Date::new(2023, 3, 7),
        },
        Ep {
            title: "Undertow",
            overview: None,
            minutes: 0,
            aired: Date::new(2023, 3, 14),
        },
    ];
    let scenes = [
        Some(2),
        Some(5),
        Some(0),
        Some(4),
        Some(1),
        Some(3),
        Some(1),
        Some(4),
        None,
    ];
    for (i, e) in season2.iter().enumerate() {
        let n = i as u32 + 1;
        let played = n <= 6;
        let stamp = played.then(|| STAMP - 86_400 * (7 - i64::from(n)));
        let mut item = episode(&s, &s2, n, e, scenes[i], played, stamp, tidewater_version);
        if n == 7 {
            item = breakwater(item);
        }
        items.push(item);
    }

    // Season 3: not started.
    let season3 = [
        ep("Black Ice", 54, Date::new(2024, 1, 9)),
        ep("The Lightship", 49, Date::new(2024, 1, 16)),
        ep("Shoal", 50, Date::new(2024, 1, 23)),
        ep("Wreckers", 52, Date::new(2024, 1, 30)),
        ep("High Water", 47, Date::new(2024, 2, 6)),
        ep("Landfall", 61, Date::new(2024, 2, 13)),
    ];
    for (i, e) in season3.iter().enumerate() {
        let n = i as u32 + 1;
        items.push(episode(
            &s,
            &s3,
            n,
            e,
            Some((n + 2) as u8 % 6),
            false,
            None,
            tidewater_version,
        ));
    }

    // Specials.
    let specials = [
        ep("Making Tidewater", 38, Date::new(2022, 12, 20)),
        ep("A Winter on the Island", 24, Date::new(2022, 12, 27)),
    ];
    for (i, e) in specials.iter().enumerate() {
        items.push(episode(
            &s,
            &sp,
            i as u32 + 1,
            e,
            Some(2),
            false,
            None,
            tidewater_version,
        ));
    }

    items.extend([s, s1, s2, s3, sp]);
}

/// S2 E7 as the player shows it: 47:56 long, stopped at 29:44, with its chapters, intro and
/// credits.
fn breakwater(mut item: Item) -> Item {
    let len = 47 * 60 + 56;
    item.availability = Availability::Available;
    item.runtime_seconds = Some(len);
    item.still = Some(Picture::still("Tidewater 2x07").scene(1));
    item.user.position_seconds = Some(29 * 60 + 44);
    item.user.played = false;
    item.user.progress_updated_at = Some(STAMP);
    let mut v = tidewater_version(&item.id, len);
    let starts = [
        (0, "Cold open"),
        (173, "Harbour office"),
        (604, "The causeway"),
        (1064, "The ledger"),
        (1496, "Last ferry"),
        (2128, "High water"),
        (2675, "The inspector"),
    ];
    v.chapters = starts
        .iter()
        .enumerate()
        .map(|(i, &(start, title))| {
            let end = starts.get(i + 1).map_or(len, |n| n.0);
            let thumbnail = if title == "The causeway" {
                Picture::still("Tidewater harbour").scene(0)
            } else {
                Picture::still(&format!("Tidewater 2x07 {title}")).scene(i as u8 % 6)
            };
            Chapter {
                index: i as u32,
                title: title.to_owned(),
                start_seconds: start as f32,
                end_seconds: end as f32,
                thumbnail,
            }
        })
        .collect();
    v.intro = Some(Marker {
        start: 46.0,
        end: 167.0,
    });
    v.credits = Some(Marker {
        start: 2790.0,
        end: len as f32,
    });
    item.versions = vec![v];
    item
}

// ---- other series -----------------------------------------------------------------------

/// A series with numbered episodes. `watched(season, episode)` marks what is played,
/// `progress` puts one episode part way.
#[allow(clippy::too_many_arguments)]
fn plain_series(
    items: &mut Vec<Item>,
    library: &str,
    title: &str,
    years: (u16, Option<u16>),
    genres: &[&str],
    seasons: &[u32],
    scene: u8,
    watched: impl Fn(u32, u32) -> bool,
    progress: Option<(u32, u32, u32, u32)>,
    stamp_base: i64,
    added_n: u32,
) {
    let id = format!("series-{}", slug(title));
    let mut s = Item::new(&id, Kind::Series, library, title);
    s.year = Some(years.0);
    s.end_year = years.1;
    s.release_date = Some(Date::new(years.0, 3, 1));
    s.added_at = added(added_n);
    s.genres = genres.iter().map(|g| (*g).to_owned()).collect();
    s.content_rating = Some("FSK 12".into());
    s.overview = Some(format!(
        "{title} is a fictional series made up for Lumen's design boards."
    ));
    s.ratings = ratings(7.4);
    s.show_status = Some(if years.1.is_some() {
        ShowStatus::Ended
    } else {
        ShowStatus::Continuing
    });
    s.backdrop = Picture::still(title).scene(scene);
    s.crew = crew(&[("Creator", "Odo Kessler")]);
    s.cast = cast(&[("Tomasz Oren", "Kai"), ("Anke Mertens", "Femke")]);
    // The last episode played gets `stamp_base`, earlier ones a day apart before it.
    let mut last_played = 0i64;
    let mut order = 0i64;
    for (si, &count) in seasons.iter().enumerate() {
        for n in 1..=count {
            order += 1;
            if watched(si as u32 + 1, n) {
                last_played = order;
            }
        }
    }
    let mut order = 0i64;
    for (si, &count) in seasons.iter().enumerate() {
        let sn = si as u32 + 1;
        let year = years.0 + si as u16;
        let season_item = season(&s, sn, year);
        for n in 1..=count {
            order += 1;
            let name = format!("Episode {n}");
            let e = Ep {
                title: &name,
                overview: None,
                minutes: 44 + (n * 5) % 14,
                aired: Date::new(year, 3, n as u8),
            };
            let played = watched(sn, n);
            let stamp = played.then_some(stamp_base - (last_played - order) * 86_400);
            let mut item = episode(
                &s,
                &season_item,
                n,
                &e,
                Some(scene),
                played,
                stamp,
                |id, secs| version(id, "1080p", VideoRange::Sdr, secs),
            );
            if let Some((ps, pe, minutes, pct)) = progress
                && (ps, pe) == (sn, n)
            {
                item.runtime_seconds = Some(minutes * 60);
                item.versions = vec![version(&item.id, "1080p", VideoRange::Sdr, minutes * 60)];
                item.user.position_seconds = Some(minutes * 60 * pct / 100);
                item.user.progress_updated_at = Some(stamp_base);
            }
            items.push(item);
        }
        items.push(season_item);
    }
    items.push(s);
}

fn other_series(items: &mut Vec<Item>) {
    // Continue watching: S1 E4, 44 % in, 31 min left.
    plain_series(
        items,
        SERIES,
        "Die Wache",
        (2022, None),
        &["Crime", "Drama"],
        &[8],
        3,
        |s, e| s == 1 && e < 4,
        Some((1, 4, 55, 44)),
        STAMP - 1800,
        3,
    );
    // Continue watching: season 2 finished, next up S3 E1.
    plain_series(
        items,
        SERIES,
        "Ember Station",
        (2020, None),
        &["Science fiction"],
        &[6, 6, 6],
        4,
        |s, _| s <= 2,
        None,
        STAMP - 7200,
        2,
    );
    // Ended and watched to the end.
    plain_series(
        items,
        SERIES,
        "Ferngrund",
        (2016, Some(2017)),
        &["Drama"],
        &[6, 6],
        5,
        |_, _| true,
        None,
        STAMP - 86_400 * 300,
        20,
    );
    // Nobody has started it.
    plain_series(
        items,
        SERIES,
        "Moorlicht",
        (2024, None),
        &["Mystery"],
        &[6],
        2,
        |_, _| false,
        None,
        STAMP,
        0,
    );
    plain_series(
        items,
        ANIME,
        "Paper Lantern Express",
        (2019, Some(2019)),
        &["Animation", "Adventure"],
        &[12],
        1,
        |_, _| false,
        None,
        STAMP,
        4,
    );
    plain_series(
        items,
        ANIME,
        "Skyward Foundry",
        (2023, None),
        &["Animation", "Science fiction"],
        &[10],
        5,
        |_, _| false,
        None,
        STAMP,
        5,
    );
}

// ---- books, podcasts, manga -------------------------------------------------------------

fn books_and_shows(items: &mut Vec<Item>) {
    type Entry<'a> = (
        &'a str,
        Kind,
        &'a str,
        u16,
        Option<u32>,
        &'a [(&'a str, &'a str)],
        bool,
    );
    let entries: [Entry<'_>; 13] = [
        (
            AUDIOBOOKS,
            Kind::Audiobook,
            "The Salt Archivist",
            2022,
            Some(11 * 3600 + 40 * 60),
            &[("Author", "Hedda Morrow"), ("Narrator", "Jon Prell")],
            false,
        ),
        (
            AUDIOBOOKS,
            Kind::Audiobook,
            "Nine Winters",
            2019,
            Some(8 * 3600 + 5 * 60),
            &[("Author", "Ilse Brandt"), ("Narrator", "Leila Haddad")],
            true,
        ),
        (
            AUDIOBOOKS,
            Kind::Audiobook,
            "A Field Guide to Small Harbours",
            2021,
            Some(6 * 3600 + 12 * 60),
            &[("Author", "Rhea Mbeki"), ("Narrator", "Rhea Mbeki")],
            false,
        ),
        (
            BOOKS,
            Kind::Ebook,
            "Glass Orchard",
            2020,
            None,
            &[("Author", "Jarl Fenwick")],
            false,
        ),
        (
            BOOKS,
            Kind::Ebook,
            "The Tidal Atlas",
            2018,
            None,
            &[("Author", "Mara Lindqvist")],
            true,
        ),
        (
            PODCASTS,
            Kind::Podcast,
            "Harbour Hours",
            2023,
            None,
            &[("Creator", "Bram Okafor")],
            false,
        ),
        (
            PODCASTS,
            Kind::Podcast,
            "Signal Fade",
            2021,
            None,
            &[("Creator", "Ines Vartanian")],
            false,
        ),
        (
            MANGA,
            Kind::Manga,
            "Iron Gull",
            2017,
            None,
            &[("Author", "Sora Ishikawa")],
            false,
        ),
        (
            MANGA,
            Kind::Manga,
            "Moth Lantern",
            2022,
            None,
            &[("Author", "Sora Ishikawa")],
            false,
        ),
        // A mixed library holds loose videos with no poster, so its tiles are stills.
        (
            HOME_VIDEOS,
            Kind::Movie,
            "Ferry crossing",
            2024,
            Some(4 * 60 + 12),
            &[],
            false,
        ),
        (
            HOME_VIDEOS,
            Kind::Movie,
            "First snow on the quay",
            2023,
            Some(2 * 60 + 40),
            &[],
            true,
        ),
        (
            HOME_VIDEOS,
            Kind::Movie,
            "Harbour festival",
            2023,
            Some(18 * 60 + 5),
            &[],
            false,
        ),
        (
            HOME_VIDEOS,
            Kind::Movie,
            "Lighthouse walk",
            2021,
            Some(9 * 60 + 31),
            &[],
            false,
        ),
    ];
    for (i, (lib, kind, title, year, seconds, people, played)) in entries.into_iter().enumerate() {
        let id = format!("{}-{}", kind.as_str(), slug(title));
        let mut item = Item::new(&id, kind, lib, title);
        item.year = Some(year);
        item.added_at = added(i as u32);
        item.runtime_seconds = seconds;
        item.crew = crew(people);
        item.genres = vec![
            match kind {
                Kind::Podcast => "Society",
                Kind::Manga => "Adventure",
                Kind::Movie => "Home video",
                _ => "Fiction",
            }
            .to_owned(),
        ];
        item.overview = Some(format!("{title} is made up for Lumen's design boards."));
        item.user.played = played;
        items.push(item);
    }
}
