//! The library's content: the grid of tiles, the list, and the messages for a library with
//! nothing to show.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use rune::{El, Key, KeyEvent, Tx, VirtualFill, col, el, memo, text};

use super::toolbar::filter_names;
use super::{Kept, SCROLL, edit, open, tile_key};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::{Id, Item, Kind, format};
use crate::theme::{Theme, tok::space};
use crate::ui::font;
use crate::ui::kit::Button;
use crate::ui::kit::tile::{
    COL_GAP, Lead, ListRow, Mark, POSTER_W, ROW_GAP, Shape, Tile, columns, play_button, settled,
    virtual_grid,
};

/// The space between the bar and the first row, and under the last.
const TOP: f32 = 4.0;
const BOTTOM: f32 = space::S6;

/// The narrowest a tile of `shape` gets before a column drops.
fn min_width(shape: Shape) -> f32 {
    match shape {
        Shape::Poster => POSTER_W,
        Shape::Still => 216.0,
        Shape::Square => 160.0,
    }
}

/// What the tile of an item says about having been seen.
fn mark(item: &Item) -> Option<Mark> {
    if item.kind == Kind::Series {
        return match item.user.unplayed_count {
            Some(n) if n > 0 => Some(Mark::Unplayed(n)),
            _ if item.is_played() => Some(Mark::Watched),
            _ => None,
        };
    }
    item.is_played().then_some(Mark::Watched)
}

/// Only advertise playback when the server or the loaded catalogue
/// identifies a playable item. The rest of the poster still opens Details.
fn quick_play(s: &State, t: &Theme, item: &Item) -> Option<El> {
    let target = s.catalog.play_id(item)?;
    let id = item.id.clone();
    Some(
        play_button(t, true)
            .key(format!("{}-play", tile_key(&id)))
            .help(format!("{} (P)", item.play_label()))
            .on_press(move |_: &mut State, tx: &mut Tx| {
                open(&id, Route::Player(target.clone()), tx)
            })
            .focusable(false),
    )
}

/// The toolbar can show the focused title's shortcuts without keeping
/// another copy of the selection in app state.
fn selectable(card: El, item: &Item, playable: bool) -> El {
    let id = item.id.clone();
    let card = if playable {
        card.description(tr("Press P to play."))
    } else {
        card
    };
    card.key(tile_key(&id))
        .shortcut_hint("Enter")
        .key_context_kv("LibraryTitle", if playable { "play" } else { "details" })
        .on_press(move |_: &mut State, tx: &mut Tx| open(&id, Route::Detail(id.clone()), tx))
}

/// Hash of the fields a library tile displays, so unchanged tiles skip rebuilding across
/// scroll remounts, focus changes, and menu opens.
fn tile_version(item: &Item, theme_fp: u64, w: f32, shape: Shape) -> u64 {
    let mut h = DefaultHasher::new();
    theme_fp.hash(&mut h);
    w.to_bits().hash(&mut h);
    (shape as u8).hash(&mut h);
    item.id.hash(&mut h);
    item.title.hash(&mut h);
    item.year.hash(&mut h);
    item.play_content_id.hash(&mut h);
    item.runtime_seconds.hash(&mut h);
    item.card_quality.hash(&mut h);
    item.user.played.hash(&mut h);
    item.user.position_seconds.hash(&mut h);
    item.user.unplayed_count.hash(&mut h);
    item.poster.remote.is_some().hash(&mut h);
    item.still.is_some().hash(&mut h);
    item.versions.len().hash(&mut h);
    h.finish()
}

/// Hash of the fields a library list row displays.
fn row_version(item: &Item, theme_fp: u64) -> u64 {
    let mut h = DefaultHasher::new();
    theme_fp.hash(&mut h);
    item.id.hash(&mut h);
    item.title.hash(&mut h);
    item.year.hash(&mut h);
    item.overview.hash(&mut h);
    item.play_content_id.hash(&mut h);
    item.runtime_seconds.hash(&mut h);
    item.user.played.hash(&mut h);
    item.user.position_seconds.hash(&mut h);
    item.user.unplayed_count.hash(&mut h);
    item.poster.remote.is_some().hash(&mut h);
    item.versions.len().hash(&mut h);
    h.finish()
}

/// The tile for item `id`, `w` points wide.
fn tile(s: &State, t: &Theme, theme_fp: u64, id: &str, shape: Shape, w: f32) -> El {
    let Some(item) = s.catalog.item(id) else {
        return el().size(w, shape.height(w));
    };
    let ver = tile_version(item, theme_fp, w, shape);
    memo(tile_key(id), ver, || {
        let picture = match shape {
            Shape::Still => item.still.clone().unwrap_or_else(|| item.backdrop.clone()),
            _ => item.poster.clone(),
        };
        let tile = Tile::new(shape, picture, &item.title)
            .width(w)
            .meta(item.year.map(|y| y.to_string()))
            .progress(item.progress())
            .mark(mark(item));
        crate::ui::screens::cards::build(tile, &s.catalog, item, &tile_key(id), t)
    })
}

/// Moves focus between tiles with the arrow keys, `cols` to a row, and scrolls the tile it
/// lands on into view.
fn arrows(ids: &[Id], cols: usize, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl || ev.mods.shift || ev.mods.logo {
        return false;
    }
    let n = ids.len();
    let Some(i) = tx
        .focused()
        .and_then(|k| k.strip_prefix("library-tile-"))
        .and_then(|id| ids.iter().position(|x| x == id))
    else {
        return false;
    };
    let j = match ev.key {
        Key::Left if i > 0 => i - 1,
        Key::Right if i + 1 < n => i + 1,
        Key::Up if i >= cols => i - cols,
        Key::Down if i + cols < n => i + cols,
        // A short last row: Down from the row above it lands on its last tile.
        Key::Down if i / cols < (n - 1) / cols => n - 1,
        Key::Home => 0,
        Key::End => n - 1,
        // At an edge the key is used up, so focus does not leave the grid sideways.
        Key::Left | Key::Right | Key::Down => return true,
        _ => return false,
    };
    let key = tile_key(&ids[j]);
    tx.scroll_into_view(key.clone());
    tx.focus_when_shown(key, true);
    true
}

/// The keys of the shown items, for the virtual grid's and the list's version.
fn version(ids_hash: u64, extra: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    ids_hash.hash(&mut h);
    extra.hash(&mut h);
    h.finish()
}

/// The grid of tiles for a window `w` points wide, with margin `m` on the left and `end` on
/// the right. Only the rows in view are built, so a library of thousands costs what a
/// screenful does.
pub fn grid(
    t: &Theme,
    ids: Rc<Vec<Id>>,
    ids_hash: u64,
    shape: Shape,
    w: f32,
    m: f32,
    end: f32,
) -> El {
    let width = (w - m - end).max(1.0);
    let cols = columns(width, min_width(shape));
    let tile_w = cols.tile.floor();
    let t = *t;
    let theme_fp = t.fingerprint();
    let (keys, built, nav) = (Rc::clone(&ids), Rc::clone(&ids), Rc::clone(&ids));
    let n = cols.count;
    let grid = virtual_grid(
        shape,
        tile_w,
        ids.len(),
        move |_: &State, i| Cow::Owned(keys.get(i).map_or_else(String::new, |id| tile_key(id))),
        move |s: &State, i| match built.get(i) {
            Some(id) => tile(s, &t, theme_fp, id, shape, tile_w),
            None => el(),
        },
    )
    .key("library-grid")
    .label(tr("Library"))
    .gaps(ROW_GAP, COL_GAP)
    .virtual_grid_cols(n)
    .virtual_overscan(1.0, 0.5)
    .virtual_fill(VirtualFill::Budgeted)
    .virtual_rows_version(version(ids_hash, (n, tile_w.to_bits())))
    .on_key(move |_s: &mut State, ev: &KeyEvent, tx: &mut Tx| arrows(&nav, n, ev, tx));
    col()
        .w_full()
        .pl(m)
        .pr(end)
        .pt(TOP)
        .pb(BOTTOM)
        .child(grid)
        // Rune repaints a page on every scrolled frame from the moment a grid drops a row,
        // until some growing list on the page has settled. A grid isn't one, so this is.
        .child(col().growth(settled()).child(el().h(0.0)))
}

/// One row of the list layout.
fn list_row(s: &State, t: &Theme, theme_fp: u64, id: &str) -> El {
    let Some(item) = s.catalog.item(id) else {
        return el().h(1.0);
    };
    let ver = row_version(item, theme_fp);
    memo(tile_key(id), ver, || {
        let meta: Vec<String> = item
            .year
            .map(|y| y.to_string())
            .into_iter()
            .chain(item.duration_seconds().map(format::runtime))
            .collect();
        let lead = Lead::Poster(item.poster.clone());
        let mut row = ListRow::new(&item.title)
            .lead(lead)
            .meta((!meta.is_empty()).then(|| meta.join(", ")))
            .synopsis(item.overview.clone())
            .progress(item.progress())
            .mark(mark(item));
        let play = quick_play(s, t, item);
        let playable = play.is_some();
        if let Some(play) = play {
            row = row.poster_play(play);
        }
        selectable(row.build(t), item, playable)
    })
}

/// The list layout: one row per item, title and synopsis beside a small poster. `m` is the
/// margin on the left and `end` the one on the right.
pub fn list(t: &Theme, ids: Rc<Vec<Id>>, ids_hash: u64, m: f32, end: f32) -> El {
    let t = *t;
    let theme_fp = t.fingerprint();
    let (keys, built, nav) = (Rc::clone(&ids), Rc::clone(&ids), Rc::clone(&ids));
    let rows = col()
        .key("library-list")
        .growth(settled())
        .w_full()
        .gap(space::S1)
        .role("list")
        .label(tr("Library"))
        .virtual_rows(
            ids.len(),
            120.0,
            move |_: &State, i| Cow::Owned(keys.get(i).map_or_else(String::new, |id| tile_key(id))),
            move |s: &State, i| match built.get(i) {
                Some(id) => list_row(s, &t, theme_fp, id),
                None => el(),
            },
        )
        .virtual_overscan(1.0, 0.5)
        .virtual_fill(VirtualFill::Budgeted)
        .virtual_rows_version(version(ids_hash, "list"))
        .on_key(move |_s: &mut State, ev: &KeyEvent, tx: &mut Tx| arrows(&nav, 1, ev, tx));
    col()
        .w_full()
        .pl((m - space::S3).max(0.0))
        .pr((end - space::S3).max(0.0))
        .pt(TOP)
        .pb(BOTTOM)
        .child(rows)
}

/// A plain message in the page: a heading, a line under it and an optional button.
fn message(t: &Theme, key: &str, heading: String, body: String, action: Option<El>) -> El {
    let mut block = col()
        .key(key.to_owned())
        .max_w(440.0)
        .gap(space::S2)
        .items_center()
        .child(
            text(heading)
                .font(font::HEAD_M)
                .color(t.fg)
                .wrap()
                .align(rune::Align::Center)
                .role("heading"),
        )
        .child(
            text(body)
                .font(font::BODY)
                .color(t.fg_2)
                .wrap()
                .align(rune::Align::Center),
        );
    if let Some(action) = action {
        block = block.child(action.mt(space::S3));
    }
    col()
        .w_full()
        .items_center()
        .pt(space::S7)
        .pb(space::S7)
        .child(block)
}

/// Joins names as prose: "A", "A and B", "A, B and C".
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => trf!("{first} and {last}", first = rest.join(", "), last),
    }
}

/// The filters leave nothing: name them and offer to clear them.
pub fn no_match(t: &Theme, s: &State, id: &str, kept: &Kept, m: f32) -> El {
    let name = s
        .catalog
        .library(id)
        .map_or_else(String::new, |l| l.name.clone());
    let names = filter_names(kept);
    let clear = Button::new(tr("Clear filters"))
        .icon(&crate::ui::icons::X)
        .build(t)
        .key("library-clear")
        .on_press(|s: &mut State, tx: &mut Tx| {
            edit(s, Kept::clear);
            tx.scroll_to_y(SCROLL, 0.0);
        });
    message(
        t,
        "library-none",
        trf!(
            "Nothing in {library} matches {filters}",
            library = name,
            filters = and_list(&names),
        ),
        tr("Clear the filters to see everything, or change one of them in the bar above.")
            .to_owned(),
        Some(clear),
    )
    .px(m)
}

/// A library that holds nothing yet.
pub fn empty_library(t: &Theme, library: &crate::model::Library, m: f32) -> El {
    let help = match library.id.as_str() {
        crate::backend::WATCHLIST => tr("Choose Watchlist on a film or series to save it here."),
        crate::backend::FAVOURITES => tr("Use the heart on a film or series to add it here."),
        _ => tr("Add files to this library on the server, then scan it to see them here."),
    };
    message(
        t,
        "library-empty",
        trf!("{library} is empty", library = library.name),
        help.to_owned(),
        None,
    )
    .px(m)
}

/// The route names a library the server does not have.
pub fn unknown(t: &Theme, m: f32) -> El {
    let home = Button::new(tr("Go to Home"))
        .build(t)
        .key("library-home")
        .on_press(|s: &mut State| s.go(Route::Home));
    message(
        t,
        "library-unknown",
        tr("This library is not on the server").to_owned(),
        tr("It may have been removed or renamed. Pick a library from the bar at the top, or go back to Home.")
            .to_owned(),
        Some(home),
    )
    .px(m)
}
