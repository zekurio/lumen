//! Search in the header: the field, and the jump list under it with what the catalogue finds.
//! Up and Down move the highlight, Enter opens the highlighted result, Escape closes the list.

use crate::model::CatalogText;
use rune::{Align, Cx, El, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, row, text};

use super::bar;
use crate::app::requests::{self, List, Title};
use crate::app::{Route, State, keys::Act};
use crate::i18n::{tr, trf};
use crate::model::{Item, Kind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::font;
use crate::ui::kit::controls::TextField;
use crate::ui::kit::overlay::surface;
use crate::ui::kit::request;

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
/// The most titles to request it shows, and how many when the library has plenty.
const MAX_MISSING: usize = 6;
const FEW_MISSING: usize = 3;

/// Opens search and puts the caret in it: Ctrl K, and the search icon below 960 wide. On a
/// television search is a page.
pub(super) fn focus(s: &mut State, tx: &mut Tx) {
    s.menus.close();
    if s.tv_mode() {
        if s.route == Route::Search {
            crate::ui::screens::search::to_keys(s, tx);
        } else {
            bar::go(s, Route::Search);
        }
        return;
    }
    s.shell.search_open = true;
    s.shell.jump = !s.search.text.trim().is_empty();
    tx.focus(INPUT, true);
}

/// Something a search found.
#[derive(Clone)]
pub(crate) enum Hit<'a> {
    Item(&'a Item),
    /// Not in the library, but it can be requested.
    Missing(&'a Title),
    /// Leads to all of those.
    More(List),
}

impl Hit<'_> {
    fn route(&self) -> Route {
        match self {
            Hit::Item(item) => Route::Detail(item.id.clone()),
            Hit::Missing(title) => requests::open(title),
            Hit::More(list) => Route::RequestList(list.clone()),
        }
    }
}

/// What the library has for the text in the field: what the server found, and until it answers
/// what is already here.
pub(crate) fn matches(s: &State) -> Vec<&Item> {
    if s.client.is_some() && !s.online.searching {
        return s
            .online
            .results
            .iter()
            .filter_map(|id| s.catalog.item(id))
            .collect();
    }
    s.catalog.search(&s.search.text)
}

/// What the jump list shows: what the library has, then what it lacks.
fn results(s: &State) -> Vec<Hit<'_>> {
    let mut items = matches(s);
    items.truncate(MAX);
    let missing = if items.len() > MAX / 2 {
        FEW_MISSING
    } else {
        MAX_MISSING
    };
    let more = s.requests.found_more(missing).map(Hit::More);
    let missing = s.requests.found().iter().take(missing).map(Hit::Missing);
    let items = items.into_iter().map(Hit::Item);
    items.chain(missing).chain(more).collect()
}

/// Opens a result and leaves search.
fn open(s: &mut State, route: Route, tx: &mut Tx) {
    tx.blur();
    s.search.clear();
    bar::go(s, route);
}

/// Opens the highlighted result, or the first. Nothing when nothing matches.
fn open_highlighted(s: &mut State, tx: &mut Tx) {
    let found = results(s);
    let Some(route) = found
        .get(s.shell.highlight)
        .or_else(|| found.first())
        .map(|hit| hit.route())
    else {
        return;
    };
    open(s, route, tx);
}

/// Keys while the field has focus, before the editor sees them.
fn keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx, compact: bool) -> bool {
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
            s.shell.close_search(empty);
            if compact && empty {
                tx.focus_when_shown(bar::SEARCH_OPEN, true);
            }
            true
        }
        _ => false,
    }
}

/// The search field, in the night colours over artwork.
pub(super) fn field(s: &State, t: &Theme, clear: bool, cx: &Cx<State>) -> El {
    let compact = cx.window_width() < size::COMPACT_BELOW;
    let shortcut = s.connection.keys_label(Act::Search);
    let field = TextField::search(FIELD, &s.search, |s| &mut s.search)
        .shortcut(shortcut.as_deref())
        .on_art(clear)
        .width(bar::search_width(s, cx))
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
        .on_key_preview(move |s, ev, tx| keys(s, ev, tx, compact))
        .on_focus_within_change(|s: &mut State, on: bool, _: &mut Tx| {
            if !on {
                // The jump list's rows take no focus, so a press on one keeps the field
                // focused. Anything else that takes focus closes search.
                let empty = s.search.text.is_empty();
                s.shell.close_search(empty);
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
    if s.tv_mode() || !s.shell.jump || typed.is_empty() {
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
    if found.is_empty() && (s.online.searching || s.requests.searching()) {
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
                .children(found.iter().enumerate().flat_map(|(i, hit)| {
                    let first = !matches!(hit, Hit::Item(_))
                        && (i == 0 || matches!(found[i - 1], Hit::Item(_)));
                    let heading = first.then(|| missing_heading(t, i > 0));
                    let row = match hit {
                        Hit::Item(item) => result_row(s, t, item, i, i == highlight),
                        Hit::Missing(title) => missing_row(s, t, title, i, i == highlight),
                        Hit::More(_) => more_row(t, hit.route(), i, i == highlight),
                    };
                    heading.into_iter().chain([row])
                })),
        );
    }
    if s.requests.search_failed() {
        list = list.child(missing_failed(t));
    }
    Some(
        surface::pop(list, t)
            .anchored(FIELD, Side::Bottom, Align::End, 6.0)
            .anchored_round()
            .on_escape(|s: &mut State, _: &mut Tx| {
                let empty = s.search.text.is_empty();
                s.shell.close_search(empty);
            }),
    )
}

fn missing_heading(t: &Theme, after_items: bool) -> El {
    text(tr("search.missing"))
        .font(font::SMALL)
        .color(t.fg_3)
        .px(space::S2)
        .pt(if after_items { space::S3 } else { space::S2 })
        .pb(space::S1)
        .role("heading")
}

/// The library's results stand by themselves when the search beyond it fails.
fn missing_failed(t: &Theme) -> El {
    row()
        .key("header-jump-retry")
        .min_h(size::CONTROL)
        .px(space::S2)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .role("button")
        .hover_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .child(
            text(tr("search.missing_failed"))
                .font(font::SMALL)
                .color(t.fg_3)
                .wrap()
                .grow(1.)
                .shrink(),
        )
        .child(text(tr("common.try_again")).font(font::STRONG).color(t.fg))
        .on_press(|s: &mut State| requests::retry_search(s))
}

fn result_row(s: &State, t: &Theme, item: &Item, index: usize, lit: bool) -> El {
    let picture = s.poster(&item.poster).el(t, 32.0, 48.0);
    let facts = facts(s, item);
    let route = Route::Detail(item.id.clone());
    hit_row(t, (&item.title, facts), picture, None, route, index, lit)
}

/// A title the library lacks, and how a request for it stands.
fn missing_row(s: &State, t: &Theme, title: &Title, index: usize, lit: bool) -> El {
    use crate::ui::screens::requests::{poster, tone, year_and_kind};
    let picture = poster(s, &title.title, &title.poster).el(t, 32.0, 48.0);
    let facts = year_and_kind(title.year, title.media);
    let status = requests::progress_of(title)
        .filter(|p| p.standing != requests::Standing::Unavailable)
        .map(|p| request::status(t, tone(p.standing), p.short(), font::SMALL, t.fg_2));
    let words = (title.title.as_str(), facts);
    hit_row(t, words, picture, status, requests::open(title), index, lit)
}

fn hit_row(
    t: &Theme,
    (title, facts): (&str, String),
    picture: El,
    status: Option<El>,
    route: Route,
    index: usize,
    lit: bool,
) -> El {
    let picture = el()
        .size(32.0, 48.0)
        .clip_rounded(radius::R1)
        .child(picture)
        .a11y_hidden();
    let words = col()
        .gap(2.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(
            text(title.to_owned())
                .font(font::STRONG)
                .color(t.fg)
                .wrap()
                .w_full(),
        )
        .child(text(facts).font(font::SMALL).color(t.fg_3).truncate())
        .a11y_hidden();
    frame(t, title, route, index, lit)
        .child(picture)
        .child(words)
        .children(status)
}

/// The way to everything that can be requested, under the first few.
fn more_row(t: &Theme, route: Route, index: usize, lit: bool) -> El {
    let words = tr("tile.see_all");
    frame(t, words, route, index, lit)
        .min_h(size::CONTROL)
        .child(text(words).font(font::STRONG).color(t.fg).a11y_hidden())
}

fn frame(t: &Theme, label: &str, route: Route, index: usize, lit: bool) -> El {
    let mut row = row()
        .key(format!("{JUMP}-{index}"))
        .min_h(56.0)
        .px(space::S2)
        .py(space::S1)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .role("option")
        .label(label.to_owned())
        .a11y_selected(lit)
        .hover_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .on_hover(move |s: &mut State| s.shell.highlight = index)
        .on_press(move |s: &mut State, tx: &mut Tx| open(s, route.clone(), tx));
    if lit {
        row = row.fill(t.line_2);
    }
    row
}
