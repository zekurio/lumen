//! Home: the hero and the shelves the server sends.

mod empty;
mod hero;
mod layout;
mod shelves;
pub(super) use shelves::poster;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rune::{Cx, El, KeyEvent, Tx, col};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::State;
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::shell::{self, Chrome, Page};

use layout::Metrics;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen {
    /// Where to scroll the page when it next opens, for a scene that shows it scrolled.
    pub start_at: Option<f32>,
}

/// A hash of the theme, so memoised parts rebuild when it changes.
fn theme_rev(t: &Theme) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{t:?}").hash(&mut h);
    h.finish()
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let m = Metrics::new(w, h);
    let c = &s.catalog;
    let Some(hero) = hero::item(c) else {
        // Nothing at all to show: say so under a solid header.
        let body = empty::empty(t, m.margin, h - size::HEADER);
        return shell::page(s, t, cx, Page::new(body));
    };
    let rev = theme_rev(t) ^ c.revision;
    let hero_id = hero.id.clone();
    let body = col()
        .key("home")
        .w_full()
        .pb(space::S7)
        .on_mount(|s: &mut State, tx: &mut Tx| {
            // The scroll waits for the frame after the page is laid out, in `poll`, so the
            // header sees it and turns solid.
            if s.screens.home.start_at.is_some() {
                tx.wake_at(tx.clock());
            }
        })
        .child(
            col()
                .w_full()
                .fill(t.ink)
                .pb(m.section_gap)
                .child(hero::art(s, hero, t, &m, rev))
                .child(hero::copy(s, hero, t, &m, cx)),
        )
        .children(shelves::shelves(c, Some(&hero_id), t, &m, rev, cx));
    let menus = hero::menu(s, t);
    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .chrome(Chrome::OverArt)
            .hero(m.hero_h)
            .overlays(menus),
    )
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(_s: &mut State, _key: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// The page's turn between frames. True when it changed something. Scrolls the page to where
/// a scene asked it to open.
pub fn poll(s: &mut State, _now: f64, tx: &mut Tx) -> bool {
    match s.screens.home.start_at.take() {
        Some(y) => {
            tx.scroll_to_instant(shell::SCROLL_KEY, 0.0, y);
            true
        }
        None => false,
    }
}

/// The demo catalogue as a profile that has watched nothing: no progress, no watched marks,
/// and no continue watching or next up rows from the server.
#[cfg(any(debug_assertions, test))]
fn fresh(s: &mut State) {
    use crate::model::{Catalog, SectionType};
    let c = &s.catalog;
    let mut items = c.items().to_vec();
    for item in &mut items {
        item.user.played = false;
        item.user.position_seconds = None;
        item.user.progress_updated_at = None;
        item.user.unplayed_count = None;
        item.user.watched_count = None;
    }
    let sections = c
        .sections()
        .iter()
        .filter(|x| {
            !matches!(
                x.section_type,
                SectionType::ContinueWatching | SectionType::NextUp
            )
        })
        .cloned()
        .collect();
    s.catalog = Catalog::new(
        c.libraries().to_vec(),
        items,
        sections,
        c.profiles().to_vec(),
    );
}

/// Signed in to a server that has nothing for this profile.
#[cfg(any(debug_assertions, test))]
fn emptied(s: &mut State) {
    s.catalog = crate::model::Catalog::new(Vec::new(), Vec::new(), Vec::new(), Vec::new());
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("home", |s| {
        *s = State::demo();
        s.route = crate::app::Route::Home;
    }),
    ("home-empty", |s| {
        *s = State::demo();
        emptied(s);
    }),
    ("home-fresh", |s| {
        *s = State::demo();
        fresh(s);
    }),
    ("home-scrolled", |s| {
        *s = State::demo();
        s.screens.home.start_at = Some(520.0);
        // The header learns of a scroll only when it changes, and this page opens scrolled.
        s.shell.scrolled = true;
    }),
];

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    use super::*;
    use crate::app::Route;
    use crate::model::fixtures::{BREAKWATER, TIDEWATER};
    use crate::ui;

    fn runtime(state: State, size: (f32, f32)) -> Runtime<State> {
        let mut rt = Runtime::new(state, ui::view, size, Env::default());
        for f in ui::font::FILES {
            rt.add_font(*f);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        rt
    }

    fn home() -> Runtime<State> {
        runtime(State::demo(), (1280.0, 2400.0))
    }

    fn keys(rt: &Runtime<State>) -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.key).collect()
    }

    #[test]
    fn the_hero_play_opens_the_player_on_the_episode() {
        let mut rt = home();
        rt.click("home-hero-play");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Player(BREAKWATER.into()));
    }

    #[test]
    fn a_fresh_profile_plays_the_featured_episode() {
        let mut s = State::demo();
        fresh(&mut s);
        let mut rt = runtime(s, (1280.0, 2400.0));
        assert!(!keys(&rt).iter().any(|k| k.starts_with("home-sec-continue")));
        assert!(!keys(&rt).iter().any(|k| k == "home-hero-progress"));
        rt.click("home-hero-play");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Player(BREAKWATER.into()));
    }

    #[test]
    fn the_hero_secondary_opens_the_series() {
        let mut rt = home();
        rt.click("home-hero-info");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
    }

    #[test]
    fn pressing_a_poster_opens_its_page() {
        let mut rt = home();
        rt.click("home-sec-recent-movies-0");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Detail("movie-salt-road".into()));
    }

    #[test]
    fn pressing_a_series_poster_opens_the_series() {
        let mut rt = home();
        rt.click("home-sec-recent-series-1");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Detail(TIDEWATER.into()));
    }

    #[test]
    fn pressing_a_continue_tile_opens_its_details() {
        let mut rt = home();
        rt.click("home-sec-continue-0");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Detail("die-wache-s01e04".into()));
        assert!(rt.state.back());
        rt.frame(0.0);
        rt.click("home-sec-continue-1");
        rt.frame(0.0);
        assert_eq!(rt.state.route, Route::Detail("movie-the-quiet-mile".into()));
    }

    #[test]
    fn explicit_play_and_more_are_independent_of_the_card() {
        for (index, id) in [(0, "die-wache-s01e04"), (1, "movie-the-quiet-mile")] {
            let mut rt = home();
            let tile = format!("home-sec-continue-{index}");
            let (x, y) = rt.find(&tile).unwrap();
            rt.pointer_move(x, y);
            rt.frame(0.25);
            let before = rt.state.catalog.item(id).unwrap().user.is_favorite;
            rt.click(&format!("{tile}-more"));
            rt.frame(0.1);
            assert!(rt.state.menus.is("card-actions"));
            rt.click(&crate::ui::kit::overlay::menu::item_key(
                "card-actions",
                "favourite",
            ));
            rt.frame(0.1);
            assert_eq!(rt.state.route, Route::Home);
            assert_ne!(before, rt.state.catalog.item(id).unwrap().user.is_favorite);
            rt.pointer_move(x, y);
            rt.frame(0.25);
            rt.click(&format!("{tile}-play"));
            rt.frame(0.);
            assert_eq!(rt.state.route, Route::Player(id.into()));
        }
    }

    #[test]
    fn see_all_opens_the_library() {
        let mut rt = home();
        rt.click("home-sec-recent-movies-see-all");
        rt.frame(0.0);
        assert_eq!(
            rt.state.route,
            Route::Library(crate::model::fixtures::MOVIES.into())
        );
    }

    #[test]
    fn shelves_follow_the_server_order() {
        let rt = home();
        let ks = keys(&rt);
        let wanted = [
            "home-sec-continue",
            "home-sec-recent-movies",
            "home-sec-recent-series",
            "home-sec-recent-audiobooks",
        ];
        let order: Vec<&String> = ks.iter().filter(|k| wanted.contains(&k.as_str())).collect();
        assert_eq!(
            order,
            [
                "home-sec-continue",
                "home-sec-recent-movies",
                "home-sec-recent-series",
                "home-sec-recent-audiobooks"
            ]
        );
    }

    #[test]
    fn paging_keeps_complete_cards_aligned_and_skips_rows_that_fit() {
        let mut rt = home();
        let k = keys(&rt);
        assert!(k.iter().any(|key| key == "home-sec-continue-next"));
        assert!(!k.iter().any(|key| key == "home-sec-recent-series-next"));
        assert!(!k.iter().any(|key| key == "home-sec-recent-series-prev"));
        let start = rt.presented("home-sec-continue-0").unwrap().0;
        let third = rt.presented("home-sec-continue-2").unwrap().0;
        let poster = rt.presented("home-sec-recent-movies-1").unwrap().0;
        assert!((third[0] + third[2] + start[0] - 1280.).abs() < 1.);
        assert!((poster[0] + poster[2] - start[0] - start[2]).abs() < 1.);
        for (dir, first) in [("next", 3), ("next", 4), ("prev", 1), ("prev", 0)] {
            rt.click(&format!("home-sec-continue-{dir}"));
            for _ in 0..45 {
                rt.frame(1. / 60.);
            }
            let tile = rt
                .presented(&format!("home-sec-continue-{first}"))
                .unwrap()
                .0;
            assert!(
                (tile[0] - start[0]).abs() < 1.,
                "{dir}: expected tile {first} on the margin, got {tile:?}"
            );
        }
    }

    #[test]
    fn a_vertical_wheel_over_a_shelf_scrolls_the_page_and_sideways_only_moves_the_shelf() {
        let mut rt = runtime(State::demo(), (1280., 840.));
        let tile = "home-sec-continue-1";
        let (x, y) = rt.find(tile).unwrap();
        rt.wheel(x, y, -120.);
        for _ in 0..30 {
            rt.frame(1. / 60.);
        }
        let (x2, y2) = rt.find(tile).unwrap();
        assert!(
            (x2 - x).abs() < 1. && y2 < y - 10.,
            "from {x}, {y} to {x2}, {y2}"
        );
        rt.wheel_xy(x2, y2, -360., 0.);
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        let (x3, y3) = rt.find(tile).unwrap();
        assert!(
            x3 < x2 - 100. && (y3 - y2).abs() < 1.,
            "from {x2}, {y2} to {x3}, {y3}"
        );
    }

    #[test]
    fn left_and_right_move_along_a_shelf() {
        let mut rt = home();
        rt.focus_by_role_in(
            "home-sec-recent-movies-tiles",
            "button",
            "Salt Road, 2019, watched",
        );
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some("home-sec-recent-movies-0"));
        let right = KeyEvent {
            key: Key::Right,
            mods: Mods::default(),
        };
        rt.key(right.clone());
        rt.frame(0.0);
        assert_eq!(rt.presented_focus_key(), Some("home-sec-recent-movies-1"));
    }

    #[test]
    fn the_empty_catalogue_says_what_to_do() {
        let mut s = State::demo();
        emptied(&mut s);
        let mut rt = runtime(s, (1280.0, 720.0));
        assert!(keys(&rt).iter().any(|k| k == "home-empty"));
        let words: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(
            words.iter().any(|w| w == "Nothing to watch yet"),
            "{words:?}"
        );
        rt.click("home-empty-profiles");
        rt.frame(0.0);
        assert_eq!(
            rt.state.route,
            Route::Settings(crate::app::SettingsPane::Profiles)
        );
    }

    #[test]
    fn the_more_menu_marks_the_hero_watched() {
        let mut rt = home();
        rt.click(hero::MORE_KEY);
        rt.frame(0.0);
        assert!(rt.state.menus.is(hero::MORE_MENU));
        rt.click(&crate::ui::kit::overlay::menu::item_key(
            hero::MORE_MENU,
            "watched",
        ));
        rt.frame(0.0);
        let ep = rt.state.catalog.item(BREAKWATER).expect("episode");
        assert!(ep.is_played());
        assert!(rt.state.toasts.current().is_some());
    }

    #[test]
    fn the_first_shelf_heading_is_in_view_at_the_minimum_window() {
        let rt = runtime(State::demo(), (640.0, 360.0));
        let rect = rt.presented("home-sec-continue").expect("shelf").0;
        assert!(rect[1] + 20.0 <= 360.0, "heading at {}", rect[1]);
    }

    #[test]
    fn a_long_hero_title_steps_down_a_size() {
        use crate::model::fixtures::LONG_TITLE;
        let mut s = State::demo();
        let film = s.catalog.item_mut(LONG_TITLE).expect("film");
        film.user.played = false;
        film.user.position_seconds = Some(600);
        film.user.progress_updated_at = Some(i64::MAX);
        let mut rt = runtime(s, (1280.0, 720.0));
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        let size = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("home-hero-title"))
            .and_then(|e| e.text_style.map(|t| t.size))
            .expect("title");
        assert!(size < crate::ui::font::DISPLAY_XL.size, "{size}");
    }

    #[test]
    fn focus_scrolls_a_tile_into_view() {
        let mut rt = runtime(State::demo(), (1280.0, 2400.0));
        rt.focus_by_role_in(
            "home-sec-recent-movies-tiles",
            "button",
            "Salt Road, 2019, watched",
        );
        for _ in 0..8 {
            rt.key(KeyEvent {
                key: Key::Right,
                mods: Mods::default(),
            });
        }
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.presented_focus_key(), Some("home-sec-recent-movies-8"));
        let r = rt.presented("home-sec-recent-movies-8").expect("tile").0;
        assert!(r[0] + r[2] <= 1280.0, "tile at {r:?}");
    }
}
