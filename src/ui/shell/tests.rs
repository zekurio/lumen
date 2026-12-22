use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::{bar, places, search};
use crate::app::{self, Route, State};
use crate::model::fixtures;
use crate::ui;

fn runtime_at(width: f32, setup: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut s = State::demo();
    setup(&mut s);
    let mut rt = Runtime::new(s, ui::view, (width, 720.0), Env::default());
    rt.on_key = Some(app::on_key);
    rt.poll = Some(app::poll);
    rt.frame(0.0);
    rt
}

fn runtime(width: f32) -> Runtime<State> {
    runtime_at(width, |_| {})
}

fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.05);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    press(rt, key, Mods::default());
}

fn ctrl_k(rt: &mut Runtime<State>) {
    let mods = Mods {
        ctrl: true,
        cmd: true,
        ..Mods::default()
    };
    press(rt, Key::Command('k'), mods);
}

fn click(rt: &mut Runtime<State>, k: &str) {
    rt.click(k);
    rt.frame(0.05);
}

fn shown(rt: &Runtime<State>, k: &str) -> bool {
    rt.find(k).is_some()
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

/// How many library names the bar shows.
fn names(rt: &Runtime<State>) -> usize {
    rt.elements()
        .into_iter()
        .filter_map(|e| e.key)
        .filter(|k| k.starts_with("header-place-lib-"))
        .count()
}

#[test]
fn pressing_a_library_opens_it() {
    let mut rt = runtime(1280.0);
    click(&mut rt, &places::key(fixtures::SERIES));
    assert_eq!(rt.state.route, Route::Library(fixtures::SERIES.into()));
    if bar::SHOW_MARK {
        click(&mut rt, bar::HOME_MARK);
    } else {
        assert!(!shown(&rt, bar::HOME_MARK));
        click(&mut rt, &places::key(places::HOME));
    }
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn underline_slides_between_places() {
    let mut rt = runtime(1280.);
    let center = |rt: &Runtime<State>, key: &str| {
        let [x, _, w, _] = rt.presented(key).unwrap().0;
        x + w / 2.
    };
    let series = places::key(fixtures::SERIES);
    let home = center(&rt, "active-place");
    click(&mut rt, &series);
    let moving = center(&rt, "active-place");
    rt.frame(0.3);
    let end = center(&rt, "active-place");
    assert!(home < moving && moving < end, "{home} -> {moving} -> {end}");
    assert!((end - center(&rt, &series)).abs() < 1.);
}

#[test]
fn the_header_only_folds_places_that_do_not_fit() {
    let places = [
        ("Filme", false),
        ("Serien", false),
        ("Anime", false),
        ("Watchlist", false),
        ("Favourites", false),
    ];
    assert_eq!(places::shown(1268., &places, true, 420.), Some(5));
    let wide = runtime(1920.);
    assert_eq!(names(&wide), wide.state.catalog.libraries().len());
    assert!(!shown(&wide, places::MORE));

    let mut previous = 0;
    for width in [960., 1100., 1268., 1279., 1280., 1380.] {
        let rt = runtime(width);
        let count = names(&rt);
        assert!(count >= previous, "{count} names at {width}");
        let hidden = rt.state.catalog.libraries().len() - count;
        assert_ne!(hidden, 1, "an unnecessary menu at {width}");
        assert_eq!(shown(&rt, places::MORE), hidden > 0);
        assert!(shown(&rt, search::FIELD));
        assert!(!shown(&rt, places::PLACES));
        previous = count;
    }

    let narrow = runtime(959.0);
    assert_eq!(names(&narrow), 0);
    assert!(!shown(&narrow, places::MORE));
    assert!(shown(&narrow, places::PLACES), "one place button below 960");
    assert!(!shown(&narrow, search::FIELD));
    assert!(
        shown(&narrow, bar::SEARCH_OPEN),
        "search is an icon below 960"
    );
}

#[test]
fn more_opens_the_libraries_that_do_not_fit() {
    let mut rt = runtime(1100.0);
    click(&mut rt, places::MORE);
    assert!(rt.state.menus.is(places::MORE_MENU));
    let item = format!("{}-item-{}", places::MORE_MENU, fixtures::HOME_VIDEOS);
    assert!(shown(&rt, &item));
    click(&mut rt, &item);
    assert_eq!(rt.state.route, Route::Library(fixtures::HOME_VIDEOS.into()));
    assert!(rt.state.menus.menu.is_none());
}

#[test]
fn the_folded_button_opens_every_place() {
    let mut rt = runtime(640.0);
    click(&mut rt, places::PLACES);
    assert!(rt.state.menus.is(places::PLACES_MENU));
    let item = format!("{}-item-{}", places::PLACES_MENU, fixtures::MOVIES);
    click(&mut rt, &item);
    assert_eq!(rt.state.route, Route::Library(fixtures::MOVIES.into()));
}

#[test]
fn ctrl_k_focuses_search() {
    let mut rt = runtime(1280.0);
    ctrl_k(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some(search::INPUT));
    assert!(rt.state.search.focused);
}

#[test]
fn ctrl_k_opens_the_folded_field() {
    let mut rt = runtime(640.0);
    assert!(!shown(&rt, search::FIELD));
    ctrl_k(&mut rt);
    assert!(rt.state.shell.search_open);
    assert!(shown(&rt, search::FIELD));
    assert_eq!(focused(&rt).as_deref(), Some(search::INPUT));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.shell.search_open);
    assert!(!shown(&rt, search::FIELD));
}

fn type_text(rt: &mut Runtime<State>, words: &str) {
    for ch in words.chars() {
        key(rt, Key::Text(ch.to_string()));
    }
}

#[test]
fn typing_and_enter_opens_the_first_result() {
    let mut rt = runtime(1280.0);
    ctrl_k(&mut rt);
    type_text(&mut rt, "tide");
    assert!(rt.state.shell.jump);
    assert!(shown(&rt, search::JUMP));
    let first = rt.state.catalog.search("tide")[0].id.clone();
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Detail(first));
    assert_ne!(focused(&rt).as_deref(), Some(search::INPUT));
    assert!(rt.state.search.text.is_empty());
    assert!(!shown(&rt, search::JUMP));
}

#[test]
fn arrows_move_through_the_jump_list() {
    let mut rt = runtime(1280.0);
    ctrl_k(&mut rt);
    type_text(&mut rt, "the");
    let found: Vec<String> = rt
        .state
        .catalog
        .search("the")
        .iter()
        .map(|i| i.id.clone())
        .collect();
    assert!(found.len() >= 2, "the sample has several matches");
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.shell.highlight, 1);
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.shell.highlight,
        found.len().min(8) - 1,
        "wraps to the end"
    );
    key(&mut rt, Key::Escape);
    assert!(!rt.state.shell.jump);
    assert!(!shown(&rt, search::JUMP));
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn a_press_on_a_result_opens_it() {
    let mut rt = runtime(1280.0);
    ctrl_k(&mut rt);
    type_text(&mut rt, "the");
    let second = rt.state.catalog.search("the")[1].id.clone();
    click(&mut rt, &format!("{}-1", search::JUMP));
    assert_eq!(rt.state.route, Route::Detail(second));
    assert_ne!(focused(&rt).as_deref(), Some(search::INPUT));
}

#[test]
fn a_search_with_no_match_says_so() {
    let mut rt = runtime(1280.0);
    ctrl_k(&mut rt);
    type_text(&mut rt, "zeppelin");
    let words: Vec<String> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(
        words.iter().any(|t| t.starts_with("Nothing matches")),
        "{words:?}"
    );
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn sign_out_lands_on_the_sign_in_route() {
    let mut rt = runtime(1280.0);
    click(&mut rt, bar::AVATAR);
    assert!(rt.state.menus.is(bar::PROFILE_MENU));
    click(&mut rt, &format!("{}-item-sign-out", bar::PROFILE_MENU));
    assert_eq!(rt.state.route, Route::SignIn);
    assert_eq!(rt.state.session, app::Session::SignedOut);
}

#[test]
fn the_avatar_menu_switches_profile_and_opens_settings() {
    let mut rt = runtime(1280.0);
    click(&mut rt, bar::AVATAR);
    click(&mut rt, &format!("{}-item-switch", bar::PROFILE_MENU));
    assert_eq!(rt.state.route, Route::SignIn);
    click(&mut rt, "signin-profile-profile-mika");
    assert_eq!(
        rt.state.catalog.profile().map(|p| p.id.as_str()),
        Some("profile-mika")
    );
    click(&mut rt, bar::AVATAR);
    click(&mut rt, &format!("{}-item-settings", bar::PROFILE_MENU));
    assert_eq!(
        rt.state.route,
        Route::Settings(app::SettingsPane::Appearance)
    );
}

#[test]
fn the_bell_opens_an_honest_empty_popover() {
    let mut rt = runtime(1280.0);
    click(&mut rt, bar::BELL);
    assert!(shown(&rt, "header-bell-popover"));
    key(&mut rt, Key::Escape);
    rt.frame(0.5);
    assert!(!shown(&rt, "header-bell-popover"));
}

#[test]
fn alt_left_goes_back() {
    let mut rt = runtime(1280.0);
    click(&mut rt, &places::key(fixtures::MOVIES));
    let alt = Mods {
        alt: true,
        ..Mods::default()
    };
    press(&mut rt, Key::Left, alt);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn cmd_bracket_and_cmd_left_go_back() {
    let mut rt = runtime(1280.0);
    let mac_cmd = Mods {
        cmd: true,
        logo: true,
        ..Mods::default()
    };
    click(&mut rt, &places::key(fixtures::MOVIES));
    press(&mut rt, Key::Command('['), mac_cmd);
    assert_eq!(rt.state.route, Route::Home);

    click(&mut rt, &places::key(fixtures::SERIES));
    press(&mut rt, Key::Left, mac_cmd);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn escape_closes_an_open_menu() {
    let mut rt = runtime(1280.0);
    click(&mut rt, bar::AVATAR);
    key(&mut rt, Key::Escape);
    assert!(rt.state.menus.menu.is_none());
}

#[test]
fn the_window_buttons_are_there() {
    let rt = runtime(1280.0);
    for k in ["window-minimize", "window-maximize", "window-close"] {
        if cfg!(target_os = "macos") {
            assert!(
                !shown(&rt, k),
                "{k} hidden when native macOS controls own chrome"
            );
        } else {
            assert!(shown(&rt, k), "{k}");
        }
    }
}

#[test]
fn chrome_insets_offset_header_guest_and_bare_and_hide_custom_buttons() {
    let mut insets = rune::ChromeInsets::default();
    insets.leading = 78.0;

    // Signed-in header reserves leading inset and hides custom window buttons.
    let mut rt = runtime(1280.0);
    let leading_key = if bar::SHOW_MARK {
        bar::HOME_MARK.to_owned()
    } else {
        places::key(places::HOME)
    };
    let baseline_home = rt.presented(&leading_key).expect("leading header item").0;
    let baseline_header = rt.presented("header").expect("header").0;
    rt.set_chrome_insets(insets);
    rt.frame(0.5);
    let inset_home = rt.presented(&leading_key).expect("leading header item").0;
    assert!(
        inset_home[0] >= insets.leading,
        "leading item x={} must clear leading inset {}",
        inset_home[0],
        insets.leading
    );
    assert!(inset_home[0] > baseline_home[0]);
    for k in ["window-minimize", "window-maximize", "window-close"] {
        assert!(!shown(&rt, k), "{k} hidden with leading inset");
    }

    // Revealed macOS full-screen menu bar pushes the header band down.
    let mut fs_insets = rune::ChromeInsets::default();
    fs_insets.top = 36.0;
    rt.set_chrome_insets(fs_insets);
    rt.frame(0.5);
    let shifted_header = rt.presented("header").expect("header").0;
    assert!(
        (shifted_header[1] - (baseline_header[1] + 36.0)).abs() < 1.0,
        "expected header y near {}, got {}",
        baseline_header[1] + 36.0,
        shifted_header[1]
    );

    // Guest header (Settings opened while signed out).
    let mut guest_rt = Runtime::new(State::default(), ui::view, (1280.0, 720.0), Env::default());
    guest_rt.update(|s, _| s.go(Route::Settings(app::SettingsPane::Appearance)));
    guest_rt.frame(0.5);
    let base_back = guest_rt.presented(bar::BACK).expect("guest back").0;
    guest_rt.set_chrome_insets(insets);
    guest_rt.frame(0.5);
    let inset_back = guest_rt.presented(bar::BACK).expect("guest back").0;
    assert!(inset_back[0] >= insets.leading);
    assert!(inset_back[0] > base_back[0]);
    guest_rt.set_chrome_insets(fs_insets);
    guest_rt.frame(0.5);
    let shifted_guest = guest_rt.presented("header").expect("guest header").0;
    assert!((shifted_guest[1] - 36.0).abs() < 1.0);

    // Bare header (start screen).
    let mut bare_rt = Runtime::new(State::default(), ui::view, (1280.0, 720.0), Env::default());
    bare_rt.frame(0.0);
    bare_rt.set_chrome_insets(fs_insets);
    bare_rt.frame(0.5);
    let shifted_bare = bare_rt.presented("header").expect("bare header").0;
    assert!((shifted_bare[1] - 36.0).abs() < 1.0);
    for k in ["window-minimize", "window-maximize", "window-close"] {
        assert!(
            !shown(&bare_rt, k),
            "{k} hidden in bare header with top inset"
        );
    }
}

#[test]
fn native_trailing_chrome_insets_hide_custom_buttons_and_clear_header_controls() {
    let mut rt = runtime(1280.0);
    for font in crate::ui::font::FILES {
        rt.add_font(*font);
    }
    let (body, mono) = crate::ui::font::FAMILIES;
    rt.set_font_families(body, mono);
    let mut insets = rune::ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = super::HEADER_HEIGHT;
    rt.set_chrome_insets(insets);
    for _ in 0..10 {
        rt.frame(0.1);
    }

    for k in ["window-minimize", "window-maximize", "window-close"] {
        assert!(!shown(&rt, k), "native caption overlay owns {k}");
    }
    let [x, _, w, _] = rt.presented(bar::AVATAR).expect("avatar").0;
    assert!(
        x + w <= 1280.0 - 138.0,
        "avatar ({x}..{}) must stay clear of 138 px caption controls",
        x + w
    );

    // Compact folded search bar must also clear the trailing caption inset.
    let mut narrow = runtime(640.0);
    for font in crate::ui::font::FILES {
        narrow.add_font(*font);
    }
    narrow.set_font_families(body, mono);
    narrow.set_chrome_insets(insets);
    for _ in 0..10 {
        narrow.frame(0.1);
    }
    ctrl_k(&mut narrow);
    for _ in 0..10 {
        narrow.frame(0.1);
    }
    let [ax, _, aw, _] = narrow.presented(bar::AVATAR).expect("compact avatar").0;
    assert!(
        ax + aw <= 640.0 - 138.0,
        "compact avatar ({ax}..{}) must clear caption controls",
        ax + aw
    );

    // Guest and bare headers also hide custom window buttons under trailing caption insets.
    let mut guest = runtime_at(1280.0, |s| {
        s.leave_server();
        s.go(Route::Settings(app::SettingsPane::Appearance));
    });
    guest.set_chrome_insets(insets);
    guest.frame(0.05);
    assert!(!shown(&guest, "window-close"));

    let mut bare = runtime_at(1280.0, |s| s.leave_server());
    bare.set_chrome_insets(insets);
    bare.frame(0.05);
    assert!(!shown(&bare, "window-close"));

    // Full screen also hides Lumen's custom window buttons even when insets drop to zero.
    let mut full = runtime(1280.0);
    full.set_full_screen(true);
    full.frame(0.05);
    assert!(!shown(&full, "window-close"));
}

#[test]
fn the_solid_ground_follows_the_scroll() {
    use super::Fade;
    assert_eq!(Fade::at(0.0), (0.0, 0.0));
    assert_eq!(Fade::at(1.0), (1.0, 1.0));
    let mut last = (0.0, 0.0);
    for i in 0..=300 {
        let now = Fade::at(i as f32 / 300.0);
        for step in [now.0 - last.0, now.1 - last.1] {
            assert!((0.0..0.02).contains(&step), "jumped at {i}");
        }
        last = now;
    }
}

#[test]
fn the_grounds_trade_places_while_the_hero_scrolls_under_the_bar() {
    let mut rt = runtime_at(1280.0, |s| {
        crate::ui::shell::SCENES
            .iter()
            .find(|(name, _)| *name == "header-over-art")
            .expect("scene")
            .1(s)
    });
    let shown = |rt: &Runtime<State>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .expect("the ground is always there")
            .opacity
    };
    let mut at = |y: f32| {
        rt.update(|_, tx| tx.scroll_to_instant(super::SCROLL_KEY, 0.0, y));
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
        ["header-solid", "header-line", "header-clear"].map(|key| shown(&rt, key))
    };
    assert_eq!(at(0.0), [0.0, 0.0, 1.0]);
    let [solid, line, scrim] = at(100.0);
    assert!((0.1..0.9).contains(&solid), "{solid}");
    assert_eq!([line, scrim], [0.0, 1.0]);
    assert_eq!(at(360.0), [1.0, 1.0, 0.0]);
    assert_eq!(at(0.0), [0.0, 0.0, 1.0]);
}

#[test]
fn a_clear_bar_turns_solid_once_the_hero_scrolls_away() {
    let mut rt = runtime_at(1280.0, |s| {
        crate::ui::shell::SCENES
            .iter()
            .find(|(name, _)| *name == "header-over-art")
            .expect("scene")
            .1(s)
    });
    rt.frame(0.1);
    assert!(!rt.state.shell.scrolled);
    let wheel = |rt: &mut Runtime<State>, dy: f32| {
        for _ in 0..20 {
            rt.wheel(640.0, 500.0, dy);
            rt.frame(0.05);
        }
        rt.frame(0.5);
    };
    wheel(&mut rt, -120.0);
    assert!(rt.state.shell.scrolled, "the bar is solid after scrolling");
    wheel(&mut rt, 120.0);
    assert!(!rt.state.shell.scrolled, "and clear again back at the top");
}

#[test]
fn search_results_match_the_field_even_in_a_folded_header() {
    for width in [640., 960., 1280., 2200.] {
        let mut rt = runtime(width);
        ctrl_k(&mut rt);
        type_text(&mut rt, "the");
        rt.frame(0.5);
        let field = rt.presented(search::FIELD).unwrap().0;
        let list = rt.presented(search::JUMP).unwrap().0;
        assert!((field[2] - list[2]).abs() < 1., "{field:?} {list:?}");
        assert!((field[0] - list[0]).abs() < 1., "{field:?} {list:?}");
    }
}

#[test]
fn the_inbox_uses_request_titles_and_dismisses_only_for_this_profile() {
    let mut rt = runtime_at(1280., super::inbox::sample);
    click(&mut rt, bar::BELL);
    assert!(shown(&rt, "inbox-read-all"));
    assert!(shown(&rt, "inbox-read-a"));
    assert!(!shown(&rt, "inbox-read-b"));
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("The Long Harvest"))
    );
    click(&mut rt, "inbox-dismiss-b");
    assert!(!shown(&rt, "notification-b"));
    rt.update(|s, _| {
        s.catalog.set_profile("profile-mika");
    });
    rt.frame(0.);
    assert!(shown(&rt, "notification-b"));
}

#[test]
fn back_sits_beside_search_on_every_page_opened_from_another() {
    for width in [1280., 900., 640.] {
        for route in [
            Route::Detail(fixtures::TIDEWATER.into()),
            Route::Settings(app::SettingsPane::Appearance),
        ] {
            let mut rt = runtime(width);
            assert!(!shown(&rt, bar::BACK), "Home is a place in the bar");
            rt.update(|s, _| s.go(route.clone()));
            rt.frame(0.5);
            let back = rt.presented(bar::BACK).expect("a way back").0;
            let search = rt
                .presented(search::FIELD)
                .or_else(|| rt.presented(bar::SEARCH_OPEN))
                .expect("search")
                .0;
            let gap = search[0] - (back[0] + back[2]);
            assert!((0. ..=12.).contains(&gap), "{route:?} at {width}: {gap}");
            click(&mut rt, bar::BACK);
            assert_eq!(rt.state.route, Route::Home);
        }
    }
}

#[test]
fn the_page_that_leaves_fades_over_the_next_one() {
    let mut rt = runtime(1280.0);
    rt.frame(1.0);
    rt.update(|_, tx| tx.scroll_to_instant(super::SCROLL_KEY, 0., 900.));
    rt.frame(1.0);
    let (window, _) = rt.presented("page-home").unwrap();
    rt.click(&places::key(fixtures::SERIES));
    rt.frame(1. / 60.);
    let next = format!("page-library-{}", fixtures::SERIES);
    let mut last = 1.0;
    for _ in 0..4 {
        // The next page is whole from its first frame, so the window's colour never shows.
        let (rect, opacity) = rt.presented(&next).unwrap();
        assert_eq!((rect, opacity), (window, 1.0));
        let (rect, opacity) = rt.presented("page-home").expect("Home is still leaving");
        assert_eq!(rect, window, "the page that leaves stays put");
        assert!(opacity < last, "{opacity} after {last}");
        last = opacity;
        rt.frame(1. / 60.);
    }
    rt.frame(0.5);
    rt.frame(0.1);
    assert!(rt.presented("page-home").is_none());
}
