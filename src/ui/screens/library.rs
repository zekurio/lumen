//! One library as a grid or a list, with its filters and its sort order.
//!
//! Each library keeps its own query, layout and scroll position in [`Screen`], so opening an
//! item and coming back finds the grid as it was left, and the filters of one library never
//! show up in another.

mod grid;
mod jump;
mod toolbar;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::{Route, State};
use crate::model::{Id, Item, LibraryKind, LibraryQuery};
use crate::theme::Theme;
use crate::ui::shell::{self, Page};

/// The key of the viewport that scrolls the grid.
pub const SCROLL: &str = "library-scroll";

/// Below this window height the toolbar scrolls away with the grid, so a short window keeps
/// its rows of posters in view.
const SHORT_BELOW: f32 = 480.0;

/// What the page keeps between frames: one [`Kept`] per library it has shown.
#[derive(Default)]
pub struct Screen {
    libraries: HashMap<Id, Kept>,
    /// The library the page showed at its last poll, to tell when it is opened again.
    shown: Option<Id>,
}

/// What one library keeps while the window is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub query: LibraryQuery,
    /// The list layout instead of the grid.
    pub list: bool,
    /// Where the grid was scrolled when an item was opened from it.
    scroll: Option<f32>,
    /// Restore the same tile and keep its ring when opened with the keyboard.
    opened: Option<(Id, bool)>,
}

impl Kept {
    /// True when any filter is set.
    pub fn filtered(&self) -> bool {
        !self.query.filter.is_empty()
    }

    /// Clears every filter and keeps the sort.
    pub fn clear(&mut self) {
        self.query.filter = Default::default();
    }
}

impl Screen {
    /// What the library `id` keeps, or the defaults for one never opened.
    pub fn kept(&self, id: &str) -> Kept {
        self.libraries.get(id).cloned().unwrap_or_default()
    }

    pub fn kept_mut(&mut self, id: &str) -> &mut Kept {
        self.libraries.entry(id.to_owned()).or_default()
    }
}

/// The id of the open library.
fn here(s: &State) -> Option<&str> {
    match &s.route {
        Route::Library(id) => Some(id),
        _ => None,
    }
}

/// Changes what the open library keeps.
fn edit(s: &mut State, f: impl FnOnce(&mut Kept)) {
    if let Some(id) = here(s).map(str::to_owned) {
        f(s.screens.library.kept_mut(&id));
    }
}

/// What the grid of library `id` shows: its items under its query.
pub fn shown<'a>(s: &'a State, id: &str) -> Vec<&'a Item> {
    let kept = s.screens.library.libraries.get(id);
    let query = kept.map(|k| k.query.clone()).unwrap_or_default();
    s.catalog.library_items(id, &query)
}

/// The element key of the tile for item `id`.
pub fn tile_key(id: &str) -> String {
    format!("library-tile-{id}")
}

/// Remember the card the viewer came from, even when a series plays an episode.
pub(super) fn open(id: &str, destination: Route, tx: &mut Tx) {
    let id = id.to_owned();
    let by_keys = tx.by_keys();
    tx.read_scroll_offset(SCROLL, move |s: &mut State, pos, _tx: &mut Tx| {
        edit(s, |k| {
            k.scroll = pos.map(|p| p.offset[1]);
            k.opened = Some((id.clone(), by_keys));
        });
        // Poll runs only after a handler, so it may not see the page close. Say so here, and
        // the next poll on this page restores the grid.
        s.screens.library.shown = None;
        s.go(destination);
    });
}

/// The shape the tiles of a library take.
fn shape(kind: &LibraryKind) -> crate::ui::kit::tile::Shape {
    use crate::ui::kit::tile::Shape;
    match kind {
        LibraryKind::Audiobooks | LibraryKind::Podcasts => Shape::Square,
        LibraryKind::Mixed | LibraryKind::Other(_) => Shape::Still,
        _ => Shape::Poster,
    }
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let m = shell::margin(w);
    let id = here(s).unwrap_or_default();
    let Some(library) = s.catalog.library(id) else {
        return shell::page(s, t, cx, Page::new(grid::unknown(t, m)));
    };
    let kept = s.screens.library.kept(id);
    let items = shown(s, id);
    if items.is_empty()
        && (!kept.filtered()
            || s.catalog
                .library_items(id, &LibraryQuery::default())
                .is_empty())
    {
        let body = col()
            .w_full()
            .child(toolbar::heading(t, &library.name, m))
            .child(grid::empty_library(t, library, m));
        return shell::page(s, t, cx, Page::new(body));
    }

    let count = if kept.filtered() {
        items.len() as u32
    } else {
        library.total_count.max(items.len() as u32)
    };
    let bar = toolbar::bar(s, t, library, &kept, count, cx);
    // Sorted by title, the letters run down the right edge and the tiles leave them room.
    let jump = !items.is_empty() && jump::shows(&kept, h);
    let end = if jump { jump::GUTTER } else { m };
    let content = if items.is_empty() {
        grid::no_match(t, s, id, &kept, m)
    } else if kept.list {
        grid::list(t, &items, m, end)
    } else {
        grid::grid(t, &items, shape(&library.kind), w, m, end)
    };

    let short = h < SHORT_BELOW;
    let mut scroller = col()
        .key(SCROLL)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_margin(16.0);
    let mut body = col().key("library-page").w_full().h_full().min_h(0.0);
    if short {
        scroller = scroller.child(bar);
    } else {
        body = body.child(bar);
    }
    let mut area = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(scroller.child(content));
    if jump {
        area = area.child(jump::bar(t, &items, w));
    }
    let body = body.child(area);
    let menus = toolbar::menus(s, t, &kept);
    shell::page(s, t, cx, Page::new(body).own_scroll().overlays(menus))
}

/// Keys no focused control took while this page is open. True when the key was used. With
/// nothing focused, an arrow key puts focus on the first tile, and Down does the same from the
/// bar above the grid.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if key.mods.cmd || key.mods.alt || key.mods.ctrl || key.mods.shift {
        return false;
    }
    if matches!(&key.key, Key::Text(letter) if letter == "p")
        && let Some(id) = tx.focused().and_then(|k| k.strip_prefix("library-tile-"))
        && let Some(target) = s.catalog.item(id).and_then(|item| s.catalog.play_id(item))
    {
        let id = id.to_owned();
        open(&id, Route::Player(target), tx);
        return true;
    }
    let into_grid = match tx.focused() {
        None => matches!(key.key, Key::Down | Key::Right | Key::Up | Key::Left),
        Some(k) => key.key == Key::Down && !k.starts_with("library-tile-"),
    };
    if !into_grid {
        return false;
    }
    let Some(id) = here(s) else { return false };
    let Some(first) = shown(s, id).first().map(|i| tile_key(&i.id)) else {
        return false;
    };
    tx.scroll_into_view(first.clone());
    tx.focus_when_shown(first, true);
    true
}

/// The page's turn between frames. True when it changed something. When a library opens
/// again, its grid goes back to where it was left and the tile that was opened takes focus.
pub fn poll(s: &mut State, _now: f64, tx: &mut Tx) -> bool {
    let now = here(s).map(str::to_owned);
    if now == s.screens.library.shown {
        return false;
    }
    s.screens.library.shown = now.clone();
    let Some(id) = now else { return true };
    let kept = s.screens.library.kept_mut(&id);
    if let Some(y) = kept.scroll.take() {
        tx.scroll_to_y(SCROLL, y);
    }
    if let Some((item, by_keys)) = kept.opened.take() {
        tx.focus_when_shown(tile_key(&item), by_keys);
    }
    true
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("library", |s| {
        *s = State::demo();
        s.route = Route::Library(crate::model::fixtures::MOVIES.into());
    }),
    ("library-series", |s| {
        *s = State::demo();
        s.route = Route::Library(crate::model::fixtures::SERIES.into());
    }),
    ("library-videos", |s| {
        *s = State::demo();
        s.route = Route::Library(crate::model::fixtures::HOME_VIDEOS.into());
    }),
    ("library-empty", |s| {
        // A library the server lists but that holds nothing yet.
        *s = State::demo();
        let id = crate::model::fixtures::HOME_VIDEOS;
        let library = s.catalog.library(id).cloned().into_iter().collect();
        let profiles = s.catalog.profiles().to_vec();
        s.catalog = crate::model::Catalog::new(library, Vec::new(), Vec::new(), profiles);
        s.route = Route::Library(id.into());
    }),
    ("library-filtered", |s| {
        *s = State::demo();
        let id = crate::model::fixtures::MOVIES;
        s.route = Route::Library(id.into());
        let genre = s.catalog.genres(id).first().map(|g| (*g).to_owned());
        let kept = s.screens.library.kept_mut(id);
        kept.query.filter.unwatched = true;
        kept.query.filter.genre = genre;
    }),
    ("library-sort", |s| {
        *s = State::demo();
        let id = crate::model::fixtures::MOVIES;
        s.route = Route::Library(id.into());
        let kept = s.screens.library.kept(id);
        s.menus.show(toolbar::SORT, &toolbar::sort_entries(&kept));
    }),
    ("library-none", |s| {
        *s = State::demo();
        let id = crate::model::fixtures::MOVIES;
        s.route = Route::Library(id.into());
        let kept = s.screens.library.kept_mut(id);
        kept.query.filter.uhd = true;
        kept.query.filter.years = Some((1900, 1909));
    }),
    ("library-by-title", |s| {
        *s = State::demo();
        let id = crate::model::fixtures::MOVIES;
        s.route = Route::Library(id.into());
        let kept = s.screens.library.kept_mut(id);
        kept.query.sort = crate::model::SortBy::Title;
        kept.query.order = crate::model::SortOrder::Ascending;
    }),
    ("library-list", |s| {
        *s = State::demo();
        let id = crate::model::fixtures::MOVIES;
        s.route = Route::Library(id.into());
        s.screens.library.kept_mut(id).list = true;
    }),
    ("library-unknown", |s| {
        *s = State::demo();
        s.route = Route::Library("lib-gone".into());
    }),
];
