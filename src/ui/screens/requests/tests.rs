use rune::{Env, Key, Runtime};

use super::*;
use crate::app::{Session, requests::Requests, requests::Shelf};

/// A window on `route` with requests in every state, on a television or at a desk.
fn window(route: Route, tv: bool) -> Runtime<State> {
    let mut s = State {
        session: Session::SignedIn,
        route,
        requests: Requests::sample(),
        ..State::default()
    };
    s.connection.tv_mode = tv;
    let mut rt = Runtime::new(s, crate::ui::view, (1024., 576.), Env::default());
    rt.configure(rune::runtime::api::RuntimeConfig {
        on_focus: Some(crate::app::controller::on_focus),
        ..Default::default()
    });
    rt.on_key = Some(crate::app::on_key);
    rt.poll = Some(crate::app::poll);
    for &face in crate::ui::font::FILES {
        rt.add_font(face);
    }
    let (text, mono) = crate::ui::font::FAMILIES;
    rt.set_font_families(text, mono);
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.1);
    }
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(key.into());
    settle(rt);
}

fn click(rt: &mut Runtime<State>, key: &str) {
    assert!(has(rt, key), "{key} is not there to press");
    rt.click(key);
    settle(rt);
}

fn focus(rt: &Runtime<State>) -> String {
    let focused = rt.elements().into_iter().find(|e| e.focused && !e.exiting);
    focused.and_then(|e| e.key).unwrap_or_default()
}

fn has(rt: &Runtime<State>, key: &str) -> bool {
    let mut elements = rt.elements().into_iter();
    elements.any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn picked(rt: &Runtime<State>) -> Vec<u32> {
    let picker = rt.state.screens.requests.picker.as_ref();
    picker.map(seasons::Picker::numbers).unwrap_or_default()
}

const SERIES: Route = Route::Request(Media::Series, 201);

#[test]
fn a_series_asks_which_seasons() {
    for tv in [false, true] {
        let mut rt = window(SERIES, tv);
        click(&mut rt, "request-primary");
        assert_eq!(focus(&rt), "request-seasons-send");
        // The second has aired and is missing. The third is still to come.
        assert_eq!(picked(&rt), [2]);
        click(&mut rt, "request-seasons-all");
        assert_eq!(picked(&rt), [2, 3]);
        click(&mut rt, "request-season-2");
        assert_eq!(picked(&rt), [3]);
        click(&mut rt, "request-season-3");
        assert!(picked(&rt).is_empty());
        // Nothing is chosen, so there is nothing to send.
        rt.click("request-seasons-send");
        settle(&mut rt);
        assert!(has(&rt, "request-seasons-send"));
        press(&mut rt, Key::Escape);
        assert!(!has(&rt, "request-seasons-send"));
        assert_eq!(rt.state.route, SERIES);
        if tv {
            assert_eq!(focus(&rt), "request-primary");
        }
    }
}

#[test]
fn the_keyboard_skips_a_season_with_no_library_link_or_request_action() {
    let mut rt = window(SERIES, false);
    let focusable = |key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap()
            .focusable
    };
    assert!(!focusable("request-page-seasons-0"));
    assert!(focusable("request-page-seasons-1"));
    rt.update(|_, tx| tx.focus("request-page-seasons-1", true));
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(picked(&rt), [2]);
}

#[test]
fn a_season_opens_the_choice_with_only_it_chosen() {
    let mut rt = window(SERIES, true);
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "request-page-seasons-0");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Enter);
    assert_eq!(picked(&rt), [3]);
    press(&mut rt, Key::Left);
    assert_eq!(focus(&rt), "request-page-seasons-2");
}

#[test]
fn the_remote_goes_through_discover() {
    let mut rt = window(Route::Requests, true);
    assert_eq!(focus(&rt), "requests-find");
    // The button is at the far end of the page. Down starts the first row all the same, and Up
    // from any of its tiles leads back.
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "requests-own-0");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Up);
    assert_eq!(focus(&rt), "requests-find");
    press(&mut rt, Key::Left);
    assert_eq!(focus(&rt), "tv-requests");
    press(&mut rt, Key::Right);
    assert_eq!(focus(&rt), "requests-find");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Right);
    assert_eq!(focus(&rt), "requests-own-1");
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "requests-row:trending_movies-1");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Request(Media::Movie, 102));
    assert_eq!(focus(&rt), "request-primary");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Requests);
    assert_eq!(focus(&rt), "requests-row:trending_movies-1");
}

#[test]
fn what_is_in_the_library_opens_there() {
    let rt = window(Route::Requests, false);
    let titles = rt
        .state
        .requests
        .rows()
        .iter()
        .find_map(|r| match &r.content {
            requests::Content::Titles { titles, .. } => Some(titles),
            requests::Content::Brands { .. } => None,
        });
    let open: Vec<_> = titles.unwrap()[2..4].iter().map(requests::open).collect();
    assert_eq!(
        open,
        [
            Route::Request(Media::Movie, 103),
            Route::Detail("film-104".into())
        ]
    );
}

#[test]
fn withdrawing_a_request_asks_first() {
    for tv in [false, true] {
        let mut rt = window(Route::MyRequests, tv);
        if tv {
            // The two that did not work out come first.
            assert_eq!(focus(&rt), "request-request-106");
            press(&mut rt, Key::Down);
            press(&mut rt, Key::Down);
            assert_eq!(focus(&rt), "request-request-102");
            press(&mut rt, Key::ContextMenu);
            click(&mut rt, "request-actions-item-cancel");
        } else {
            click(&mut rt, "request-request-102-undo");
        }
        assert_eq!(focus(&rt), "request-question-keep");
        press(&mut rt, Key::Enter);
        assert!(!has(&rt, "request-question-keep"));
        assert_eq!(rt.state.route, Route::MyRequests);
        let back = if tv {
            "request-request-102"
        } else {
            "request-request-102-undo"
        };
        assert_eq!(focus(&rt), back);
    }
}

#[test]
fn a_grid_follows_the_arrows() {
    let list = Route::RequestList(List::Brand(Shelf::Genre, "drama".into()));
    let mut rt = window(list, true);
    assert_eq!(focus(&rt), "request-tile-0");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "request-tile-7");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    // The last row is short.
    assert_eq!(focus(&rt), "request-tile-19");
    for _ in 0..3 {
        press(&mut rt, Key::Up);
    }
    assert_eq!(focus(&rt), "request-tile-1");
    press(&mut rt, Key::Up);
    assert_eq!(focus(&rt), "request-sort-button");
    press(&mut rt, Key::Enter);
    assert!(
        has(&rt, "request-sort-item-series"),
        "films or series is in the sheet"
    );
}

#[test]
fn every_page_opens_in_every_size() {
    let pages = [
        Route::Requests,
        Route::MyRequests,
        Route::RequestList(List::Row("trending_movies".into())),
        Route::Request(Media::Movie, 101),
        Route::Request(Media::Movie, 107),
        Route::Request(Media::Movie, 999),
        SERIES,
    ];
    for route in pages {
        let mut rt = window(route, false);
        for size in [(420., 480.), (960., 600.), (1920., 1080.)] {
            rt.set_viewport(size, 1.);
            settle(&mut rt);
        }
    }
}

#[test]
fn see_all_of_a_low_row_and_back() {
    let mut rt = window(Route::Requests, true);
    rt.update(|s, _| s.requests.lengthen());
    settle(&mut rt);
    for _ in 0..6 {
        press(&mut rt, Key::Down);
    }
    for _ in 0..20 {
        press(&mut rt, Key::Right);
    }
    let tile = focus(&rt);
    assert_eq!(tile, "requests-row:trending_movies_4-see-all");
    press(&mut rt, Key::Enter);
    assert!(matches!(rt.state.route, Route::RequestList(_)));
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), tile);
}

/// The names of brands make way for their logos without anything else changing on the page.
#[test]
fn logos_show_once_they_are_there() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(320, 160, image::Rgba([200, 200, 200, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let png = png.into_inner();
    let server = lumen_silo::test_server::Server::new(move |path, _, _| {
        if path.contains("logo") {
            (200, png.clone())
        } else {
            (404, Vec::new())
        }
    });
    let client = crate::backend::client(&server.url(), "device".into()).unwrap();
    let mut rt = window(Route::Requests, false);
    rt.update(move |s, tx| {
        s.requests.give_logos();
        s.artwork = Some(crate::artwork::Artwork::new(&client));
        tx.scroll_center("requests-row:studios");
    });
    settle(&mut rt);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let logo = Some(ImageRef::new("/logo/lantern.png".into()));
    let arrived = |s: &State| {
        let image = s.still(&picture("Lantern", &logo)).remote.unwrap();
        image.at_most(160).pixels().unwrap().size().0 > 0
    };
    while !arrived(&rt.state) {
        assert!(std::time::Instant::now() < until, "the logo loads");
        std::thread::sleep(std::time::Duration::from_millis(5));
        rt.frame(0.02);
    }
    settle(&mut rt);
    let shown = rt.elements().into_iter().filter(|e| !e.exiting);
    let words: Vec<_> = shown.filter_map(|e| e.text).collect();
    assert!(words.iter().any(|w| w == "Studios"), "{words:?}");
    assert!(!words.iter().any(|w| w == "Lantern"), "{words:?}");
}

fn words(rt: &Runtime<State>) -> Vec<String> {
    let all = rt.elements().into_iter().filter(|e| !e.exiting);
    all.filter_map(|e| e.text).collect()
}

/// What lies over a page goes with it, whatever leads away.
#[test]
fn a_sheet_does_not_outlive_its_page() {
    let mut rt = window(SERIES, true);
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "request-seasons-send");
    // The controller's button for search.
    press(&mut rt, crate::app::keys::PAD_SEARCH);
    assert_eq!(rt.state.route, Route::Search);
    rt.update(|s, _| s.go(Route::Request(Media::Movie, 101)));
    settle(&mut rt);
    assert!(!has(&rt, "request-seasons-send"));
    assert_eq!(focus(&rt), "request-primary");

    let film = Route::Request(Media::Movie, 102);
    for (page, button, dialog) in [
        (SERIES, "request-primary", "request-seasons-send"),
        (film, "request-undo", "request-question-keep"),
    ] {
        let mut rt = window(Route::Requests, false);
        rt.update(|s, _| s.go(page));
        settle(&mut rt);
        click(&mut rt, button);
        assert!(has(&rt, dialog));
        press(&mut rt, Key::Backspace);
        assert_eq!(rt.state.route, Route::Requests);
        assert!(!has(&rt, dialog), "{dialog}");
    }
}

#[test]
fn the_way_to_discover_is_the_same_on_both() {
    for tv in [false, true] {
        let mut rt = window(Route::Home, tv);
        rt.update(|s, _| {
            s.requests.forget_mine();
            s.go(Route::Requests);
        });
        settle(&mut rt);
        if tv {
            rt.update(|s, _| s.go(Route::MyRequests));
            settle(&mut rt);
        } else {
            click(&mut rt, "requests-tabs-1");
        }
        assert_eq!(rt.state.route, Route::MyRequests);
        click(&mut rt, "requests-discover");
        assert_eq!(rt.state.route, Route::Requests);
        assert_eq!(rt.state.history, [Route::Home]);
    }
}

/// An own request that was declined says nothing once another account's is on its way, or the
/// film is there.
#[test]
fn the_steps_and_the_button_agree() {
    for id in [106, 107] {
        let mut rt = window(Route::Request(Media::Movie, id), true);
        let old = [tr("requests.declined"), tr("requests.failed")];
        let says = |rt: &Runtime<State>| words(rt).iter().any(|w| old.contains(&w.as_str()));
        assert!(says(&rt));
        rt.update(|s, _| s.requests = Requests::sample().others(id));
        settle(&mut rt);
        assert!(words(&rt).iter().any(|w| w == tr("requests.downloading")));
        assert!(has(&rt, "request-follow") && !says(&rt), "{id}");
        rt.update(|s, _| s.requests = Requests::sample().here(id));
        settle(&mut rt);
        assert!(!says(&rt), "{id}");
    }
}

#[test]
fn a_television_reads_the_whole_synopsis() {
    let long = "Somebody loses something and sets out to find it. ".repeat(12);
    let mut rt = window(Route::Request(Media::Movie, 101), true);
    let of = long.clone();
    rt.update(move |s, _| s.requests = Requests::sample().wordy(101, &of));
    settle(&mut rt);
    let height = |rt: &Runtime<State>| {
        let all = rt.elements().into_iter().filter(|e| !e.exiting);
        all.filter(|e| e.text.as_deref() == Some(&long))
            .map(|e| e.rect[3])
            .fold(0., f32::max)
    };
    let cut = height(&rt);
    press(&mut rt, Key::Right);
    assert_eq!(focus(&rt), "request-details");
    press(&mut rt, Key::Enter);
    assert!(height(&rt) > 2. * cut);
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), "request-details");
}

/// Without its logo a brand has its name again.
#[test]
fn a_logo_that_fails_makes_way_for_the_name() {
    let server = lumen_silo::test_server::Server::new(|_, _, _| (404, Vec::new()));
    let client = crate::backend::client(&server.url(), "device".into()).unwrap();
    let (woken, wakes) = std::sync::mpsc::channel();
    let woken = std::sync::Mutex::new(woken);
    let mut rt = window(Route::Requests, false);
    rt.update(move |s, tx| {
        s.requests.give_logos();
        s.artwork = Some(crate::artwork::Artwork::new(&client));
        s.jobs.wake = Some(std::sync::Arc::new(move || {
            let _ = woken.lock().unwrap().send(());
        }));
        tx.scroll_center("requests-row:studios");
    });
    settle(&mut rt);
    // Nothing else would draw the page again.
    while !words(&rt).iter().any(|w| w == "Lantern") {
        let wait = std::time::Duration::from_secs(8);
        wakes.recv_timeout(wait).expect("it was not woken");
        rt.frame(0.02);
    }
}

/// A request that was taken back is gone from the page it was opened from.
#[test]
fn back_from_a_request_that_is_gone_finds_another_card() {
    let mut rt = window(Route::Requests, true);
    let own = hub::own(&rt.state).len();
    let last = format!("requests-own-{}", own - 1);
    let id = hub::own(&rt.state)[own - 1].id.clone();
    press(&mut rt, Key::Down);
    while focus(&rt) != last {
        let before = focus(&rt);
        press(&mut rt, Key::Right);
        assert_ne!(focus(&rt), before);
    }
    // The remote is in the sidebar while it goes.
    press(&mut rt, Key::Function(2));
    let gone = id.clone();
    rt.update(move |s, _| s.requests.take_back(&gone));
    settle(&mut rt);
    press(&mut rt, Key::Right);
    let now = format!("requests-own-{}", own - 2);
    assert_eq!(focus(&rt), now);
    // Or on its page.
    let id = hub::own(&rt.state)[own - 2].id.clone();
    press(&mut rt, Key::Enter);
    assert!(matches!(rt.state.route, Route::Request(..)));
    rt.update(move |s, _| s.requests.take_back(&id));
    settle(&mut rt);
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), format!("requests-own-{}", own - 3));

    let mut rt = window(Route::MyRequests, true);
    let first = focus(&rt);
    press(&mut rt, Key::Down);
    let row = focus(&rt);
    assert_ne!(row, first);
    press(&mut rt, Key::Enter);
    assert_ne!(rt.state.route, Route::MyRequests);
    let id = row.strip_prefix("request-").unwrap().to_owned();
    rt.update(move |s, _| s.requests.take_back(&id));
    settle(&mut rt);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::MyRequests);
    assert_eq!(focus(&rt), first);
}
