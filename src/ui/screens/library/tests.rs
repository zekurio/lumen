//! The library page driven through a headless runtime.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::{shown, tile_key, toolbar};
use crate::app::{self, Route, State};
use crate::model::fixtures::{BOOKS, MOVIES, SERIES};
use crate::ui;
use crate::ui::kit::overlay::menu::item_key;

const SIZE: (f32, f32) = (1280.0, 720.0);

fn runtime(library: &str) -> Runtime<State> {
    runtime_at(library, SIZE)
}

fn runtime_at(library: &str, size: (f32, f32)) -> Runtime<State> {
    let mut s = State::demo();
    s.route = Route::Library(library.into());
    let mut rt = Runtime::new(s, ui::view, size, Env::default());
    rt.poll = Some(app::poll);
    rt.on_key = Some(app::on_key);
    rt.frame(0.0);
    rt
}

fn step(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

fn click(rt: &mut Runtime<State>, key: &str) {
    rt.click(key);
    step(rt);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    step(rt);
}

fn ids(rt: &Runtime<State>, library: &str) -> Vec<String> {
    shown(&rt.state, library)
        .into_iter()
        .map(|i| i.id.clone())
        .collect()
}

#[test]
fn the_play_circle_and_its_shortcut_play_the_selected_movie() {
    for (list, keyboard) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut rt = runtime(MOVIES);
        if list {
            click(&mut rt, "library-layout-1");
            assert!(rt.state.screens.library.kept(MOVIES).list);
        }
        let id = ids(&rt, MOVIES)[0].clone();
        if keyboard {
            // The layout switch is a radio group. Arrows select a mode
            // there, and Tab leaves the group for the first title.
            press(&mut rt, if list { Key::Tab } else { Key::Down });
            assert_eq!(rt.presented_focus_key(), Some(tile_key(&id).as_str()));
            press(&mut rt, Key::Text("p".into()));
        } else {
            let (x, y) = rt.find(&tile_key(&id)).unwrap();
            rt.pointer_move(x, y);
            step(&mut rt);
            click(&mut rt, &format!("{}-play", tile_key(&id)));
        }
        assert_eq!(
            rt.state.route,
            Route::Player(id.clone()),
            "list {list}, keyboard {keyboard}"
        );
        rt.update(|s, _| {
            s.back();
        });
        step(&mut rt);
        assert_eq!(rt.presented_focus_key(), Some(tile_key(&id).as_str()));
        rt.update(move |_, tx| assert_eq!(tx.focus_visible(), keyboard));
    }
}

#[test]
fn enter_opens_the_focused_title_and_back_keeps_the_keyboard_outline() {
    for list in [false, true] {
        let mut rt = runtime(MOVIES);
        if list {
            click(&mut rt, "library-layout-1");
        }
        let id = ids(&rt, MOVIES)[0].clone();
        press(&mut rt, if list { Key::Tab } else { Key::Down });
        assert_eq!(rt.presented_focus_key(), Some(tile_key(&id).as_str()));
        assert!(rt.find("library-shortcuts").is_some());
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Detail(id.clone()));
        rt.update(|s, _| {
            s.back();
        });
        step(&mut rt);
        assert_eq!(rt.presented_focus_key(), Some(tile_key(&id).as_str()));
        rt.update(|_, tx| assert!(tx.focus_visible()));
    }
}

#[test]
fn shortcuts_fit_the_gap_and_only_advertise_available_actions() {
    for (library, size, details, play) in [
        (MOVIES, SIZE, true, true),
        (BOOKS, SIZE, true, false),
        (MOVIES, (640., 360.), false, false),
    ] {
        let mut rt = runtime_at(library, size);
        assert!(rt.find("library-shortcuts").is_none());
        // On very short windows the toolbar scrolls up with the posters.
        let (x, _) = rt.find("library-layout-0").unwrap();
        press(&mut rt, Key::Down);
        assert_eq!(rt.find("library-layout-0").unwrap().0, x);
        assert_eq!(rt.find("library-shortcuts").is_some(), details);
        assert_eq!(rt.find("library-play-shortcut").is_some(), play);
        if library == BOOKS {
            press(&mut rt, Key::Text("p".into()));
            assert_eq!(rt.state.route, Route::Library(BOOKS.into()));
        }
    }
}

#[test]
fn pressing_a_poster_opens_its_detail_page() {
    let mut rt = runtime(MOVIES);
    let first = ids(&rt, MOVIES)[0].clone();
    click(&mut rt, &tile_key(&first));
    assert_eq!(rt.state.route, Route::Detail(first));
}

#[test]
fn a_genre_chip_narrows_the_grid() {
    let mut rt = runtime(MOVIES);
    let all = ids(&rt, MOVIES).len();
    click(&mut rt, &toolbar::trigger_key(toolbar::GENRE));
    assert!(rt.state.menus.is(toolbar::GENRE));
    let genre = rt.state.catalog.genres(MOVIES)[0].to_owned();
    click(&mut rt, &item_key(toolbar::GENRE, &format!("g:{genre}")));
    let narrowed = ids(&rt, MOVIES);
    assert!(
        !narrowed.is_empty() && narrowed.len() < all,
        "{} of {all}",
        narrowed.len()
    );
    assert_eq!(
        rt.state.screens.library.kept(MOVIES).query.filter.genre,
        Some(genre.clone())
    );
    for id in &narrowed {
        assert!(rt.state.catalog.item(id).unwrap().genres.contains(&genre));
    }
    // The tiles on screen follow the filter.
    assert!(rt.find(&tile_key(&narrowed[0])).is_some());
}

#[test]
fn changing_the_sort_order_changes_the_first_tile() {
    let mut rt = runtime(MOVIES);
    let before = ids(&rt, MOVIES)[0].clone();
    click(&mut rt, &toolbar::trigger_key(toolbar::SORT));
    assert!(rt.state.menus.is(toolbar::SORT));
    click(&mut rt, &item_key(toolbar::SORT, "ascending"));
    let after = ids(&rt, MOVIES)[0].clone();
    assert_ne!(before, after);
    assert!(rt.find(&tile_key(&after)).is_some());
}

#[test]
fn clearing_the_filters_restores_the_count() {
    let mut rt = runtime(MOVIES);
    let all = ids(&rt, MOVIES).len();
    click(&mut rt, "library-4k");
    click(&mut rt, "library-unwatched");
    let fewer = ids(&rt, MOVIES).len();
    assert!(fewer < all);
    // Set filters until nothing is left, so the empty state offers to clear them.
    rt.state.screens.library.kept_mut(MOVIES).query.filter.years = Some((1900, 1909));
    step(&mut rt);
    assert!(ids(&rt, MOVIES).is_empty());
    click(&mut rt, "library-clear");
    assert_eq!(ids(&rt, MOVIES).len(), all);
    assert!(!rt.state.screens.library.kept(MOVIES).filtered());
}

#[test]
fn one_librarys_query_does_not_leak_into_another() {
    let mut rt = runtime(MOVIES);
    click(&mut rt, "library-unwatched");
    assert!(rt.state.screens.library.kept(MOVIES).query.filter.unwatched);
    rt.state.go(Route::Library(SERIES.into()));
    step(&mut rt);
    assert!(!rt.state.screens.library.kept(SERIES).filtered());
    let series = rt
        .state
        .catalog
        .library_items(SERIES, &Default::default())
        .len();
    assert_eq!(ids(&rt, SERIES).len(), series);
    rt.state.go(Route::Library(MOVIES.into()));
    step(&mut rt);
    assert!(rt.state.screens.library.kept(MOVIES).query.filter.unwatched);
}

#[test]
fn arrow_keys_move_between_tiles() {
    let mut rt = runtime(MOVIES);
    let all = ids(&rt, MOVIES);
    // With nothing focused, an arrow key focuses the first tile.
    press(&mut rt, Key::Down);
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&all[0]).as_str()));
    press(&mut rt, Key::Right);
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&all[1]).as_str()));
    press(&mut rt, Key::Down);
    let cols = 6;
    let above = rt.find(&tile_key(&all[1])).unwrap();
    let below = rt.find(&tile_key(&all[1 + cols])).unwrap();
    assert_eq!(above.0, below.0);
    assert!(above.1 < below.1);
    assert_eq!(
        rt.presented_focus_key(),
        Some(tile_key(&all[1 + cols]).as_str())
    );
    press(&mut rt, Key::Left);
    assert_eq!(
        rt.presented_focus_key(),
        Some(tile_key(&all[cols]).as_str())
    );
    press(&mut rt, Key::Up);
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&all[0]).as_str()));
}

#[test]
fn the_actions_menu_clears_the_artwork_and_tracks_its_edge_after_scrolling() {
    for scrolled in [false, true] {
        let mut rt = runtime(MOVIES);
        let all = ids(&rt, MOVIES);
        let key = if scrolled {
            click(&mut rt, "library-unwatched");
            for _ in 0..3 {
                press(&mut rt, Key::Down);
            }
            press(&mut rt, Key::Right);
            rt.presented_focus_key().unwrap().to_owned()
        } else {
            tile_key(&all[1])
        };
        rt.frame(0.5);
        let (x, y) = rt.find(&key).unwrap();
        rt.pointer_move(x, y);
        rt.frame(0.25);
        click(&mut rt, &format!("{key}-more"));
        rt.frame(0.5);
        let art = rt.presented(&format!("{key}-art")).unwrap().0;
        let menu = rt.presented("card-actions-menu").unwrap().0;
        let [ax, ay, aw, ah] = art;
        let [mx, my, mw, mh] = menu;
        assert!((mx - ax).abs() <= 1., "{menu:?} vs {art:?}");
        assert!((mw - aw).abs() <= 1., "{menu:?} vs {art:?}");
        let gap = if scrolled { ay - my - mh } else { my - ay - ah };
        assert!((5. ..=7.).contains(&gap), "gap {gap}: {menu:?} vs {art:?}");
        press(&mut rt, Key::Escape);
        rt.frame(0.25);
        assert_eq!(rt.presented_focus_key(), Some(key.as_str()));
    }
}

#[test]
fn the_keyboard_actions_menu_fits_beside_a_tall_poster_in_a_short_window() {
    let mut rt = runtime_at(MOVIES, (640., 360.));
    press(&mut rt, Key::Down);
    rt.frame(0.5);
    let key = rt.presented_focus_key().unwrap().to_owned();
    press(&mut rt, Key::ContextMenu);
    rt.frame(0.5);
    let [x, _, w, _] = rt.presented(&format!("{key}-art")).unwrap().0;
    let [mx, my, mw, mh] = rt.presented("card-actions-menu").unwrap().0;
    assert!(
        (mx - x - w - 6.).abs() <= 1.,
        "art ends at {}, menu at {mx}",
        x + w
    );
    assert!((mw - w).abs() <= 1.);
    assert!(my >= 0. && mx + mw <= 640. && my + mh <= 360. && mh >= 137.);
}

#[test]
fn the_query_and_the_scroll_survive_opening_an_item() {
    let mut rt = runtime(MOVIES);
    click(&mut rt, "library-unwatched");
    let kept = rt.state.screens.library.kept(MOVIES).query.clone();
    let all = ids(&rt, MOVIES);
    // Walk down to the third row, which scrolls the grid.
    press(&mut rt, Key::Down);
    for _ in 0..2 {
        press(&mut rt, Key::Down);
    }
    let target = all[2 * 6].clone();
    let key = tile_key(&target);
    assert_eq!(rt.presented_focus_key(), Some(key.as_str()));
    let (_, y) = rt.find(&key).expect("the focused tile is built");
    assert!(y < SIZE.1, "the focused tile is in view at {y}");
    let top = rt.find(&tile_key(&all[0])).map(|p| p.1);
    click(&mut rt, &key);
    assert_eq!(rt.state.route, Route::Detail(target.clone()));
    rt.update(|s, _| {
        s.back();
    });
    step(&mut rt);
    assert_eq!(rt.state.screens.library.kept(MOVIES).query, kept);
    let (_, back_y) = rt.find(&key).expect("the tile is built again");
    assert!((back_y - y).abs() < 1.0, "{back_y} against {y}");
    assert_eq!(rt.find(&tile_key(&all[0])).map(|p| p.1), top);
    assert_eq!(rt.presented_focus_key(), Some(key.as_str()));
}

/// Sorts the films by title, A first, the way the sort menu does.
fn by_title(rt: &mut Runtime<State>) {
    rt.update(|s, _| {
        let kept = s.screens.library.kept_mut(MOVIES);
        kept.query.sort = crate::model::SortBy::Title;
        kept.query.order = crate::model::SortOrder::Ascending;
    });
    step(rt);
}

#[test]
fn the_jump_bar_shows_only_when_sorted_by_title() {
    let mut rt = runtime(MOVIES);
    assert!(
        rt.find("library-jump").is_none(),
        "newest first has no letters"
    );
    by_title(&mut rt);
    assert!(rt.find("library-jump").is_some());
    // No sample film files under X, so that letter is not a button.
    assert!(rt.find(&super::jump::letter_key('X')).is_none());
}

#[test]
fn a_jump_letter_scrolls_to_its_first_title() {
    let mut rt = runtime(MOVIES);
    by_title(&mut rt);
    // The last letter that has a title, so the grid has to scroll to reach it.
    let all = ids(&rt, MOVIES);
    let last = all.last().expect("the library has films").clone();
    let letter = crate::model::jump_letter(&rt.state.catalog.item(&last).unwrap().sort_title);
    let first = all
        .iter()
        .find(|id| {
            crate::model::jump_letter(&rt.state.catalog.item(id).unwrap().sort_title) == letter
        })
        .unwrap()
        .clone();
    let before = rt.find(&tile_key(&all[0])).map(|p| p.1);
    click(&mut rt, &super::jump::letter_key(letter));
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let (_, y) = rt
        .find(&tile_key(&first))
        .expect("its first title is built");
    assert!(y > 0.0 && y < SIZE.1, "and in view, at {y}");
    assert_ne!(
        rt.find(&tile_key(&all[0])).map(|p| p.1),
        before,
        "the grid moved"
    );
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&first).as_str()));
}

#[test]
fn logo_modifier_shortcuts_do_not_navigate_or_play_library_tiles() {
    let mut rt = runtime(MOVIES);
    let all = ids(&rt, MOVIES);
    let win = Mods {
        logo: true,
        ..Mods::default()
    };
    // Win+Down must not enter the grid.
    rt.key(KeyEvent {
        key: Key::Down,
        mods: win,
    });
    step(&mut rt);
    assert_eq!(rt.presented_focus_key(), None);

    // Focus the first tile normally, then verify Win+Right and Win+P are ignored.
    press(&mut rt, Key::Down);
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&all[0]).as_str()));
    rt.key(KeyEvent {
        key: Key::Right,
        mods: win,
    });
    step(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some(tile_key(&all[0]).as_str()));
    rt.key(KeyEvent {
        key: Key::Text("p".into()),
        mods: win,
    });
    step(&mut rt);
    assert_eq!(rt.state.route, Route::Library(MOVIES.into()));
}
