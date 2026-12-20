//! The detail page driven through a headless runtime.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::{self, Route, State};
use crate::model::fixtures::{BREAKWATER, TIDEWATER, TIDEWATER_S2};
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 2400.0);

fn runtime_on(route: Route) -> Runtime<State> {
    let mut s = State::demo();
    s.go(route);
    let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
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
    // Every episode of season 1 has a row, or sits in the folded line.
    let first_shown = eps.iter().any(|e| shown(&rt, &format!("detail-ep-{e}")));
    assert!(first_shown, "no row of season 1 shows");
    assert!(!shown(&rt, &format!("detail-ep-{BREAKWATER}")));
}

#[test]
fn pressing_an_episode_row_opens_the_player_on_it() {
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
fn showing_the_folded_episodes_lists_them() {
    let mut rt = runtime_on(Route::Detail(TIDEWATER.into()));
    let (first, _) = rt
        .state
        .catalog
        .folded_watched(TIDEWATER_S2)
        .expect("season 2 folds its watched run");
    let first_id = rt
        .state
        .catalog
        .episodes(TIDEWATER_S2)
        .into_iter()
        .find(|e| e.episode_number == Some(first))
        .map(|e| e.id.clone())
        .expect("the first folded episode");
    assert!(!shown(&rt, &format!("detail-ep-{first_id}")));
    click(&mut rt, "detail-fold-show");
    assert!(shown(&rt, &format!("detail-ep-{first_id}")));
    assert!(!shown(&rt, "detail-fold"));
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
fn an_episode_row_marks_one_episode() {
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
