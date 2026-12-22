//! The detail page driven through a headless runtime.

use crate::model::ItemText;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::{self, Route, State};
use crate::model::fixtures::{BREAKWATER, TIDEWATER, TIDEWATER_S2};
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 2400.0);

fn runtime_on(route: Route) -> Runtime<State> {
    runtime_at(route, SIZE)
}

fn runtime_at(route: Route, size: (f32, f32)) -> Runtime<State> {
    let mut s = State::demo();
    s.go(route);
    let mut rt = Runtime::new(s, ui::view, size, Env::default());
    rt.on_key = Some(app::on_key);
    rt.poll = Some(app::poll);
    rt.frame(0.0);
    rt
}

fn click(rt: &mut Runtime<State>, key: &str) {
    assert!(rt.find(key).is_some(), "no element keyed {key}");
    rt.click(key);
    rt.frame(0.05);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.05);
}

fn shown(rt: &Runtime<State>, key: &str) -> bool {
    rt.find(key).is_some()
}

/// The pinned strip is always there. It takes the pointer and shows only once it takes over.
fn pinned(rt: &Runtime<State>) -> bool {
    let strip = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("detail-pinned"))
        .expect("the strip is always there");
    assert_eq!(strip.inert, !rt.state.shell.scrolled);
    !strip.inert
}

/// The number of the season the page shows.
fn shown_season(rt: &Runtime<State>) -> Option<u32> {
    super::target(&rt.state)
        .and_then(|t| t.season)
        .and_then(|x| x.season_number)
}

fn season_number(rt: &Runtime<State>, id: &str) -> Option<u32> {
    rt.state.catalog.item(id).and_then(|e| e.season_number)
}

#[test]
fn play_opens_the_player_on_the_episode_that_is_next_up() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    let next = rt
        .state
        .catalog
        .next_up(TIDEWATER)
        .map(|e| e.id.clone())
        .expect("Tidewater has an episode next up");
    click(&mut rt, "detail-play");
    assert_eq!(rt.state.route, Route::Player(next));
}

#[test]
fn the_page_opens_on_the_season_of_the_episode_next_up() {
    let rt = runtime_on(Route::Detail(TIDEWATER.into()));
    // Next up is S2 E7, so its row shows and the second segment is the selected one.
    assert!(shown(&rt, &format!("detail-ep-{BREAKWATER}")));
    assert_eq!(shown_season(&rt), Some(2));
}

#[test]
fn picking_a_season_shows_its_episodes() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    click(&mut rt, "detail-seasons-0");
    assert_eq!(shown_season(&rt), Some(1));
    let season = rt
        .state
        .catalog
        .season(TIDEWATER, 1)
        .map(|x| x.id.clone())
        .expect("a first season");
    let eps: Vec<String> = rt
        .state
        .catalog
        .episodes(&season)
        .iter()
        .map(|e| e.id.clone())
        .collect();
    assert!(!eps.is_empty());
    // Every season has its own strip of episode cards.
    let first_shown = eps.iter().any(|e| shown(&rt, &format!("detail-ep-{e}")));
    assert!(first_shown, "no row of season 1 shows");
    assert!(!shown(&rt, &format!("detail-ep-{BREAKWATER}")));
}

#[test]
fn pressing_an_episode_card_opens_the_player_on_it() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    let ep = rt
        .state
        .catalog
        .episodes(TIDEWATER_S2)
        .into_iter()
        .rev()
        .find(|e| e.availability == crate::model::Availability::Available)
        .map(|e| e.id.clone())
        .expect("season 2 has episodes");
    click(&mut rt, &format!("detail-ep-{ep}"));
    assert_eq!(rt.state.route, Route::Player(ep));
}

#[test]
fn a_season_is_a_horizontal_shelf_including_its_watched_run() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    for _ in 0..5 {
        rt.frame(1. / 60.);
    }
    let episodes = rt.state.catalog.episodes(TIDEWATER_S2);
    let rects: Vec<_> = episodes
        .iter()
        .map(|item| rt.presented(&format!("detail-ep-{}", item.id)).unwrap().0)
        .collect();
    assert!(
        rects
            .windows(2)
            .all(|pair| pair[0][0] < pair[1][0] && (pair[0][1] - pair[1][1]).abs() < 1.)
    );
    let current = rt.presented(&format!("detail-ep-{BREAKWATER}")).unwrap().0;
    assert!(
        current[0] >= 0. && current[0] + current[2] <= SIZE.0,
        "{current:?}"
    );
    click(&mut rt, "detail-episode-list-prev");
    for _ in 0..60 {
        rt.frame(1. / 60.);
    }
    let new_x = rt.presented(&format!("detail-ep-{BREAKWATER}")).unwrap().0[0];
    assert!(new_x > current[0]);
}

#[test]
fn marking_as_watched_changes_the_catalogue() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    assert!(
        rt.state
            .catalog
            .series_episodes(TIDEWATER)
            .iter()
            .any(|e| !e.is_played())
    );
    click(&mut rt, "detail-watched");
    let available =
        |e: &&&crate::model::Item| e.availability == crate::model::Availability::Available;
    assert!(
        rt.state
            .catalog
            .series_episodes(TIDEWATER)
            .iter()
            .filter(available)
            .all(|e| e.is_played())
    );
    assert!(rt.state.toasts.current().is_some());
    click(&mut rt, "detail-watched");
    assert!(
        rt.state
            .catalog
            .series_episodes(TIDEWATER)
            .iter()
            .filter(available)
            .all(|e| !e.is_played())
    );
}

#[test]
fn an_episode_card_marks_one_episode() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    assert!(!rt.state.catalog.item(BREAKWATER).unwrap().is_played());
    click(&mut rt, &format!("detail-ep-watched-{BREAKWATER}"));
    assert!(rt.state.catalog.item(BREAKWATER).unwrap().is_played());
    assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
}

#[test]
fn watchlist_and_favourite_toggle_on_the_item() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    let before = rt.state.catalog.item(TIDEWATER).unwrap().user.clone();
    click(&mut rt, "detail-watchlist");
    click(&mut rt, "detail-favourite");
    let after = &rt.state.catalog.item(TIDEWATER).unwrap().user;
    assert_eq!(after.in_watchlist, !before.in_watchlist);
    assert_eq!(after.is_favorite, !before.is_favorite);
}

#[test]
fn an_episode_id_in_the_route_selects_its_season() {
    let s1 = {
        let s = State::demo();
        s.catalog
            .season(TIDEWATER, 1)
            .and_then(|x| s.catalog.episodes(&x.id).first().map(|e| e.id.clone()))
            .expect("season 1 has an episode")
    };
    let rt = runtime_on(Route::Detail(s1.clone()));
    assert_eq!(season_number(&rt, &s1), Some(1));
    assert_eq!(shown_season(&rt), Some(1));
    // The page is the series' page.
    let title = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("detail-title"))
        .and_then(|e| e.text);
    assert_eq!(title.as_deref(), Some("Tidewater"));
}

#[test]
fn a_season_id_in_the_route_selects_it() {
    let rt = runtime_on(Route::Detail(TIDEWATER_S2.into()));
    assert_eq!(shown_season(&rt), Some(2));
}

#[test]
fn escape_returns_to_the_page_before() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    assert_eq!(rt.state.history.last(), Some(&Route::Home));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn escape_with_no_history_opens_home() {
    let mut s = State::demo();
    s.route = Route::Detail(TIDEWATER.into());
    s.history.clear();
    let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
    rt.on_key = Some(app::on_key);
    rt.frame(0.0);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn the_more_menu_opens_and_says_what_needs_a_server() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    click(&mut rt, "detail-more-trigger");
    assert!(rt.state.menus.is(super::actions::MORE_MENU));
    click(&mut rt, "detail-more-item-refresh");
    assert!(!rt.state.menus.is(super::actions::MORE_MENU));
    let toast = rt.state.toasts.current().expect("a toast");
    assert!(toast.message.contains("server"), "{}", toast.message);
}

#[test]
fn a_film_has_no_seasons_and_plays_itself() {
    let film = super::tests_support::partly_watched_film(&State::demo());
    let mut rt = runtime_on(Route::Detail(film.clone()));
    assert!(!shown(&rt, "detail-episodes"));
    assert!(shown(&rt, "detail-billing") || shown(&rt, "detail-overview"));
    click(&mut rt, "detail-play");
    assert_eq!(rt.state.route, Route::Player(film));
}

#[test]
fn long_titles_step_down_and_never_truncate() {
    use super::hero::title_fit;
    use crate::ui::font;
    let short = title_fit("Tidewater", 1280.0, 1040.0);
    assert_eq!(short.style.size, font::DISPLAY_XL.size);
    assert_eq!(short.lines, 1);
    let s = State::demo();
    let long = &s
        .catalog
        .item(crate::model::fixtures::LONG_TITLE)
        .unwrap()
        .title;
    let fit = title_fit(long, 1280.0, 1040.0);
    assert!(fit.style.size < font::DISPLAY_XL.size);
    let small = title_fit(long, 640.0, 592.0);
    assert!(small.style.size <= font::DISPLAY_M.size);
}

fn scroll_to(rt: &mut Runtime<State>, y: f32) {
    rt.update(|_, tx| tx.scroll_to_instant(ui::shell::SCROLL_KEY, 0., y));
    for _ in 0..4 {
        rt.frame(1. / 60.);
    }
}

#[test]
fn pinned_actions_take_over_when_the_main_actions_reach_the_header() {
    for size in [(640., 360.), (1268., 720.)] {
        let mut rt = runtime_at(Route::Detail(TIDEWATER.into()), size);
        let header = crate::theme::tok::size::HEADER;
        let y = rt.presented("detail-play").unwrap().0[1];
        assert!(!pinned(&rt));
        scroll_to(&mut rt, y - header - 5.);
        assert!(!pinned(&rt), "button still visible at {size:?}");
        scroll_to(&mut rt, y - header + 5.);
        let [x, top, w, h] = rt
            .presented("detail-pinned")
            .expect("the main button is partly under the navigation")
            .0;
        assert_eq!((x, top, w), (0., header, size.0));
        assert!(h <= 66.);
        let right = rt.presented("detail-pinned-favourite").unwrap().0;
        assert!(right[0] + right[2] <= size.0 - ui::shell::margin(size.0) + 1.);
        let ep = rt.state.catalog.item(BREAKWATER).unwrap();
        let context = ep.player_subtitle().unwrap();
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_ref() == Some(&context))
        );
        let listed = rt.state.catalog.item(TIDEWATER).unwrap().user.in_watchlist;
        let fav = rt.state.catalog.item(TIDEWATER).unwrap().user.is_favorite;
        click(&mut rt, "detail-pinned-watchlist");
        click(&mut rt, "detail-pinned-favourite");
        let item = rt.state.catalog.item(TIDEWATER).unwrap();
        assert_eq!(
            (item.user.in_watchlist, item.user.is_favorite),
            (!listed, !fav)
        );
        click(&mut rt, "detail-pinned-top");
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        assert!(!pinned(&rt));
        assert_eq!(shown_season(&rt), Some(2));
        scroll_to(&mut rt, 550.);
        click(&mut rt, "detail-pinned-play");
        assert_eq!(rt.state.route, Route::Player(BREAKWATER.into()));
    }
}

#[test]
fn the_pinned_film_resumes_the_same_item_in_a_short_window() {
    let film = super::tests_support::partly_watched_film(&State::demo());
    let mut rt = runtime_at(Route::Detail(film.clone()), (640., 360.));
    scroll_to(&mut rt, 900.);
    click(&mut rt, "detail-pinned-play");
    assert_eq!(rt.state.route, Route::Player(film));
}

#[test]
fn a_short_film_page_keeps_resume_and_the_synopsis_clear_of_the_header() {
    let film = super::tests_support::partly_watched_film(&State::demo());
    let mut rt = runtime_at(Route::Detail(film.clone()), (640., 360.));
    rt.update(|s, _| {
        let version = s.catalog.item(BREAKWATER).unwrap().versions[0].clone();
        let item = s.catalog.item_mut(&film).unwrap();
        item.overview = Some("An evening at the drive-in.".into());
        item.crew.clear();
        item.cast.clear();
        item.studios.clear();
        item.networks.clear();
        // This fixture has no optional shelves below the short synopsis.
        item.genres.clear();
        item.versions = vec![version.clone(), version];
    });
    rt.frame(0.);
    scroll_to(&mut rt, 900.);
    let [_, y, _, h] = rt
        .presented("detail-pinned")
        .expect("Resume stays available")
        .0;
    let overview = rt.presented("detail-overview").unwrap().0[1];
    assert!(overview >= y + h, "the banner covers the synopsis");
    click(&mut rt, "detail-pinned-play");
    assert_eq!(rt.state.route, Route::Player(film));
}

#[test]
fn the_star_sits_by_the_figures_on_the_year_line() {
    for size in [(640., 360.), (1268., 720.)] {
        let rt = runtime_at(Route::Detail(TIDEWATER.into()), size);
        let elements = rt.elements();
        let bounds = |text: &str| {
            elements
                .iter()
                .find(|e| e.text.as_deref() == Some(text))
                .expect(text)
                .rect
        };
        let star = elements
            .iter()
            .find(|e| e.role == "icon" && e.path.contains("/detail-score/"))
            .expect("rating star")
            .rect;
        let digits = bounds("8.4");
        let year = bounds("2021 to 2024");
        assert_eq!((digits[1], digits[3]), (year[1], year[3]));

        // The middle of the visible figures is a little above the line box centre.
        let centre = |r: [f32; 4]| r[1] + r[3] / 2.;
        assert!((0.5..=1.).contains(&(centre(digits) - centre(star))));
        assert!((0.0..=3.).contains(&(digits[0] - star[0] - star[2])));
    }
}

#[test]
fn the_first_rating_is_inline_and_credits_keep_their_case() {
    for size in [(640., 360.), (1268., 720.)] {
        let mut rt = runtime_at(Route::Detail(TIDEWATER.into()), size);
        let facts = rt.presented("detail-facts").unwrap().0;
        let score = rt.presented("detail-score").unwrap().0;
        assert!((facts[1] - score[1]).abs() <= 2.);
        let words: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        for word in [
            "8.4",
            "Starring",
            "Leila Haddad, Tomasz Oren, Per Aaltonen",
            "Studio",
            "Grauwerk Film",
        ] {
            assert!(words.iter().any(|v| v == word), "{word}");
        }
        assert!(
            !words
                .iter()
                .any(|v| matches!(v.as_str(), "IMDb" | "RT critics" | "TMDB" | "8.1"))
        );
        rt.update(|s, _| {
            let item = s.catalog.item_mut(TIDEWATER).unwrap();
            item.ratings[0].score = 86.5;
            item.studios
                .extend(["Second studio".into(), "Third studio".into()]);
        });
        rt.frame(0.);
        let words: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(words.iter().any(|v| v == "8.7"));
        assert!(words.iter().any(|v| v == "Grauwerk Film"));
        rt.update(|s, _| s.catalog.item_mut(TIDEWATER).unwrap().ratings.clear());
        rt.frame(0.);
        assert!(!shown(&rt, "detail-score"));
    }
}

#[test]
fn change_version_only_appears_for_a_choice_of_files() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    assert!(shown(&rt, "detail-version"));
    assert!(!shown(&rt, "detail-version-change"));
    rt.update(|s, _| {
        let versions = &mut s.catalog.item_mut(BREAKWATER).unwrap().versions;
        let mut second = versions[0].clone();
        second.edition = Some("Theatrical".into());
        versions.push(second);
    });
    rt.frame(0.);
    click(&mut rt, "detail-version-change");
    assert!(rt.state.menus.is(super::actions::VERSION_MENU));
    assert!(rt.elements().iter().any(|e| {
        e.text
            .as_ref()
            .is_some_and(|text| text.contains("Theatrical"))
    }));
}

#[test]
fn the_back_button_pops_each_title_even_after_scrolling() {
    let mut rt = runtime_at(Route::Detail(TIDEWATER.into()), (1280., 720.));
    rt.update(|s, _| s.go(Route::Detail("movie-salt-road".into())));
    rt.frame(0.);
    scroll_to(&mut rt, 900.);
    assert!(shown(&rt, "header-place-home"));
    click(&mut rt, "header-back");
    assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
    click(&mut rt, "header-back");
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn credits_and_recommendations_have_their_own_rows() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    assert!(shown(&rt, "detail-person-0"));
    assert!(shown(&rt, "detail-similar-0"));
    click(&mut rt, "detail-similar-0");
    assert!(matches!(&rt.state.route,Route::Detail(id) if id != TIDEWATER));
    click(&mut rt, "header-back");
    assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
}

#[test]
fn a_person_links_to_their_titles_and_keeps_back_history() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    click(&mut rt, "detail-person-0");
    let route = rt.state.route.clone();
    assert!(matches!(route, Route::Person(_)));
    assert!(shown(&rt, "person-name"));
    click(&mut rt, "person-title-0");
    assert!(matches!(rt.state.route, Route::Detail(_)));
    click(&mut rt, "header-back");
    assert_eq!(rt.state.route, route);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
}

#[test]
fn first_season_fetch_reserves_the_episode_row() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    let before = rt.presented("detail-person-0").unwrap().0[1];
    rt.update(|s, _| s.screens.detail.loading_episodes = true);
    rt.frame(0.);
    assert!(!shown(&rt, &format!("detail-ep-{BREAKWATER}")));
    let loading = rt.presented("detail-person-0").unwrap().0[1];
    assert!(
        (before - loading).abs() < 1.,
        "cast shifted from {before} to {loading}"
    );
}
