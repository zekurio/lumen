use super::fixtures::{self, BREAKWATER, MOVIES, TIDEWATER, TIDEWATER_S2};
use super::*;

fn titles<'a>(items: &[&'a Item]) -> Vec<&'a str> {
    items.iter().map(|i| i.title.as_str()).collect()
}

// ---- integrity ---------------------------------------------------------------------------

#[test]
fn pcm_badges_do_not_claim_lossless_compression() {
    let mut version = fixtures::catalog().item(BREAKWATER).unwrap().versions[0].clone();
    version.resolution.clear();
    version.audio_tracks.truncate(1);
    version.audio_tracks[0].atmos = false;
    version.audio_tracks[0].codec = "PCM_S16LE".into();
    assert_eq!(version.quality_labels(), ["PCM"]);
    version.audio_tracks[0].codec = "flac".into();
    assert_eq!(version.quality_labels(), ["FLAC"]);
}

#[test]
fn repeated_home_cards_keep_progress_only_within_the_same_response() {
    let mut catalog = Catalog::new(vec![], vec![], vec![], vec![]);
    let added = Item::new("one", Kind::Movie, MOVIES, "Signal Garden");
    let mut watching = added.clone();
    watching.runtime_seconds = Some(120);
    watching.user.position_seconds = Some(30);
    for pair in [
        vec![watching.clone(), added.clone()],
        vec![added.clone(), watching],
    ] {
        catalog.replace_home(vec![], vec![], pair);
        assert_eq!(catalog.item("one").unwrap().progress(), Some(0.25));
    }
    let rows = vec![Section {
        id: "watching".into(),
        section_type: SectionType::ContinueWatching,
        title: "Continue Watching".into(),
        title_key: None,
        library_id: None,
        item_ids: vec!["one".into()],
        has_more: false,
    }];
    catalog.replace_home(
        vec![],
        rows.clone(),
        vec![catalog.item("one").unwrap().clone()],
    );
    catalog.finish_home(rows.clone(), vec![added.clone()]);
    assert_eq!(catalog.sections(), rows);
    assert_eq!(catalog.item("one").unwrap().progress(), Some(0.25));
    catalog.replace_home(vec![], vec![], vec![added]);
    assert_eq!(catalog.item("one").unwrap().progress(), None);
}

#[test]
fn every_reference_resolves() {
    let c = fixtures::catalog();
    let mut seen = std::collections::HashSet::new();
    for item in c.items() {
        assert!(seen.insert(&item.id), "duplicate id {}", item.id);
        assert!(
            c.library(&item.library_id).is_some(),
            "{}: library",
            item.id
        );
        if let Some(id) = &item.series_id {
            let series = c
                .item(id)
                .unwrap_or_else(|| panic!("{}: series {id}", item.id));
            assert_eq!(series.kind, Kind::Series);
            assert_eq!(item.series_title.as_deref(), Some(series.title.as_str()));
        }
        if let Some(id) = &item.season_id {
            let season = c
                .item(id)
                .unwrap_or_else(|| panic!("{}: season {id}", item.id));
            assert_eq!(season.kind, Kind::Season);
            assert_eq!(season.season_number, item.season_number);
        }
        if item.kind == Kind::Episode {
            assert!(item.season_id.is_some() && item.episode_number.is_some());
        }
    }
    for section in c.sections() {
        for id in &section.item_ids {
            assert!(c.item(id).is_some(), "section {} item {id}", section.id);
        }
        if let Some(lib) = &section.library_id {
            assert!(c.library(lib).is_some());
        }
    }
    for lib in c.libraries() {
        let held = c.library_items(&lib.id, &LibraryQuery::default()).len() as u32;
        assert!(lib.total_count >= held, "{} counts {held} items", lib.name);
    }
}

#[test]
fn every_home_section_has_items() {
    let c = fixtures::catalog();
    let home = c.home();
    assert_eq!(home.len(), c.sections().len());
    for s in &home {
        assert!(!s.items.is_empty(), "{}", s.section.title);
        assert_eq!(s.items.len(), s.section.item_ids.len());
    }
}

#[test]
fn libraries_fill_the_header_and_its_more_menu() {
    let c = fixtures::catalog();
    let names: Vec<&str> = c.libraries().iter().map(|l| l.name.as_str()).collect();
    assert_eq!(&names[..4], ["Movies", "Series", "Anime", "Audiobooks"]);
    assert!(names.len() > 8, "More needs a ninth name");
    let videos = c.library(fixtures::HOME_VIDEOS).unwrap();
    assert_eq!(videos.total_count, 4);
    assert_eq!(
        c.library_items(&videos.id, &LibraryQuery::default()).len(),
        4
    );
    assert_eq!(
        format::thousands(c.library(MOVIES).unwrap().total_count),
        "1,204"
    );
}

#[test]
fn profiles_have_initials() {
    let c = fixtures::catalog();
    let me = c.profile().unwrap();
    assert_eq!(me.initials(), "LH");
    assert!(me.is_primary);
    assert!(c.profiles().len() >= 3);
    assert!(c.profiles().iter().any(|p| p.is_child));
    let kids = c.profiles().iter().find(|p| p.is_child).unwrap();
    assert_eq!(kids.initials(), "K");
}

// ---- home ------------------------------------------------------------------------------

#[test]
fn home_matches_the_board() {
    let c = fixtures::catalog();
    let home = c.home();

    let hero = &home[0];
    assert_eq!(hero.section.section_type, SectionType::Featured);
    let ep = hero.items[0];
    assert_eq!(ep.heading(), "Tidewater");
    assert_eq!(ep.episode_long().unwrap(), "Season 2, episode 7");
    assert_eq!(ep.title, "The Breakwater");
    assert_eq!(
        format::remaining(ep.remaining_seconds().unwrap()),
        "18 min left"
    );
    assert_eq!(
        format::ends_at(c.now, ep.remaining_seconds().unwrap()),
        "Ends at 22:14"
    );
    let labels: Vec<_> = c.badges(ep).iter().map(|b| b.label()).collect();
    assert_eq!(labels, ["4K", "DV", "ATMOS"]);
    assert!((ep.progress().unwrap() - 0.62).abs() < 0.005);

    let cw = &home[1];
    assert_eq!(cw.section.title, "Continue watching");
    let shown: Vec<(&str, String)> = cw.items[..4]
        .iter()
        .map(|i| (i.heading(), i.continue_line()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Die Wache", "S1 E4, 31 min left".to_owned()),
            ("The Quiet Mile", "1 h 12 min left".to_owned()),
            ("Ember Station", "Next up: S3 E1".to_owned()),
            ("Low Tide Club", "48 min left".to_owned()),
        ]
    );
    let pct: Vec<u32> = cw.items[..4]
        .iter()
        .map(|i| i.progress().map_or(0, |p| (p * 100.0).round() as u32))
        .collect();
    assert_eq!(pct, [44, 36, 0, 54]);
    let scenes: Vec<Option<u8>> = cw.items[..4].iter().map(|i| i.backdrop.scene).collect();
    assert_eq!(scenes, [Some(3), Some(1), Some(4), Some(0)]);

    let recent = &home[2];
    assert_eq!(recent.section.title, "Recently added in Movies");
    assert!(recent.section.has_more);
    assert_eq!(
        titles(&recent.items),
        [
            "Salt Road",
            "Nachtzug",
            "Orbit Nine",
            "Glashaus",
            "Paper Tigers",
            "Kaltes Wasser",
            "Feldweg",
            "Marrow",
            "Seven Kilometres North"
        ]
    );
}

#[test]
fn continue_watching_is_the_shelf_plus_the_hero() {
    let c = fixtures::catalog();
    let computed: Vec<&str> = c
        .continue_watching()
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    let mut expected = vec![BREAKWATER];
    expected.extend(c.sections()[1].item_ids.iter().map(String::as_str));
    assert_eq!(computed, expected);
}

// ---- Tidewater ---------------------------------------------------------------------------

#[test]
fn tidewater_matches_the_board() {
    let c = fixtures::catalog();
    let s = c.item(TIDEWATER).unwrap();
    assert_eq!(
        c.facts(s),
        ["2021 to 2024", "3 seasons", "FSK 12", "Drama, Mystery"]
    );
    let ratings: Vec<(&str, &str)> = s
        .ratings
        .iter()
        .map(|r| (r.name.as_str(), r.display.as_str()))
        .collect();
    assert_eq!(
        ratings,
        [
            ("IMDb", "8.4"),
            ("TMDB", "81"),
            ("RT critics", "93"),
            ("RT audience", "88")
        ]
    );
    assert!(
        s.overview
            .as_deref()
            .unwrap()
            .starts_with("On a tidal island")
    );
    assert_eq!(c.next_up(TIDEWATER).unwrap().play_label(), "Resume S2 E7");

    let billing: Vec<(&str, Vec<&str>)> = c
        .billing(s)
        .into_iter()
        .filter(|l| l.job != "Directed by")
        .map(|l| (l.job, l.names))
        .collect();
    assert_eq!(
        billing,
        [
            ("Created by", vec!["Mara Lindqvist"]),
            (
                "Starring",
                vec!["Leila Haddad", "Tomasz Oren", "Per Aaltonen"]
            ),
            ("Music by", vec!["Ilse Brandt"]),
            ("Studio", vec!["Grauwerk Film"]),
            ("Network", vec!["Nordlicht"]),
        ]
    );

    let v = c.version(s).unwrap();
    assert_eq!(v.video_label(), "2160p Dolby Vision, HEVC");
    assert_eq!(
        v.default_audio().unwrap().label(),
        "TrueHD 7.1 Atmos, English"
    );
    assert_eq!(v.subtitles_line().unwrap(), "Subtitles: English, Deutsch");
    assert_eq!(
        PlayMethod::DirectPlay.on_this_device(),
        "Direct play on this device"
    );

    let tabs: Vec<&str> = c
        .seasons(TIDEWATER)
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(tabs, ["Season 1", "Season 2", "Season 3", "Specials"]);
}

#[test]
fn tidewater_season_two_matches_the_board() {
    let c = fixtures::catalog();
    let (total, watched) = c.season_tally(TIDEWATER_S2);
    assert_eq!(
        format::season_progress(total, watched),
        "8 episodes, 6 watched"
    );

    let eps = c.episodes(TIDEWATER_S2);
    assert_eq!(eps.len(), 9);
    let rows: Vec<(u32, &str, String, Option<String>)> = eps[5..]
        .iter()
        .map(|e| {
            (
                e.episode_number.unwrap(),
                e.title.as_str(),
                e.row_length(),
                e.row_date(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                6,
                "Slack Water",
                "49 min".into(),
                Some("21 Feb 2023".into())
            ),
            (
                7,
                "The Breakwater",
                "18 min left".into(),
                Some("28 Feb 2023".into())
            ),
            (8, "Spring Tide", "51 min".into(), Some("7 Mar 2023".into())),
            (9, "Undertow", "Airs 14 March".into(), None),
        ]
    );
    assert!(eps[5].is_played());
    assert!(eps[6].is_in_progress());
    assert!(!eps[7].is_played() && !eps[7].is_in_progress());
    assert!(eps[8].still.is_none());
    assert!(eps[8].overview.is_none());
    assert_eq!(eps[5].still.as_ref().unwrap().scene, Some(3));
    assert_eq!(eps[6].still.as_ref().unwrap().seed, "Tidewater 2x07");
    assert_eq!(eps[6].still.as_ref().unwrap().scene, Some(1));
    assert_eq!(eps[7].still.as_ref().unwrap().scene, Some(4));
    assert!(
        eps[6]
            .overview
            .as_deref()
            .unwrap()
            .starts_with("The storm closes")
    );

    let series = c.item(TIDEWATER).unwrap();
    assert_eq!(series.user.unplayed_count, Some(2 + 6 + 2));
}

#[test]
fn the_player_item_matches_the_board() {
    let c = fixtures::catalog();
    let ep = c.item(BREAKWATER).unwrap();
    assert_eq!(ep.heading(), "Tidewater");
    assert_eq!(ep.player_subtitle().unwrap(), "S2 E7, The Breakwater");
    assert_eq!(format::timecode(ep.position_seconds().unwrap()), "29:44");
    assert_eq!(format::timecode(ep.duration_seconds().unwrap()), "47:56");
    let v = &ep.versions[0];
    let ticks: Vec<u32> = v
        .chapter_ticks()
        .iter()
        .map(|t| (t * 100.0).round() as u32)
        .collect();
    assert_eq!(ticks, [6, 21, 37, 52, 74, 93]);
    let hovered = v.chapter_at(11.0 * 60.0 + 30.0).unwrap();
    assert_eq!(hovered.title, "The causeway");
    assert_eq!(hovered.thumbnail.seed, "Tidewater harbour");
    let intro = v.intro.unwrap();
    assert_eq!((intro.start / 2876.0 * 1000.0).round(), 16.0);
    assert_eq!(((intro.end - intro.start) / 2876.0 * 1000.0).round(), 42.0);
    let subs: Vec<(String, String)> = v
        .subtitle_tracks
        .iter()
        .map(|s| (s.label(), s.format_label()))
        .collect();
    assert_eq!(
        subs,
        [
            ("English".into(), "SRT".into()),
            ("English SDH".into(), "PGS".into()),
            ("Deutsch".into(), "SRT".into()),
            ("Deutsch (forced)".into(), "SRT".into()),
        ]
    );
    assert!(v.audio_tracks.len() > 1);
}

// ---- library -----------------------------------------------------------------------------

const GRID: [&str; 24] = [
    "The Long Harvest",
    "Salt Road",
    "Orbit Nine",
    "Nachtzug",
    "Glashaus",
    "Paper Tigers",
    "Kaltes Wasser",
    "The Quiet Mile",
    "Feldweg",
    "Low Tide Club",
    "Marrow",
    "Seven Kilometres North",
    "The Weir",
    "Hollow Season",
    "Brine",
    "Die Mühle",
    "Static Garden",
    "Northbound",
    "Kiln",
    "Copperhead Bay",
    "Winterkorn",
    "Second Sun",
    "Ashfall",
    "Rust Belt Hymn",
];

#[test]
fn movies_grid_opens_like_the_board() {
    let c = fixtures::catalog();
    let all = c.library_items(MOVIES, &LibraryQuery::default());
    assert!(all.len() > GRID.len(), "the grid must scroll");
    assert_eq!(titles(&all[..24]), GRID);
    let get = |t: &str| *all.iter().find(|i| i.title == t).unwrap();
    assert_eq!(get("The Long Harvest").year, Some(2024));
    assert!(get("Salt Road").is_played());
    assert!(get("Orbit Nine").is_uhd());
    let orbit: Vec<_> = get("Orbit Nine")
        .badges()
        .iter()
        .map(|b| b.label())
        .collect();
    assert_eq!(orbit, ["4K", "DV", "5.1"]);
    assert_eq!(
        (get("Nachtzug").progress().unwrap() * 100.0).round() as u32,
        46
    );
    assert_eq!(
        (get("The Weir").progress().unwrap() * 100.0).round() as u32,
        20
    );
    let uhd: Vec<&str> = all[..24]
        .iter()
        .filter(|i| i.is_uhd())
        .map(|i| i.title.as_str())
        .collect();
    assert_eq!(
        uhd,
        [
            "The Long Harvest",
            "Orbit Nine",
            "Glashaus",
            "Kaltes Wasser",
            "Feldweg",
            "Seven Kilometres North",
            "Northbound"
        ]
    );
}

#[test]
fn awkward_cases_exist() {
    let c = fixtures::catalog();
    let long = c.item(fixtures::LONG_TITLE).unwrap();
    assert!(long.title.len() > 60);
    let no_year = c.item(fixtures::NO_YEAR).unwrap();
    assert_eq!(no_year.year, None);
    assert!(no_year.ratings.is_empty());
    let done = c.item(fixtures::FINISHED_SERIES).unwrap();
    assert_eq!(done.show_status, Some(ShowStatus::Ended));
    assert!(done.is_played());
    assert_eq!(done.user.unplayed_count, Some(0));
    assert!(c.next_up(&done.id).is_none());
    let fresh = c.item(fixtures::UNSTARTED_SERIES).unwrap();
    assert_eq!(fresh.user.watched_count, Some(0));
    assert_eq!(
        c.next_up(&fresh.id).unwrap().episode_code().unwrap(),
        "S1 E1"
    );
    assert_eq!(c.facts(fresh)[0], "Since 2024");
    assert!(
        c.items()
            .iter()
            .any(|i| i.kind == Kind::Movie && !i.is_played() && !i.is_in_progress())
    );
    for kind in [
        Kind::Movie,
        Kind::Series,
        Kind::Season,
        Kind::Episode,
        Kind::Audiobook,
        Kind::Ebook,
        Kind::Podcast,
        Kind::Manga,
    ] {
        assert!(c.items().iter().any(|i| i.kind == kind), "{kind:?}");
    }
}

#[test]
fn sorting() {
    let c = fixtures::catalog();
    let q = |sort, order| LibraryQuery {
        sort,
        order,
        ..Default::default()
    };
    let by_title = c.library_items(MOVIES, &q(SortBy::Title, SortOrder::Ascending));
    assert_eq!(by_title[0].title, "Ashfall");
    assert!(
        by_title
            .windows(2)
            .all(|w| w[0].sort_title.to_lowercase() <= w[1].sort_title.to_lowercase())
    );
    // "The Long Harvest" files under L.
    let lh = by_title
        .iter()
        .position(|i| i.title == "The Long Harvest")
        .unwrap();
    assert_eq!(jump_letter(&by_title[lh].sort_title), 'L');

    let oldest = c.library_items(MOVIES, &q(SortBy::DateAdded, SortOrder::Ascending));
    assert_eq!(oldest.last().unwrap().title, "The Long Harvest");

    let newest = c.library_items(MOVIES, &q(SortBy::ReleaseDate, SortOrder::Descending));
    assert!(newest[0].year == Some(2024));
    assert_eq!(
        newest.last().unwrap().title,
        "Untitled Dune Tape",
        "no year sorts last"
    );
    let oldest = c.library_items(MOVIES, &q(SortBy::ReleaseDate, SortOrder::Ascending));
    assert_eq!(oldest[0].year, Some(2009));
    assert_eq!(oldest.last().unwrap().title, "Untitled Dune Tape");

    let rated = c.library_items(MOVIES, &q(SortBy::Rating, SortOrder::Descending));
    assert!(
        rated
            .windows(2)
            .all(|w| w[1].rating().is_none() || w[0].rating() >= w[1].rating())
    );

    let long = c.library_items(MOVIES, &q(SortBy::Runtime, SortOrder::Descending));
    assert!(
        long.windows(2)
            .all(|w| w[0].duration_seconds() >= w[1].duration_seconds())
    );

    let mut r1 = q(SortBy::Random, SortOrder::Descending);
    r1.seed = 7;
    let a = titles(&c.library_items(MOVIES, &r1));
    let b = titles(&c.library_items(MOVIES, &r1));
    assert_eq!(a, b, "same seed, same order");
    r1.seed = 8;
    assert_ne!(a, titles(&c.library_items(MOVIES, &r1)));
    let mut sorted = a.clone();
    sorted.sort_unstable();
    let mut all = titles(&c.library_items(MOVIES, &LibraryQuery::default()));
    all.sort_unstable();
    assert_eq!(sorted, all);

    assert_eq!(SortBy::DateAdded.label(), "Date added");
    assert_eq!(
        SortOrder::Descending.label(SortBy::DateAdded),
        "Newest first"
    );
    assert_eq!(
        SortOrder::Ascending.label(SortBy::DateAdded),
        "Oldest first"
    );
    let menu: Vec<_> = SortBy::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(
        menu,
        [
            "Date added",
            "Title",
            "Release date",
            "Rating",
            "Runtime",
            "Random"
        ]
    );
}

#[test]
fn filtering() {
    let c = fixtures::catalog();
    let with = |filter: Filter| {
        c.library_items(
            MOVIES,
            &LibraryQuery {
                filter,
                ..Default::default()
            },
        )
    };
    let unwatched = with(Filter {
        unwatched: true,
        ..Default::default()
    });
    assert!(unwatched.iter().all(|i| !i.is_played()));
    assert!(!unwatched.iter().any(|i| i.title == "Salt Road"));
    assert!(
        unwatched.iter().any(|i| i.title == "Nachtzug"),
        "in progress is unwatched"
    );

    let uhd = with(Filter {
        uhd: true,
        ..Default::default()
    });
    assert_eq!(uhd.len(), 9);
    assert!(uhd.iter().all(|i| i.is_uhd()));

    let genres = c.genres(MOVIES);
    assert!(genres.contains(&"Drama"));
    let drama = with(Filter {
        genre: Some("drama".into()),
        ..Default::default()
    });
    assert!(!drama.is_empty());
    assert!(drama.iter().all(|i| i.genres.iter().any(|g| g == "Drama")));

    let early_twenties = with(Filter {
        years: Some((2020, 2022)),
        ..Default::default()
    });
    assert!(
        early_twenties
            .iter()
            .all(|i| (2020..=2022).contains(&i.year.unwrap()))
    );
    assert!(!early_twenties.iter().any(|i| i.year.is_none()));
    assert_eq!(c.year_span(MOVIES), Some((2009, 2024)));

    let both = with(Filter {
        uhd: true,
        unwatched: true,
        years: Some((2022, 2022)),
        ..Default::default()
    });
    assert_eq!(titles(&both), ["Orbit Nine", "Feldweg"]);

    let text = with(Filter {
        text: Some("TIDE".into()),
        ..Default::default()
    });
    assert_eq!(titles(&text), ["Low Tide Club"]);
    assert!(Filter::default().is_empty());
    assert_eq!(
        titles(&c.search("salt")),
        ["The Salt Archivist", "Salt Road"]
    );
}

// ---- formatting --------------------------------------------------------------------------

#[test]
fn formatting_matches_the_board() {
    assert_eq!(format::runtime(112 * 60), "1 h 52 min");
    assert_eq!(format::runtime(49 * 60), "49 min");
    assert_eq!(format::runtime(120 * 60), "2 h");
    assert_eq!(format::runtime(29), "1 min");
    assert_eq!(format::remaining(1092), "18 min left");
    assert_eq!(format::remaining(4301), "1 h 12 min left");
    assert_eq!(format::timecode(1784), "29:44");
    assert_eq!(format::timecode(3723), "1:02:03");
    assert_eq!(
        format::ends_at(TimeOfDay::new(21, 56), 1092),
        "Ends at 22:14"
    );
    assert_eq!(
        format::ends_at(TimeOfDay::new(23, 50), 1800),
        "Ends at 0:20"
    );
    assert_eq!(format::episode_code(2, 7), "S2 E7");
    assert_eq!(format::episode_long(2, 7), "Season 2, episode 7");
    assert_eq!(format::season_name(0), "Specials");
    assert_eq!(format::year_range(2021, Some(2024)), "2021 to 2024");
    assert_eq!(format::year_range(2019, Some(2019)), "2019");
    assert_eq!(format::thousands(1204), "1,204");
    assert_eq!(format::thousands(999), "999");
    assert_eq!(format::thousands(1_000_000), "1,000,000");
    assert_eq!(format::count(3, "season", "seasons"), "3 seasons");
    assert_eq!(format::count(1, "season", "seasons"), "1 season");
    assert_eq!(format::season_progress(8, 6), "8 episodes, 6 watched");
    assert_eq!(format::season_progress(6, 0), "6 episodes");
    assert_eq!(format::date(Date::new(2023, 2, 21)), "21 Feb 2023");
    assert_eq!(format::airs(Date::new(2023, 3, 14)), "Airs 14 March");
    assert_eq!(
        Date::parse("2023-02-21T20:00:00Z"),
        Some(Date::new(2023, 2, 21))
    );
    assert_eq!(Date::parse("2023-13-01"), None);
    assert_eq!(sort_title("The Long Harvest"), "Long Harvest");
    assert_eq!(sort_title("Die Mühle"), "Mühle");
    assert_eq!(jump_letter("Mühle"), 'M');
    assert_eq!(jump_letter("Ärger"), 'A');
    assert_eq!(jump_letter("1917 Tapes"), '#');
}
