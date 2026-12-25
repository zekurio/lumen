use super::*;
const LIBRARY: &str = "movies";

#[test]
fn replacing_episode_links_updates_both_indices() {
    let mut episode = Item::new("e", Kind::Episode, "shows", "Pilot");
    episode.season_number = Some(1);
    episode.series_id = Some("old".into());
    episode.season_id = Some("old-season".into());
    let mut c = Catalog::new(vec![], vec![episode.clone()], vec![], vec![]);
    let seq = c.change_seq();
    episode.series_id = Some("new".into());
    episode.season_id = Some("new-season".into());
    c.update_episode_links(&episode);
    assert!(c.change_seq() > seq);
    assert!(c.episodes("old-season").is_empty());
    assert!(c.series_episodes("old").is_empty());
    assert_eq!(c.episodes("new-season")[0].id, "e");
    assert_eq!(c.series_episodes("new")[0].id, "e");
}

#[test]
fn artwork_debug_output_omits_the_address() {
    let mut item = Item::new("one", Kind::Movie, LIBRARY, "Film");
    item.poster.remote = Some(ImageRef::new("private-location".into()));
    assert!(!format!("{item:?}").contains("private-location"));
}

#[test]
fn repeated_home_cards_keep_progress_only_within_the_same_response() {
    let mut catalog = Catalog::new(vec![], vec![], vec![], vec![]);
    let added = Item::new("one", Kind::Movie, LIBRARY, "Signal Garden");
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

fn library(id: &str, kind: LibraryKind) -> Library {
    Library {
        id: id.into(),
        name: id.into(),
        kind,
        sort_order: 0,
        total_count: 0,
    }
}

#[test]
fn films_and_series_span_the_libraries_that_hold_them() {
    let libraries = vec![
        library("films", LibraryKind::Movies),
        library("mixed", LibraryKind::Mixed),
        library("shows", LibraryKind::Series),
        library("audio", LibraryKind::Audiobooks),
        library("lumen:watchlist", LibraryKind::Movies),
    ];
    let items = vec![
        Item::new("a", Kind::Movie, "films", "A"),
        Item::new("b", Kind::Movie, "mixed", "B"),
        Item::new("c", Kind::Series, "mixed", "C"),
        Item::new("d", Kind::Series, "shows", "D"),
    ];
    let mut c = Catalog::new(libraries, items, vec![], vec![]);
    let titles = |c: &Catalog, id: &str| -> Vec<String> {
        let query = LibraryQuery {
            sort: SortBy::Title,
            order: SortOrder::Ascending,
            ..LibraryQuery::default()
        };
        let items = c.library_items(id, &query);
        items.iter().map(|i| i.title.clone()).collect()
    };
    assert_eq!(titles(&c, MOVIES), ["A", "B"]);
    assert_eq!(titles(&c, SHOWS), ["C", "D"]);
    // A mixed library gives each list only its own kind.
    assert_eq!(titles(&c, &Span::part(MOVIES, "mixed")), ["B"]);
    let parts: Vec<_> = c.parts(MOVIES).map(|lib| lib.name.clone()).collect();
    assert_eq!(parts, ["films", "mixed"]);
    // The server's own page of a list wins, and its total survives a refresh of Home.
    c.append_page(MOVIES, vec!["b".into()], Some(7), true);
    assert_eq!(titles(&c, MOVIES), ["B"]);
    c.replace_home(vec![library("films", LibraryKind::Movies)], vec![], vec![]);
    assert_eq!(c.library(MOVIES).unwrap().total_count, 7);
    assert_eq!(c.parts(MOVIES).count(), 0);
    assert!(c.library(SHOWS).is_none());
}

#[test]
fn a_span_is_told_from_a_library() {
    let part = Span::part(SHOWS, "7");
    let span = Span::parse(&part).unwrap();
    assert_eq!((span.kind, span.library), (Kind::Series, Some("7")));
    assert_eq!(Span::parse(MOVIES).unwrap().library, None);
    assert_eq!(Span::parse("7"), None);
    assert_eq!(Span::parse("lumen:watchlist"), None);
}

#[test]
fn a_score_an_age_and_a_language_narrow_a_library() {
    let film = |id: &str, score: Option<f32>, age: &str, language: &str| {
        let mut film = Item::new(id, Kind::Movie, "films", id);
        film.ratings = score
            .map(|score| Rating {
                name: "IMDb".into(),
                display: String::new(),
                score,
            })
            .into_iter()
            .collect();
        film.content_rating = Some(age.into());
        film.original_language = Some(language.into());
        film
    };
    let items = vec![
        film("a", Some(79.6), "FSK 12", "de"),
        film("b", Some(79.4), "FSK 6", "ger"),
        film("c", None, "FSK 16", "ko"),
    ];
    let catalog = Catalog::new(vec![], items, vec![], vec![]);
    let found = |filter: Filter| -> Vec<&str> {
        let query = LibraryQuery {
            sort: SortBy::Title,
            order: SortOrder::Ascending,
            filter,
            seed: 0,
        };
        let items = catalog.library_items("films", &query);
        items.into_iter().map(|item| &*item.id).collect()
    };
    // The page shows 79.6 as 8.0 and 79.4 as 7.9.
    let score = |from, to| Filter {
        score: Some((from, to)),
        ..Filter::default()
    };
    assert_eq!(found(score(80, 100)), ["a"]);
    assert_eq!(found(score(70, 100)), ["a", "b"]);
    assert_eq!(found(score(75, 79)), ["b"]);
    let age = Filter {
        content_rating: Some("FSK 16".into()),
        ..Filter::default()
    };
    assert_eq!(found(age), ["c"]);
    let german = Filter {
        original_language: Some("de,ger".into()),
        ..Filter::default()
    };
    assert_eq!(found(german), ["a", "b"]);
    assert_eq!(
        catalog.content_ratings("films"),
        ["FSK 6", "FSK 12", "FSK 16"]
    );
    assert_eq!(catalog.original_languages("films"), ["de", "ger", "ko"]);
}

#[test]
fn the_part_of_a_list_with_some_tracks_has_an_id_of_its_own() {
    let mut filter = Filter::default();
    assert_eq!(filter.list("7"), "7");
    filter.subtitles = Some("en".into());
    let id = filter.list("7");
    assert_eq!(Filter::split_list(&id), ("7", None, Some("en")));
    filter.audio = Some("de,ger".into());
    let id = filter.list(MOVIES);
    let parts = (MOVIES, Some("de,ger"), Some("en"));
    assert_eq!(Filter::split_list(&id), parts);
}
