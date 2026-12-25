//! Home and as many places as fit beside search. Below 960, a single
//! button names the current place and opens the complete list.

use rune::{Current, Cx, El, Icon, Tx, col, el, icon, row, text};

use super::bar::{self, Look};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::{Library, LibraryKind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size},
};
use crate::ui::kit::overlay::{Entry, Item, Menu, menu};
use crate::ui::{font, icons, kit};

/// The id of Home among the places.
pub const HOME: &str = "home";
/// The id of Requests among the places. A server's own ids never start like this.
pub const REQUESTS: &str = "lumen:requests";
/// The menu of every place, opened by the folded place button.
pub const PLACES_MENU: &str = "shell-places";
/// The menu of the libraries that do not fit, opened by More.
pub const MORE_MENU: &str = "shell-more";
/// The folded place button.
pub const PLACES: &str = "header-places";
/// The More button.
pub const MORE: &str = "header-more";

/// The element key of a place in the bar.
pub fn key(id: &str) -> String {
    format!("header-place-{id}")
}

/// The libraries in the server's order (`Catalog` keeps them sorted).
pub fn libraries(s: &State) -> &[Library] {
    s.catalog.libraries()
}

/// The page a place opens.
fn route(id: &str) -> Route {
    match id {
        HOME => Route::Home,
        REQUESTS => Route::Requests,
        _ => Route::Library(id.to_owned()),
    }
}

/// Everything after Home, as its id, its name and its icon: the libraries, then Requests where
/// the server takes them.
fn places(s: &State) -> Vec<(&str, &str, &'static Icon)> {
    let requests = s
        .requests
        .available()
        .then(|| (REQUESTS, tr("requests.title"), &icons::REQUEST));
    libraries(s)
        .iter()
        .map(|l| (l.id.as_str(), l.name.as_str(), library_icon(&l.kind)))
        .chain(requests)
        .collect()
}

/// How wide a place's name sets in 16 point Sofia Sans, from the average advance of its
/// letters. Rune has no way to measure text before layout, so the fit is an estimate that
/// errs wide.
fn text_width(name: &str, on: bool) -> f32 {
    let per = if on { 8.45 } else { 8.2 };
    name.chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | 't' | 'f' | 'r' | ' ' | 'I' => per * 0.62,
            'm' | 'w' | 'M' | 'W' => per * 1.45,
            c if c.is_uppercase() => per * 1.15,
            _ => per,
        })
        .sum()
}

/// A place link's width: its name and 10 points either side.
fn link_width(name: &str, on: bool) -> f32 {
    text_width(name, on) + 20.0
}

/// How many library names fit in a bar this wide, beside `right` points of search, bell,
/// avatar and window buttons. `None` below 960, where the places fold into one button.
pub fn shown_with_leading(
    width: f32,
    left_pad: f32,
    names: &[(&str, bool)],
    home_on: bool,
    right: f32,
) -> Option<usize> {
    if width < size::COMPACT_BELOW {
        return None;
    }
    // With the mark: leading padding, the mark's press target less the 4 it reaches past the
    // margin, a gap, and the nav's own 14. Without it (macOS): leading padding directly.
    let left = if bar::SHOW_MARK {
        left_pad + 28.0 + 4.0 + 14.0
    } else {
        left_pad
    };
    let more = text_width(tr("common.more"), false) + 4.0 + 16.0 + 20.0 + 2.0;
    let room = width - left - link_width(tr("common.home"), home_on) - 2.0 - 16.0 - right;
    let mut used = 0.;
    let mut with_menu = 0;
    for (name, on) in names {
        used += link_width(name, *on) + 2.0;
        if used > room {
            // A single, exceptionally wide name can use the folded selector.
            // Otherwise "More" should always offer a choice of destinations.
            return (names.len() > 1).then(|| with_menu.min(names.len() - 2));
        }
        if used + more <= room {
            with_menu += 1;
        }
    }
    Some(names.len())
}

/// The icon a library shows in a menu, by what it holds.
pub fn library_icon(kind: &LibraryKind) -> &'static Icon {
    match kind {
        LibraryKind::Movies => &icons::FILM,
        LibraryKind::Series => &icons::TV,
        LibraryKind::Mixed => &icons::LAYERS,
        LibraryKind::Audiobooks => &icons::HEADPHONES,
        LibraryKind::Ebooks | LibraryKind::Manga => &icons::BOOK,
        LibraryKind::Podcasts => &icons::MIC,
        LibraryKind::Other(_) => &icons::GRID,
    }
}

fn place_item(id: &str, label: &str, glyph: &'static Icon, current: Option<&str>) -> Entry {
    Item::new(id, label)
        .icon(glyph)
        .checked(current == Some(id))
        .into()
}

/// Every place, for the folded button's menu.
pub fn place_entries(s: &State) -> Vec<Entry> {
    let current = super::current_place(s);
    let current = current.as_deref();
    let mut entries = vec![
        place_item(HOME, tr("common.home"), &icons::HOME, current),
        Entry::Separator,
    ];
    entries.extend(
        places(s)
            .into_iter()
            .map(|(id, name, glyph)| place_item(id, name, glyph, current)),
    );
    entries
}

/// The places behind More: every one after the first `shown`.
pub fn more_entries(s: &State, shown: usize) -> Vec<Entry> {
    let current = super::current_place(s);
    let current = current.as_deref();
    places(s)
        .into_iter()
        .skip(shown)
        .map(|(id, name, glyph)| place_item(id, name, glyph, current))
        .collect()
}

fn pick(s: &mut State, id: &str, _tx: &mut Tx) {
    bar::go(s, route(id));
}

/// How many names the bar shows for this window and state. `None` when folded.
pub fn shown_now(s: &State, cx: &Cx<State>) -> Option<usize> {
    let width = cx.window_width();
    let left_pad = bar::leading_pad(width, cx.chrome_insets());
    let current = super::current_place(s);
    let names: Vec<(&str, bool)> = places(s)
        .into_iter()
        .map(|(id, name, _)| (name, current.as_deref() == Some(id)))
        .collect();
    let right = bar::right_width(s, cx, true);
    shown_with_leading(
        width,
        left_pad,
        &names,
        current.as_deref() == Some(HOME),
        right,
    )
}

/// The places in the bar: names and More, or the folded button.
pub(super) fn nav(s: &State, t: &Theme, cx: &Cx<State>, look: Look) -> El {
    let current = super::current_place(s);
    let current = current.as_deref();
    let Some(n) = shown_now(s, cx) else {
        return folded(s, t, look, current);
    };
    let places = places(s);
    let mut nav = row()
        .key("header-nav")
        .role("navigation")
        .label(tr("header.places"))
        .gap(2.0)
        .items_center()
        .child(link(
            t,
            look,
            HOME,
            tr("common.home"),
            current == Some(HOME),
        ));
    if bar::SHOW_MARK {
        nav = nav.ml(14.0);
    } else if cx.chrome_insets().leading == 0.0 {
        // Align the Home label flush with the page margin when traffic lights are absent (full screen).
        nav = nav.ml(-10.0);
    }
    for (id, name, _) in &places[..n] {
        nav = nav.child(link(t, look, id, name, current == Some(*id)));
    }
    if n < places.len() {
        // More carries the marker when the current place is behind it.
        let behind = places[n..].iter().any(|(id, ..)| current == Some(*id));
        nav = nav.child(more(s, t, look, n, behind));
    }
    nav
}

/// The type of a place: 500 16 on a 20 point line, 650 for the current one.
fn place_style(on: bool) -> rune::TextStyle {
    rune::TextStyle {
        size: 16.0,
        line_height: 20.0,
        weight: if on { 650.0 } else { 500.0 },
        ..font::BODY
    }
}

/// Only the active link mounts this marker. Rune matches its removal and
/// insertion across links to slide it from the previous selection.
fn marker(t: &Theme) -> El {
    el().key("active-place")
        .size(18.0, 3.0)
        .mt(4.0)
        .radius(radius::FULL)
        .fill(t.accent)
        .matched("active-place")
        .matched_in_place()
        .matched_motion(motion::SETTLE)
        .a11y_hidden()
}

/// A press target in the bar with the look of `.k-nav a`.
fn press_target(el: El, t: &Theme) -> El {
    kit::focus_ring(
        el.h(36.0)
            .radius(radius::FULL)
            .focusable(true)
            .no_window_drag()
            .hover_group()
            .hover_motion(motion::SNAP, motion::SNAP),
        t,
    )
}

fn link(t: &Theme, look: Look, id: &str, name: &str, on: bool) -> El {
    let ink = if on { look.ink } else { look.quiet };
    let mut link = col()
        .key(key(id))
        .px(10.0)
        .pt(8.0)
        .items_center()
        .role("link")
        .label(name.to_owned())
        .child(
            text(name.to_owned())
                .font(place_style(on))
                .color(ink)
                .group_color(look.ink)
                .a11y_hidden(),
        )
        .children(on.then(|| marker(t)));
    if on {
        link = link.current(Current::Page);
    }
    let route = route(id);
    press_target(link, t).on_press(move |s: &mut State| bar::go(s, route.clone()))
}

fn more(s: &State, t: &Theme, look: Look, shown: usize, behind: bool) -> El {
    let open = s.menus.is(MORE_MENU);
    let label = col()
        .pt(8.0)
        .items_center()
        .child(
            text(tr("common.more"))
                .font(place_style(behind))
                .color(if behind || open { look.ink } else { look.quiet })
                .group_color(look.ink)
                .a11y_hidden(),
        )
        .children(behind.then(|| marker(t)));
    let button = row()
        .key(MORE)
        .px(10.0)
        .items_start()
        .gap(4.0)
        .role("button")
        .label(tr("header.more_places"))
        .child(label)
        .child(
            icon(
                if open {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                },
                16.0,
            )
            .color(if open { look.ink } else { look.faint })
            .group_color(look.ink)
            .mt(10.0)
            .a11y_hidden(),
        );
    menu::trigger(press_target(button, t), MORE_MENU, open).on_press(move |s: &mut State| {
        let entries = more_entries(s, shown);
        s.menus.toggle(MORE_MENU, &entries);
    })
}

/// The place's name for the folded button: Home, a library, or the page.
fn place_name(s: &State, current: Option<&str>) -> String {
    match (current, &s.route) {
        (Some(HOME), _) => tr("common.home").into(),
        (Some(REQUESTS), _) => tr("requests.title").into(),
        (Some(id), _) => s
            .catalog
            .library(id)
            .map_or_else(|| tr("common.home").into(), |l| l.name.clone()),
        (None, Route::Settings(_)) => tr("common.settings").into(),
        (None, Route::SignIn) => tr("common.sign_in").into(),
        _ => tr("common.home").into(),
    }
}

/// Below 960 wide: one button that names the current place, `.k-place`.
fn folded(s: &State, t: &Theme, look: Look, current: Option<&str>) -> El {
    let open = s.menus.is(PLACES_MENU);
    let name = place_name(s, current);
    let mut button = row()
        .key(PLACES)
        .pl(12.0)
        .pr(10.0)
        .gap(6.0)
        .items_center()
        .role("button")
        .label(trf!("header.places_now", name))
        .help(tr("header.go_to"))
        .child(
            text(name)
                .font(place_style(true))
                .color(if open { look.ink } else { look.quiet })
                .group_color(look.ink)
                .a11y_hidden(),
        )
        .child(
            icon(
                if open {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                },
                14.0,
            )
            .color(if open { look.ink } else { look.quiet })
            .group_color(look.ink)
            .a11y_hidden(),
        );
    if bar::SHOW_MARK {
        button = button.ml(12.0);
    }
    menu::trigger(press_target(button, t), PLACES_MENU, open).on_press(|s: &mut State| {
        let entries = place_entries(s);
        s.menus.toggle(PLACES_MENU, &entries);
    })
}

/// The places' menus, when one is open.
pub(super) fn menus(s: &State, t: &Theme, cx: &Cx<State>) -> Vec<El> {
    let mut layer = Vec::new();
    if s.menus.is(PLACES_MENU) {
        let entries = place_entries(s);
        layer.extend(
            Menu::new(PLACES_MENU, PLACES, &entries)
                .label(tr("header.places"))
                .build(t, &s.menus, |s| &mut s.menus, pick),
        );
    }
    if s.menus.is(MORE_MENU) {
        let shown = shown_now(s, cx).unwrap_or(0);
        let entries = more_entries(s, shown);
        layer.extend(
            Menu::new(MORE_MENU, MORE, &entries)
                .label(tr("header.more_places"))
                .build(t, &s.menus, |s| &mut s.menus, pick),
        );
    }
    layer
}
