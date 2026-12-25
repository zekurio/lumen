//! The library on a television: its name, one button for everything that sorts or filters, and
//! the grid, whose row in use always sits in the same place. A long library sorted by title has
//! its letters down the right edge, one stop to the right of the last column.

use std::cell::Cell;

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, memo, row, text};

use super::{Kept, QueryCache, SCROLL, edit, grid, here, tile_key, toolbar};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::{Id, Library, SortBy, SortByText, SortOrder, format, jump_letter};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::overlay::{Entry, Item, Menu, menu};
use crate::ui::kit::{Button, tile, tv};
use crate::ui::shell::{self, Page, sidebar};
use crate::ui::tv::{GLIDE, focus_sidebar};
use crate::ui::{font, icons};

/// The button over the grid, and the sheet it opens.
const BUTTON: &str = "library-options-trigger";
const OPTIONS: &str = "library-options";
const LETTERS: &str = "library-letters";
/// The button and the sheet with the other libraries, which the sidebar has no rows for.
const SWITCH: &str = "library-switch-trigger";
const LIBRARIES: &str = "library-switch";
/// The first line of the sheet, which is there whatever is set.
const FIRST_LINE: &str = "library-unwatched";

/// The room above the row in use, for its ring and its growth.
pub(super) const TOP: f32 = space::S4;
/// A letter is as large as anything a remote stops at.
const CELL: f32 = 40.;
/// What the letters take from the grid, with a gap on either side.
const GUTTER: f32 = CELL + 2. * space::S5;
/// Up to this many rows the arrows are quicker than the letters.
const LONG_FROM: usize = 6;

/// Where the remote is in the grid.
#[derive(Default)]
pub(super) struct Remote {
    /// The columns of the grid on show and the distance from one row to the next.
    rows: Cell<Option<(usize, f32)>>,
    /// The tile in use and its place in the order.
    at: Option<(Id, usize)>,
    /// The order the grid had when `at` was right.
    order: u64,
    /// There was nothing in the grid, so the page opened on its message.
    empty: bool,
}

fn cached(s: &State) -> Option<QueryCache> {
    let id = here(s)?;
    let query = s.screens.library.kept(id).query;
    Some(s.screens.library.query_cache(s, id, &query))
}

/// The letter a title is filed under.
fn letter_of(s: &State, id: &str) -> Option<char> {
    Some(jump_letter(&s.catalog.item(id)?.sort_title))
}

/// The letters that have titles, in the order of the grid, each with its first title. Empty
/// while the grid is short or sorted by something else.
fn letters(s: &State, cached: &QueryCache, kept: &Kept) -> Vec<(char, Id)> {
    let cols = s.screens.library.remote.rows.get().map_or(6, |r| r.0);
    if kept.query.sort != SortBy::Title || cached.ids.len() <= LONG_FROM * cols {
        return Vec::new();
    }
    let firsts = cached.jump_targets.iter().flatten();
    let mut out: Vec<_> = firsts
        .filter_map(|id| Some((letter_of(s, id)?, id.clone())))
        .collect();
    if kept.query.order == SortOrder::Descending {
        out.reverse();
    }
    if out.len() < 2 {
        out.clear();
    }
    out
}

fn letter_key(letter: char) -> String {
    format!("library-letter-{letter}")
}

/// Brings the row of tile `i` to its place.
fn show_row(s: &State, i: usize, glide: bool, tx: &mut Tx) {
    let Some((cols, stride)) = s.screens.library.remote.rows.get() else {
        return;
    };
    let y = (i / cols) as f32 * stride;
    if glide {
        tx.scroll_to_with(SCROLL, 0., y, GLIDE);
    } else {
        tx.scroll_to_y(SCROLL, y);
    }
}

/// Moves the remote to tile `i` and its row to its place.
fn go_to(s: &mut State, cached: &QueryCache, i: usize, glide: bool, tx: &mut Tx) {
    let Some(id) = cached.ids.get(i) else { return };
    show_row(s, i, glide, tx);
    tx.focus_when_shown(tile_key(id), true);
    if let Some(letter) = letter_of(s, id) {
        tx.scroll_center_in_instant(LETTERS, letter_key(letter));
    }
    let remote = &mut s.screens.library.remote;
    remote.at = Some((id.clone(), i));
    remote.order = cached.ids_hash;
    remote.empty = false;
}

/// There is no tile to stop at, only what the page says instead.
fn go_to_message(s: &mut State, tx: &mut Tx) {
    s.screens.library.remote = Remote {
        empty: true,
        ..Remote::default()
    };
    tx.focus_when_shown("library-message", true);
}

fn place_of(cached: &QueryCache, id: &str) -> Option<usize> {
    cached.ids.iter().position(|x| x == id)
}

/// Back from the sidebar. Titles may have arrived in the meantime, so the tile can be elsewhere.
pub fn resume(s: &mut State, key: &str, tx: &mut Tx) {
    let first = matches!(s.screens.library.remote.at, Some((_, 0)));
    enter(s, (!first).then_some(key), tx);
}

/// The page opens on its first tile, or on the one it was left from, `back`.
pub fn enter(s: &mut State, back: Option<&str>, tx: &mut Tx) {
    let Some(cached) = cached(s) else {
        return tx.focus("library-unknown", true);
    };
    let library = here(s).unwrap_or_default().to_owned();
    let kept = s.screens.library.kept_mut(&library);
    kept.scroll = None;
    let opened = kept.opened.take().map(|(id, _)| id);
    if let Some(button @ (BUTTON | SWITCH)) = back
        && opened.is_none()
    {
        return tx.focus(button, true);
    }
    let from = opened
        .as_deref()
        .or_else(|| back.and_then(|key| key.strip_prefix("library-tile-")));
    let at = from.and_then(|id| place_of(&cached, id)).unwrap_or(0);
    if cached.ids.is_empty() {
        go_to_message(s, tx);
    } else {
        go_to(s, &cached, at, false, tx);
    }
}

/// Titles arrive in batches while the page is open, and one that is taken off a list is gone
/// from it. Keep the row in use in its place through both.
pub(super) fn settle(s: &mut State, tx: &mut Tx) -> bool {
    let Some(cached) = cached(s) else {
        return false;
    };
    let remote = &s.screens.library.remote;
    if remote.order == cached.ids_hash {
        return false;
    }
    // Nothing has focus for a moment when the tile that had it is gone. Elsewhere, as in the
    // sidebar, the remote stays where it is.
    if tx
        .focused()
        .is_some_and(|key| !key.starts_with("library-tile-"))
        && !tx.focus_within("library-message")
    {
        return false;
    }
    let Some((id, was)) = remote.at.clone() else {
        let arrived = remote.empty && !cached.ids.is_empty();
        if arrived {
            go_to(s, &cached, 0, false, tx);
        }
        return arrived;
    };
    match place_of(&cached, &id) {
        // Nobody has moved yet, so the page still opens on whatever comes first.
        Some(_) if was == 0 => go_to(s, &cached, 0, false, tx),
        Some(now) => go_to(s, &cached, now, false, tx),
        None if cached.ids.is_empty() => go_to_message(s, tx),
        None => go_to(s, &cached, was.min(cached.ids.len() - 1), true, tx),
    }
    true
}

/// The arrows in the grid. Its sides and its end hold, except that Left leads to the sidebar and
/// Right to the letters.
pub(super) fn arrows(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(cached) = cached(s) else {
        return false;
    };
    let cols = s.screens.library.remote.rows.get().map_or(1, |r| r.0);
    let last = cached.ids.len().saturating_sub(1);
    let Some(i) = tx
        .focused()
        .and_then(|key| key.strip_prefix("library-tile-"))
        .and_then(|id| place_of(&cached, id))
    else {
        return false;
    };
    let to = match ev.key {
        Key::Left if i % cols == 0 => {
            focus_sidebar(s, tx);
            return true;
        }
        Key::Left => i - 1,
        Key::Right if i % cols == cols - 1 || i == last => {
            // A press before the tile has moved into place has already recorded it.
            s.screens.library.remote.at = Some((cached.ids[i].clone(), i));
            if let Some(letter) = letter_of(s, &cached.ids[i]) {
                tx.focus(letter_key(letter), true);
                tx.scroll_center_in_instant(LETTERS, letter_key(letter));
            }
            return true;
        }
        Key::Right => i + 1,
        Key::Up if i < cols => {
            s.screens.library.remote.at = Some((cached.ids[i].clone(), i));
            tx.focus(BUTTON, true);
            return true;
        }
        Key::Up => i - cols,
        // From above a short last row, Down lands on its last tile.
        Key::Down if i / cols < last / cols => (i + cols).min(last),
        Key::Down => return true,
        _ => return false,
    };
    go_to(s, &cached, to, true, tx);
    true
}

/// From the buttons, Down goes back to the tile the remote came from.
fn button_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let on_switch = tx.focused() == Some(SWITCH);
    match ev.key {
        Key::Left if !on_switch && switches(s) => tx.focus(SWITCH, true),
        Key::Left => focus_sidebar(s, tx),
        Key::Right if on_switch => tx.focus(BUTTON, true),
        Key::Right | Key::Up => {}
        Key::Down => {
            let Some(cached) = cached(s).filter(|c| !c.ids.is_empty()) else {
                return false;
            };
            let remote = &s.screens.library.remote;
            let cols = remote.rows.get().map_or(1, |r| r.0);
            let at = remote
                .at
                .as_ref()
                .and_then(|(id, _)| place_of(&cached, id))
                .filter(|i| *i < cols);
            go_to(s, &cached, at.unwrap_or(0), true, tx);
        }
        _ => return false,
    }
    true
}

/// Up and Down walk the letters and the grid follows. Left and Enter go into the grid: to the
/// tile the remote came from, or to the first title of another letter.
fn letter_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(cached) = cached(s) else {
        return false;
    };
    let id = here(s).unwrap_or_default();
    let all = letters(s, &cached, &s.screens.library.kept(id));
    let Some(i) = tx
        .focused()
        .and_then(|key| all.iter().position(|(l, _)| letter_key(*l) == key))
    else {
        return false;
    };
    let to = match ev.key {
        Key::Up if i == 0 => {
            tx.focus(BUTTON, true);
            return true;
        }
        Key::Up => i - 1,
        Key::Down if i + 1 < all.len() => i + 1,
        Key::Down | Key::Right => return true,
        Key::Left | Key::Enter => {
            let (letter, first) = &all[i];
            let came_from = s.screens.library.remote.at.clone().map(|(id, _)| id);
            let tile = came_from
                .filter(|id| letter_of(s, id) == Some(*letter))
                .unwrap_or_else(|| first.clone());
            if let Some(at) = place_of(&cached, &tile) {
                go_to(s, &cached, at, true, tx);
            }
            return true;
        }
        _ => return false,
    };
    let (letter, first) = &all[to];
    tx.focus(letter_key(*letter), true);
    tx.scroll_center_in(LETTERS, letter_key(*letter));
    if let Some(at) = place_of(&cached, first) {
        show_row(s, at, true, tx);
    }
    true
}

/// The letters. They stay where they are while the grid moves, and show where it is.
fn rail(t: &Theme, all: &[(char, Id)], ids_hash: u64, now: Option<char>, w: f32) -> El {
    let version = (t.fingerprint(), ids_hash, now, w.to_bits());
    memo(LETTERS, version, || {
        let cells = all.iter().map(|(letter, _)| {
            let ink = if now == Some(*letter) {
                t.accent_text
            } else {
                t.fg_3
            };
            let cell = row()
                .key(letter_key(*letter))
                .size(CELL, CELL)
                .center()
                .role("button")
                .label(trf!("library.jump_to", letter))
                .child(
                    tv::ink(text(letter.to_string()), t, ink)
                        .font(font::SETTING)
                        .a11y_hidden(),
                );
            tv::lit(cell, t)
        });
        col()
            .key(LETTERS)
            .absolute(w - CELL - space::S5, 0.)
            .w(CELL)
            .h_full()
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(space::S6)
            .role("group")
            .label(tr("library.jump"))
            .child(col().w_full().py(space::S4).children(cells))
            .on_key(letter_keys)
    })
}

/// What is set, in a few words: the sort when it is not the usual one, and every filter.
fn summary(kept: &Kept) -> String {
    let q = &kept.query;
    let usual = SortBy::default();
    let sort = (q.sort != usual || q.order != usual.default_order()).then(|| {
        if q.sort.has_order() && q.order != q.sort.default_order() {
            use crate::model::SortOrderText;
            format!("{} ({})", q.sort.label(), q.order.label(q.sort))
        } else {
            q.sort.label().to_owned()
        }
    });
    sort.into_iter()
        .chain(toolbar::filter_names(kept))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether the page leads to other libraries. The two personal lists are not among them.
fn switches(s: &State) -> bool {
    sidebar::has_more_libraries(s)
        && here(s).is_some_and(|id| sidebar::libraries(s).any(|lib| lib.id == id))
}

/// Every library, for a server that has more of them than the sidebar has rows.
fn library_entries(s: &State) -> Vec<Entry> {
    let now = here(s);
    sidebar::libraries(s)
        .map(|lib| {
            Item::new(lib.id.clone(), lib.name.clone())
                .checked(now == Some(&lib.id))
                .into()
        })
        .collect()
}

fn switch(s: &State, t: &Theme) -> Option<El> {
    let button = switches(s).then(|| {
        Button::new(tr("library.others"))
            .icon(&icons::LAYERS)
            .build(t)
    })?;
    Some(
        menu::trigger(button, LIBRARIES, false)
            .key(SWITCH)
            .on_press(|s: &mut State| {
                let entries = library_entries(s);
                s.menus.show(LIBRARIES, &entries);
            })
            .on_key(button_keys),
    )
}

fn head(s: &State, t: &Theme, library: &Library, kept: &Kept, count: Option<u32>, m: f32) -> El {
    let switch = switch(s, t);
    let head = row()
        .key("library-bar")
        .w_full()
        .px(m)
        .pt(tv::TOP)
        // The grid leaves room for the ring of its first row.
        .pb(tv::BELOW - TOP)
        .min_h(tv::TOP + tv::HEAD + tv::BELOW - TOP)
        .gap(tv::BUTTONS)
        .items_center();
    let Some(count) = count else {
        return head
            .child(tv::page_title(t, &library.name).grow(1.))
            .children(switch);
    };
    let set = summary(kept);
    let mut button = Button::new(tr("library.options"))
        .icon(&icons::SLIDERS)
        .build(t);
    if !set.is_empty() {
        button = button
            .label(format!("{}, {set}", tr("library.options")))
            .child(
                text(set)
                    .font(font::BODY_L.lh(20.))
                    .color(t.accent_text)
                    .max_w(300.)
                    .truncate()
                    .a11y_hidden(),
            );
    }
    head.child(toolbar::title(t, &library.name, &library.kind, count).grow(1.))
        .children(switch)
        .child(
            menu::trigger(button, OPTIONS, false)
                .key(BUTTON)
                .on_press(|s: &mut State| s.menus.show(OPTIONS, &[]))
                .on_key(button_keys),
        )
}

pub(super) fn view(
    s: &State,
    t: &Theme,
    cx: &mut Cx<State>,
    library: &Library,
    kept: &Kept,
    cached: &QueryCache,
) -> El {
    let w = shell::content_width(s, cx);
    let m = t.margin(w);
    let found = cached.ids.len() as u32;
    // Nothing in it at all, so there is nothing to sort or to filter either.
    let bare = found == 0 && (!kept.filtered() || !s.catalog.has_library_items(&library.id));
    let count = if kept.filtered() {
        found
    } else {
        library.total_count.max(found)
    };
    let all = letters(s, cached, kept);
    let content = if bare {
        empty(t, library, m)
    } else if found == 0 {
        grid::no_match(t, s, &library.id, kept, m)
    } else {
        let shape = super::shape(&library.kind);
        let end = if all.is_empty() { m } else { GUTTER };
        let (cols, tile_w) = grid::fit(t, shape, w, m, end);
        let stride = tile::cell_height(t, shape, tile_w) + tile::row_gap(t);
        s.screens.library.remote.rows.set(Some((cols, stride)));
        let ids = std::rc::Rc::clone(&cached.ids);
        grid::grid(t, ids, cached.ids_hash, shape, w, m, end)
    };
    let mut area = col().w_full().grow(1.).min_h(0.).child(
        col()
            .key(SCROLL)
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec::default())
            .child(content),
    );
    if !all.is_empty() {
        let at = s.screens.library.remote.at.as_ref();
        let now = at.and_then(|(id, _)| letter_of(s, id));
        area = area.child(rail(t, &all, cached.ids_hash, now, w));
    }
    let body = col()
        .key("library-page")
        .w_full()
        .h_full()
        .min_h(0.)
        .child(head(s, t, library, kept, (!bare).then_some(count), m))
        .child(area);
    let sheets = sheets(s, t, library, kept, count);
    shell::page(s, t, cx, Page::new(body).own_scroll().overlays(sheets))
}

/// A library with nothing in it. Its button leads somewhere that has something.
fn empty(t: &Theme, library: &Library, m: f32) -> El {
    let listed = matches!(
        library.id.as_str(),
        crate::backend::WATCHLIST | crate::backend::FAVOURITES
    );
    let mut buttons = row().gap(tv::BUTTONS);
    if !listed {
        buttons = buttons.child(
            Button::new(tr("library.check_again"))
                .primary()
                .icon(&icons::REFRESH)
                .build(t)
                .key("library-check")
                .on_press(|s: &mut State| s.online.refresh()),
        );
    }
    let home = Button::new(tr("library.go_home")).icon(&icons::HOME);
    let home = if listed { home.primary() } else { home };
    buttons = buttons.child(
        home.build(t)
            .key("library-home")
            .on_press(|s: &mut State| s.go_section(Route::Home)),
    );
    grid::empty_library(t, library, Some(buttons), m)
}

/// The sheet with everything there is to set, and over it the genres or the years.
fn sheets(s: &State, t: &Theme, library: &Library, kept: &Kept, count: u32) -> Vec<El> {
    let genre = s.menus.is(toolbar::GENRE);
    let year = s.menus.is(toolbar::YEAR);
    if s.menus.is(LIBRARIES) {
        let sheet = Menu::new(LIBRARIES, SWITCH, &library_entries(s))
            .label(tr("library.others"))
            .build(
                t,
                &s.menus,
                |s: &mut State| &mut s.menus,
                |s, id, _| s.go_section(Route::Library(id.to_owned())),
            );
        return sheet.into_iter().collect();
    }
    if !(genre || year || s.menus.is(OPTIONS)) {
        return Vec::new();
    }
    let mut out = vec![options(t, library, kept, count)];
    // The first entry of each is the heading, which is the sheet's title already.
    if genre {
        out.extend(choices(
            s,
            t,
            toolbar::GENRE,
            tr("library.genre"),
            &toolbar::genre_entries(s)[1..],
            toolbar::pick_genre,
        ));
    }
    if year {
        out.extend(choices(
            s,
            t,
            toolbar::YEAR,
            tr("library.year"),
            &toolbar::year_entries(s)[1..],
            toolbar::pick_year,
        ));
    }
    out
}

/// One of the lists the first sheet leads to. A choice returns to that sheet, as Back does.
fn choices(
    s: &State,
    t: &Theme,
    menu: &str,
    title: &str,
    entries: &[Entry],
    pick: Pick,
) -> Option<El> {
    Menu::new(menu, &toolbar::trigger_key(menu), entries)
        .label(title)
        .under(OPTIONS)
        .build(
            t,
            &s.menus,
            |s: &mut State| &mut s.menus,
            move |s, id, tx| {
                pick(s, id, tx);
                changed(s, tx);
                s.menus.show(OPTIONS, &[]);
            },
        )
}

fn options(t: &Theme, library: &Library, kept: &Kept, count: u32) -> El {
    let q = &kept.query;
    let f = &q.filter;
    let toggle = |label: &str, key: &str, on: bool, flip: fn(&mut Kept)| {
        tv::Line::new(label)
            .switch(on)
            .build(t)
            .key(key.to_owned())
            .role("switch")
            .checked(on)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                edit(s, flip);
                changed(s, tx);
            })
    };
    let opens = |label: &str, value: &str, menu: &'static str, list: fn(&State) -> Vec<Entry>| {
        tv::Line::new(label)
            .value(value)
            .more()
            .build(t)
            .key(toolbar::trigger_key(menu))
            .on_press(move |s: &mut State| {
                let entries = list(s);
                s.menus.show(menu, &entries[1..]);
            })
    };
    let any = tr("library.any");
    let years = f
        .years
        .map_or_else(|| any.to_owned(), |y| toolbar::year_label(Some(y)));
    let mut list = tv::list("library-options-list")
        .child(tv::heading(t, tr("library.filter")))
        .child(
            toggle(tr("library.unwatched"), FIRST_LINE, f.unwatched, |k| {
                k.query.filter.unwatched ^= true
            })
            .autofocus(),
        )
        .child(toggle("4K", "library-4k", f.uhd, |k| {
            k.query.filter.uhd ^= true
        }))
        .child(toggle(
            tr("common.favourites"),
            "library-favourites",
            f.favourite,
            |k| k.query.filter.favourite ^= true,
        ))
        .child(opens(
            tr("library.genre"),
            f.genre.as_deref().unwrap_or(any),
            toolbar::GENRE,
            toolbar::genre_entries,
        ))
        .child(opens(
            tr("library.year"),
            &years,
            toolbar::YEAR,
            toolbar::year_entries,
        ));
    if kept.filtered() {
        list = list.child(
            tv::Line::new(tr("library.clear_filters"))
                .build(t)
                .key("library-options-clear")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    edit(s, Kept::clear);
                    changed(s, tx);
                    // The line goes away with the filters.
                    tx.focus(FIRST_LINE, true);
                    tx.scroll_into_view(FIRST_LINE);
                }),
        );
    }
    list = list.children(sorts(t, kept));
    let (one, many) = toolbar::nouns(&library.kind);
    tv::sheet(
        t,
        tv::Sheet {
            key: "library-options-sheet",
            title: tr("library.options"),
            detail: Some(&format::count(count, one, many)),
            return_to: BUTTON,
        },
        list,
        |s: &mut State| s.menus.close(),
    )
}

/// The grid starts again at its top, and so does the remote when it comes back to it.
fn changed(s: &mut State, tx: &mut Tx) {
    s.screens.library.remote.at = None;
    tx.scroll_to_y(SCROLL, 0.);
}

type Pick = fn(&mut State, &str, &mut Tx);

/// The orders to choose from, out of the desktop's menu.
fn sorts(t: &Theme, kept: &Kept) -> Vec<El> {
    let line = |item: &Item| {
        let on = item.checked == Some(true);
        let id = item.id.clone();
        tv::Line::new(&item.label)
            .checked(on)
            .build(t)
            .key(menu::item_key(OPTIONS, &item.id))
            .role("menuitemradio")
            .checked(on)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                toolbar::pick_sort(s, &id, tx);
                changed(s, tx);
            })
    };
    let entries = toolbar::sort_entries(kept);
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Item(item) => line(item),
            Entry::Heading(words) => tv::heading(t, words),
            // The menu draws a line between what it sorts by and the direction.
            Entry::Separator => tv::heading(t, tr("library.order")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use crate::model::{Catalog, Item, Kind, LibraryKind};
    use crate::ui::tv::tests::{focus, place, press, television};
    use rune::Runtime;

    const LIBRARY: &str = "films";

    /// Four films under each of `letters`, every other one watched.
    fn catalogue(letters: &str) -> State {
        let films: Vec<_> = letters
            .chars()
            .flat_map(|letter| (0..4).map(move |i| (letter, i)))
            .enumerate()
            .map(|(n, (letter, i))| {
                let title = format!("{letter}{letter} film {i}");
                let mut film = Item::new(&format!("{letter}{i}"), Kind::Movie, LIBRARY, &title);
                film.runtime_seconds = Some(6000);
                film.genres = vec![if i == 0 { "Crime" } else { "Drama" }.into()];
                film.user.played = n % 2 == 1;
                film
            })
            .collect();
        let library = |id: &str, count| Library {
            id: id.into(),
            name: id.into(),
            kind: LibraryKind::Movies,
            sort_order: 0,
            total_count: count,
        };
        let libraries = vec![
            library(LIBRARY, films.len() as u32),
            library(crate::backend::WATCHLIST, 0),
        ];
        let mut s = State {
            session: Session::SignedIn,
            catalog: Catalog::new(libraries, films, vec![], vec![]),
            route: Route::Library(LIBRARY.into()),
            ..State::default()
        };
        let query = &mut s.screens.library.kept_mut(LIBRARY).query;
        query.sort = SortBy::Title;
        query.order = SortOrder::Ascending;
        s
    }

    fn open(letters: &str) -> Runtime<State> {
        television(catalogue(letters))
    }

    fn walk(rt: &mut Runtime<State>, keys: &[Key]) {
        for key in keys {
            press(rt, key.clone());
        }
    }

    fn times(rt: &mut Runtime<State>, key: Key, n: usize) {
        for _ in 0..n {
            press(rt, key.clone());
        }
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..15 {
            rt.frame(0.1);
        }
    }

    fn query(rt: &Runtime<State>) -> crate::model::LibraryQuery {
        rt.state.screens.library.kept(LIBRARY).query
    }

    #[test]
    fn the_row_in_use_keeps_its_place() {
        let mut rt = open("ABCDEFGHIJ");
        assert_eq!(focus(&rt), "library-tile-A0");
        settle(&mut rt);
        let start = place(&rt, "library-tile-A0");
        // Six across.
        times(&mut rt, Key::Right, 5);
        assert_eq!(focus(&rt), "library-tile-B1");
        assert_eq!(place(&rt, "library-tile-B1")[1], start[1]);
        press(&mut rt, Key::Down);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-C3");
        assert!((place(&rt, "library-tile-C3")[1] - start[1]).abs() < 1.);
        // The last row is short, and nothing is below it.
        times(&mut rt, Key::Down, 8);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-J3");
        times(&mut rt, Key::Up, 9);
        assert_eq!(focus(&rt), BUTTON);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), BUTTON);
        press(&mut rt, Key::Down);
        settle(&mut rt);
        // Back on the tile the remote came from.
        assert_eq!(focus(&rt), "library-tile-A3");
        assert_eq!(place(&rt, "library-tile-A3")[1], start[1]);
        times(&mut rt, Key::Left, 4);
        assert!(rt.state.tv.rail);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "library-tile-A0");
    }

    #[test]
    fn a_title_leads_back_to_its_tile() {
        let mut rt = open("ABCDEFGHIJ");
        walk(&mut rt, &[Key::Down, Key::Down, Key::Down, Key::Right]);
        settle(&mut rt);
        let tile = focus(&rt);
        let at = place(&rt, &tile);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!(focus(&rt), tile);
        assert!((place(&rt, &tile)[1] - at[1]).abs() < 1.);
        // Its sheet leads to the same page.
        walk(&mut rt, &[Key::ContextMenu, Key::Enter]);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        press(&mut rt, Key::Escape);
        settle(&mut rt);
        assert_eq!(focus(&rt), tile);
    }

    #[test]
    fn the_letters_move_the_grid() {
        let mut rt = open("ABCDEFGHIJ");
        times(&mut rt, Key::Right, 6);
        assert_eq!(focus(&rt), "library-letter-B");
        times(&mut rt, Key::Down, 3);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-letter-E");
        // Its first title is on the page before the remote goes there.
        assert!(place(&rt, "library-tile-E0")[1] < 288.);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "library-letter-E");
        press(&mut rt, Key::Left);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-E0");
        // Leaving again without another letter returns to the tile and not to the letter's first.
        times(&mut rt, Key::Right, 2);
        assert_eq!(focus(&rt), "library-letter-E");
        walk(&mut rt, &[Key::Left]);
        assert_eq!(focus(&rt), "library-tile-E1");
        walk(&mut rt, &[Key::Right]);
        times(&mut rt, Key::Up, 5);
        assert_eq!(focus(&rt), BUTTON);
    }

    #[test]
    fn a_short_library_has_no_letters_and_its_row_ends() {
        let mut rt = open("ABC");
        assert!(rt.find(LETTERS).is_none());
        times(&mut rt, Key::Right, 8);
        assert_eq!(focus(&rt), "library-tile-B1");
        // Neither has one that is sorted by something else.
        let mut s = catalogue("ABCDEFGHIJ");
        s.screens.library.kept_mut(LIBRARY).query.sort = SortBy::ReleaseDate;
        assert!(television(s).find(LETTERS).is_none());
    }

    #[test]
    fn the_sheet_stays_open_while_filters_are_set() {
        let mut rt = open("ABCDEFGHIJ");
        rt.update(|s, _| s.screens.library.kept_mut(LIBRARY).list = true);
        rt.frame(0.1);
        // A list is a desktop's choice.
        assert!(rt.find("library-tile-A0-art").is_some());
        walk(&mut rt, &[Key::Up, Key::Enter]);
        assert_eq!(focus(&rt), FIRST_LINE);
        press(&mut rt, Key::Enter);
        assert!(query(&rt).filter.unwatched);
        assert_eq!(focus(&rt), FIRST_LINE);
        walk(&mut rt, &[Key::Down, Key::Down, Key::Down, Key::Enter]);
        assert_eq!(focus(&rt), "library-genre-item-any");
        // Back leads to the first sheet, and so does a choice.
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), toolbar::trigger_key(toolbar::GENRE));
        walk(&mut rt, &[Key::Enter, Key::Down, Key::Enter]);
        assert_eq!(query(&rt).filter.genre.as_deref(), Some("Crime"));
        assert_eq!(focus(&rt), toolbar::trigger_key(toolbar::GENRE));
        walk(&mut rt, &[Key::Down, Key::Down, Key::Enter]);
        assert!(!rt.state.screens.library.kept(LIBRARY).filtered());
        assert_eq!(focus(&rt), FIRST_LINE);
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), BUTTON);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "library-tile-A0");
    }

    #[test]
    fn nothing_found_and_nothing_there_can_both_be_left() {
        let mut s = catalogue("ABCDEFGHIJ");
        s.screens.library.kept_mut(LIBRARY).query.filter.uhd = true;
        let mut rt = television(s);
        assert_eq!(focus(&rt), "library-clear");
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), BUTTON);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "library-clear");
        press(&mut rt, Key::Enter);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-A0");
        // The first films to arrive take the place of the message and of its button.
        let mut rt = open("");
        assert_eq!(focus(&rt), "library-check");
        rt.update(|s, tx| {
            let films = catalogue("AB").catalog.items().to_vec();
            let ids = films.iter().map(|film| film.id.clone()).collect();
            for film in films {
                s.catalog.insert(film, false);
            }
            s.catalog.append_page(LIBRARY, ids, None, true);
            // The window handles what arrived in the same turn.
            crate::ui::screens::poll(s, 0., tx);
        });
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-A0");
        let mut s = catalogue("ABC");
        s.route = Route::Library(crate::backend::WATCHLIST.into());
        let mut rt = television(s);
        assert_eq!(focus(&rt), "library-home");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Home);
    }

    /// Titles arrive in batches, and marking one watched takes it out of the unwatched.
    #[test]
    fn the_remote_stays_while_titles_come_and_go() {
        let mut s = catalogue("CDEFGHIJ");
        s.screens.library.kept_mut(LIBRARY).query.filter.unwatched = true;
        let mut rt = television(s);
        assert_eq!(focus(&rt), "library-tile-C0");
        walk(&mut rt, &[Key::Right, Key::Right]);
        assert_eq!(focus(&rt), "library-tile-D0");
        rt.update(|s, _| s.catalog.item_mut("D0").unwrap().user.played = true);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-D2");
        rt.update(|s, _| s.catalog.item_mut("D1").unwrap().user.played = false);
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-tile-D2");
        walk(&mut rt, &[Key::Left]);
        assert_eq!(focus(&rt), "library-tile-D1");
        // With the last of them the message comes back.
        rt.update(|s, _| {
            let ids: Vec<_> = s.catalog.items().iter().map(|x| x.id.clone()).collect();
            for id in ids {
                s.catalog.item_mut(&id).unwrap().user.played = true;
            }
        });
        settle(&mut rt);
        assert_eq!(focus(&rt), "library-clear");
    }

    /// Batches of a large library arrive while the remote is in the sidebar. One press leads
    /// back in, to the first tile if it was on the first.
    #[test]
    fn right_leads_back_into_a_library_that_grew() {
        for downs in [0, 5] {
            let order = |n: usize| (1000 + n) % 2000;
            let batch = |s: &mut State, of: usize, first: bool| {
                let mut ids: Vec<Id> = Vec::new();
                for n in (of * 200..(of + 1) * 200).map(order) {
                    let title = format!("Film {n:04}");
                    let mut film = Item::new(&format!("n{n:04}"), Kind::Movie, LIBRARY, &title);
                    film.runtime_seconds = Some(6000);
                    ids.push(film.id.clone());
                    s.catalog.insert(film, false);
                }
                s.catalog.append_page(LIBRARY, ids, None, first);
            };
            let mut s = catalogue("");
            batch(&mut s, 0, true);
            let mut rt = television(s);
            times(&mut rt, Key::Down, downs);
            settle(&mut rt);
            let was = focus(&rt);
            press(&mut rt, Key::Left);
            assert!(rt.state.tv.rail);
            for of in 1..10 {
                rt.update(|s, tx| {
                    batch(s, of, false);
                    crate::ui::screens::poll(s, 0., tx);
                });
                settle(&mut rt);
            }
            press(&mut rt, Key::Right);
            settle(&mut rt);
            let first = "library-tile-n0000";
            assert_eq!(focus(&rt), if downs == 0 { first } else { &was });
        }
    }
}
