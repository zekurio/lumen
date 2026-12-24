//! Search in the header: the field, and the jump list under it with what the catalogue finds.
//! Up and Down move the highlight, Enter opens the highlighted result, Escape closes the list.

use crate::model::CatalogText;
use rune::{Align, Cx, El, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, row, text};

use super::bar;
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::{Item, Kind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::font;
use crate::ui::kit::controls::TextField;
use crate::ui::kit::overlay::surface;

/// The field's frame. The editor inside is `header-search-input`.
pub const FIELD: &str = "header-search";
pub const INPUT: &str = "header-search-input";
/// The jump list. Its rows are `header-jump-0`, `header-jump-1` and so on.
pub const JUMP: &str = "header-jump";
/// Give the place links room around the point where navigation unfolds.
pub(super) fn field_width(window: f32) -> f32 {
    (window * 0.34 - 110.).clamp(200., 400.)
}

/// The most results the jump list shows.
const MAX: usize = 8;

/// Opens search and puts the caret in it: Ctrl K, and the search icon below 960 wide.
pub(super) fn focus(s: &mut State, tx: &mut Tx) {
    s.menus.close();
    s.shell.search_open = true;
    s.shell.jump = !s.search.text.trim().is_empty();
    tx.focus(INPUT, true);
}

/// What the jump list shows for the text in the field.
fn results(s: &State) -> Vec<&Item> {
    if s.client.is_some() && !s.online.searching {
        return s
            .online
            .results
            .iter()
            .filter_map(|id| s.catalog.item(id))
            .take(MAX)
            .collect();
    }
    s.catalog
        .search(&s.search.text)
        .into_iter()
        .take(MAX)
        .collect()
}

/// Opens a result and leaves search.
fn open(s: &mut State, id: String, tx: &mut Tx) {
    tx.blur();
    s.search.clear();
    bar::go(s, Route::Detail(id));
}

/// Opens the highlighted result, or the first. Nothing when nothing matches.
fn open_highlighted(s: &mut State, tx: &mut Tx) {
    let found = results(s);
    let Some(item) = found
        .get(s.shell.highlight)
        .or_else(|| found.first())
        .map(|i| i.id.clone())
    else {
        return;
    };
    open(s, item, tx);
}

/// Keys while the field has focus, before the editor sees them.
fn keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo || ev.mods.shift {
        return false;
    }
    let typed = !s.search.text.trim().is_empty();
    match &ev.key {
        Key::Down | Key::Up if typed => {
            let n = results(s).len();
            s.shell.jump = true;
            if n > 0 {
                let h = s.shell.highlight.min(n - 1);
                s.shell.highlight = if ev.key == Key::Down {
                    (h + 1) % n
                } else {
                    (h + n - 1) % n
                };
                tx.scroll_into_view(format!("{JUMP}-{}", s.shell.highlight));
            }
            true
        }
        Key::Enter if typed => {
            open_highlighted(s, tx);
            true
        }
        Key::Escape if s.shell.jump || s.shell.search_open => {
            let empty = s.search.text.is_empty();
            s.shell.close_search(empty || s.tv_mode());
            if s.tv_mode() {
                tx.focus(bar::SEARCH_OPEN, true);
            }
            true
        }
        _ => false,
    }
}

/// The search field, `width` wide, in the night colours over artwork.
pub(super) fn field(s: &State, t: &Theme, clear: bool, width: f32) -> El {
    let field = TextField::search(FIELD, &s.search, |s| &mut s.search)
        .on_art(clear)
        .width(width)
        .on_change(|s: &mut State, _: &mut Tx| {
            s.shell.jump = !s.search.text.trim().is_empty();
            s.shell.highlight = 0;
        })
        .build(t)
        .no_window_drag();
    row()
        .key("header-search-box")
        .items_center()
        .child(field)
        .on_key_preview(keys)
        .on_focus_within_change(|s: &mut State, on: bool, _: &mut Tx| {
            if !on {
                // The jump list's rows take no focus, so a press on one keeps the field
                // focused. Anything else that takes focus closes search.
                let empty = s.search.text.is_empty();
                s.shell.close_search(empty || s.tv_mode());
            }
        })
}

/// The kind of a result in plain words.
fn kind_word(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Movie => tr("search.film"),
        Kind::Series => tr("search.series"),
        Kind::Audiobook => tr("search.audiobook"),
        Kind::Ebook => tr("search.book"),
        Kind::Podcast => tr("search.podcast"),
        Kind::Manga => tr("search.manga"),
        Kind::Season | Kind::Episode => return None,
    })
}

/// A result's line of facts: its kind, then the first facts the catalogue gives.
fn facts(s: &State, item: &Item) -> String {
    let mut parts: Vec<String> = kind_word(item.kind).map(String::from).into_iter().collect();
    parts.extend(s.catalog.facts(item).into_iter().take(3));
    parts.join(" · ")
}

/// The list under the field, while text is typed and the list is open.
pub(super) fn jump_list(s: &State, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let typed = s.search.text.trim();
    if !s.shell.jump || typed.is_empty() {
        return None;
    }
    let w = bar::search_width(s, cx);
    let found = results(s);
    let highlight = s.shell.highlight.min(found.len().saturating_sub(1));
    let mut list = col()
        .key(JUMP)
        .role("listbox")
        .label(tr("search.results"))
        .w(w)
        .padding(space::S1)
        .radius(radius::R3)
        .fill(t.surface_2)
        .border(1.0, t.line_2);
    if found.is_empty() && s.online.searching {
        list = list.child(
            text(tr("search.busy"))
                .font(font::BODY)
                .color(t.fg_2)
                .padding(space::S3)
                .role("status"),
        );
    } else if found.is_empty() {
        list = list.child(
            col()
                .padding(space::S3)
                .gap(space::S1)
                .child(
                    text(trf!("search.no_match", text = typed))
                        .font(font::STRONG)
                        .color(t.fg)
                        .wrap()
                        .w_full(),
                )
                .child(
                    text(tr("search.no_match_help"))
                        .font(font::SMALL)
                        .color(t.fg_3)
                        .wrap()
                        .w_full(),
                )
                .role("status"),
        );
    } else {
        // A short window scrolls the list rather than letting it run off the bottom.
        let room = (cx.window_size().1 - size::HEADER - 6.0 - space::S4).max(120.0);
        list = list.max_h(room).child(
            col()
                .key("header-jump-scroll")
                .max_h(room - 2.0 * space::S1)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .children(
                    found
                        .iter()
                        .enumerate()
                        .map(|(i, item)| result_row(s, t, item, i, i == highlight)),
                ),
        );
    }
    Some(
        surface::pop(list, t)
            .anchored(FIELD, Side::Bottom, Align::End, 6.0)
            .anchored_round()
            .transition_motion(motion::SNAP, motion::SNAP)
            .on_escape(|s: &mut State, _: &mut Tx| {
                let empty = s.search.text.is_empty();
                s.shell.close_search(empty || s.tv_mode());
            }),
    )
}

fn result_row(s: &State, t: &Theme, item: &Item, index: usize, lit: bool) -> El {
    let id = item.id.clone();
    let picture = el()
        .size(32.0, 48.0)
        .clip_rounded(radius::R1)
        .child(s.poster(&item.poster).el(t, 32.0, 48.0))
        .a11y_hidden();
    let words = col()
        .gap(2.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(
            text(item.title.clone())
                .font(font::STRONG)
                .color(t.fg)
                .wrap()
                .w_full(),
        )
        .child(
            text(facts(s, item))
                .font(font::SMALL)
                .color(t.fg_3)
                .truncate(),
        )
        .a11y_hidden();
    let mut row = row()
        .key(format!("{JUMP}-{index}"))
        .min_h(56.0)
        .px(space::S2)
        .py(space::S1)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .role("option")
        .label(item.title.clone())
        .a11y_selected(lit)
        .hover_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .on_hover(move |s: &mut State| s.shell.highlight = index)
        .on_press(move |s: &mut State, tx: &mut Tx| open(s, id.clone(), tx))
        .child(picture)
        .child(words);
    if lit {
        row = row.fill(t.line_2);
    }
    row
}
