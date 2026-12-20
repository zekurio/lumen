//! Home and as many places as fit beside search. Below 960, a single
//! button names the current place and opens the complete list.

use rune::{Color, Current, Cx, El, Icon, Tx, col, el, icon, row, text};

use super::bar::{self, Look};
use crate::app::{Route, State};
use crate::model::{Library, LibraryKind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size},
};
use crate::ui::kit::overlay::{Entry, Item, Menu, menu};
use crate::ui::{font, icons, kit};

/// The id of Home among the places.
pub const HOME: &str = "home";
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
#[cfg(test)]
pub fn shown(width: f32, names: &[(&str, bool)], home_on: bool, right: f32) -> Option<usize> {
    shown_with_leading(width, super::margin(width), names, home_on, right)
}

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
    let more = text_width("More", false) + 4.0 + 16.0 + 20.0 + 2.0;
    let room = width - left - link_width("Home", home_on) - 2.0 - 16.0 - right;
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

/// Every place, for the folded button's menu: Home, then the libraries.
pub fn place_entries(s: &State) -> Vec<Entry> {
    let current = super::current_place(s);
    let current = current.as_deref();
    let mut entries = vec![
        place_item(HOME, "Home", &icons::HOME, current),
        Entry::Separator,
    ];
    entries.extend(
        libraries(s)
            .iter()
            .map(|l| place_item(&l.id, &l.name, library_icon(&l.kind), current)),
    );
    entries
}

/// The libraries behind More: every one after the first `shown`.
pub fn more_entries(s: &State, shown: usize) -> Vec<Entry> {
    let current = super::current_place(s);
    let current = current.as_deref();
    libraries(s)
        .iter()
        .skip(shown)
        .map(|l| place_item(&l.id, &l.name, library_icon(&l.kind), current))
        .collect()
}

fn pick(s: &mut State, id: &str, _tx: &mut Tx) {
    let route = if id == HOME {
        Route::Home
    } else {
        Route::Library(id.to_owned())
    };
    bar::go(s, route);
}

/// How many names the bar shows for this window and state. `None` when folded.
pub fn shown_now(s: &State, cx: &Cx<State>) -> Option<usize> {
    let width = cx.window_width();
    let left_pad = bar::leading_pad(width, cx.chrome_insets());
    let current = super::current_place(s);
    let libs = libraries(s);
    let names: Vec<(&str, bool)> = libs
        .iter()
        .map(|l| (l.name.as_str(), current.as_deref() == Some(l.id.as_str())))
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
    let libs = libraries(s);
    let mut nav = row()
        .key("header-nav")
        .role("navigation")
        .label("Places")
        .gap(2.0)
        .items_center()
        .child(link(t, look, HOME, "Home", current == Some(HOME)));
    if bar::SHOW_MARK {
        nav = nav.ml(14.0);
    } else if cx.chrome_insets().leading == 0.0 {
        // Align the Home label flush with the page margin when traffic lights are absent (full screen).
        nav = nav.ml(-10.0);
    }
    for l in &libs[..n] {
        nav = nav.child(link(
            t,
            look,
            &l.id,
            &l.name,
            current == Some(l.id.as_str()),
        ));
    }
    if n < libs.len() {
        // More carries the marker when the current library is behind it.
        let behind = libs[n..].iter().any(|l| current == Some(l.id.as_str()));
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

/// The current place's marker under the name.
/// Other links keep a clear one so every name sits on the same line.
fn marker(t: &Theme, on: bool) -> El {
    el().w(18.0)
        .h(3.0)
        .mt(4.0)
        .radius(radius::FULL)
        .fill(if on { t.accent } else { Color::TRANSPARENT })
        .a11y_hidden()
}

/// A press target in the bar with the look of `.k-nav a`.
fn press_target(el: El, t: &Theme, look: Look) -> El {
    kit::focus_ring(
        el.h(36.0)
            .radius(radius::FULL)
            .focusable(true)
            .no_window_drag()
            .hover_group()
            .hover_fill(look.wash)
            .press_fill(look.press)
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
        .child(marker(t, on));
    if on {
        link = link.current(Current::Page);
    }
    let route = if id == HOME {
        Route::Home
    } else {
        Route::Library(id.to_owned())
    };
    press_target(link, t, look).on_press(move |s: &mut State| bar::go(s, route.clone()))
}

fn more(s: &State, t: &Theme, look: Look, shown: usize, behind: bool) -> El {
    let open = s.menus.is(MORE_MENU);
    let label = col()
        .pt(8.0)
        .items_center()
        .child(
            text("More")
                .font(place_style(behind))
                .color(if behind { look.ink } else { look.quiet })
                .group_color(look.ink)
                .a11y_hidden(),
        )
        .child(marker(t, behind));
    let button = row()
        .key(MORE)
        .px(10.0)
        .items_start()
        .gap(4.0)
        .role("button")
        .label("More places")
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
            .color(look.faint)
            .mt(10.0)
            .a11y_hidden(),
        );
    let button = if open { button.fill(look.wash) } else { button };
    menu::trigger(press_target(button, t, look), MORE_MENU, open).on_press(move |s: &mut State| {
        let entries = more_entries(s, shown);
        s.menus.toggle(MORE_MENU, &entries);
    })
}

/// The place's name for the folded button: Home, a library, or the page.
fn place_name(s: &State, current: Option<&str>) -> String {
    match (current, &s.route) {
        (Some(HOME), _) => "Home".into(),
        (Some(id), _) => s
            .catalog
            .library(id)
            .map_or_else(|| "Home".into(), |l| l.name.clone()),
        (None, Route::Settings(_)) => "Settings".into(),
        (None, Route::SignIn) => "Sign in".into(),
        _ => "Home".into(),
    }
}

/// Below 960 wide: one button that names the current place, `.k-place`.
fn folded(s: &State, t: &Theme, look: Look, current: Option<&str>) -> El {
    let open = s.menus.is(PLACES_MENU);
    let fill = match (look.clear, open) {
        (true, false) => Color::WHITE.alpha(0.14),
        (true, true) => Color::WHITE.alpha(0.24),
        (false, false) => t.surface_2,
        (false, true) => t.surface_3,
    };
    let hover = if look.clear {
        Color::WHITE.alpha(0.24)
    } else {
        t.surface_3
    };
    let name = place_name(s, current);
    let mut button = row()
        .key(PLACES)
        .h(36.0)
        .pl(12.0)
        .pr(10.0)
        .gap(6.0)
        .items_center()
        .radius(radius::FULL)
        .fill(fill)
        .role("button")
        .label(format!("Places, now {name}"))
        .help("Go to")
        .focusable(true)
        .no_window_drag()
        .hover_fill(hover)
        .press_scale(0.98)
        .hover_motion(motion::SNAP, motion::SNAP)
        .child(
            text(name)
                .font(place_style(true))
                .color(look.ink)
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
            .color(if look.clear { t.on_ink_2 } else { t.fg_3 })
            .a11y_hidden(),
        );
    if bar::SHOW_MARK {
        button = button.ml(12.0);
    }
    menu::trigger(kit::focus_ring(button, t), PLACES_MENU, open).on_press(|s: &mut State| {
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
                .label("Places")
                .build(t, &s.menus, |s| &mut s.menus, pick),
        );
    }
    if s.menus.is(MORE_MENU) {
        let shown = shown_now(s, cx).unwrap_or(0);
        let entries = more_entries(s, shown);
        layer.extend(
            Menu::new(MORE_MENU, MORE, &entries)
                .label("More places")
                .build(t, &s.menus, |s| &mut s.menus, pick),
        );
    }
    layer
}
