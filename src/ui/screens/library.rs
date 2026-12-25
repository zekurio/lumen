//! One library as a grid or a list, with its filters and its sort order.
//!
//! Each library keeps its own query, layout and scroll position in [`Screen`], so opening an
//! item and coming back finds the grid as it was left, and the filters of one library never
//! show up in another.
//!
//! The header leads to all films and all series, whichever library holds them. Where several
//! do, a filter narrows the page to one. That is a list of its own from the server, as is what has
//! audio or subtitles in some language, so the page keeps the list it has until the new one is
//! there.

mod filters;
mod grid;
mod jump;
mod toolbar;
mod tv;

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col};

pub use tv::{enter, resume};

use crate::app::{Route, State, keys::Act, online};
use crate::model::{
    Filter, Id, LibraryKind, LibraryQuery, LibraryText, MOVIES, SHOWS, SortBy, Span, jump_letter,
};
use crate::theme::Theme;
use crate::ui::shell::{self, Page};

/// The key of the viewport that scrolls the grid.
pub const SCROLL: &str = "library-scroll";

/// Below this window height the toolbar scrolls away with the grid, so a short window keeps
/// its rows of posters in view.
const SHORT_BELOW: f32 = 480.0;

/// Cached sorted/filtered ids and jump-bar index for one library query.
#[derive(Clone)]
pub(super) struct QueryCache {
    catalog_seq: u64,
    library_id: Id,
    query: LibraryQuery,
    pub ids: Rc<Vec<Id>>,
    pub ids_hash: u64,
    /// First item id for each jump letter (`#`, `A`..=`Z`), computed in a single pass.
    pub jump_targets: Rc<[Option<Id>; 27]>,
}

/// What the page keeps between frames: one [`Kept`] per library it has shown.
#[derive(Default)]
pub struct Screen {
    libraries: HashMap<Id, Kept>,
    /// The library the page showed at its last poll, to tell when it is opened again.
    shown: Option<Id>,
    cache: RefCell<Option<QueryCache>>,
    remote: tv::Remote,
}

/// What one library keeps while the window is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub query: LibraryQuery,
    /// The only library to show, on a page that spans several.
    pub library: Option<Id>,
    /// The list that was on screen when the server was asked for another.
    before: Option<Id>,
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
        self.library.is_some() || !self.query.filter.is_empty()
    }

    /// Clears every filter and keeps the sort.
    pub fn clear(&mut self) {
        self.query.filter = Default::default();
        self.library = None;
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

    pub(super) fn query_cache(&self, s: &State, id: &str, query: &LibraryQuery) -> QueryCache {
        let seq = s.catalog.change_seq();
        if let Some(cached) = self.cache.borrow().as_ref()
            && cached.catalog_seq == seq
            && cached.library_id == id
            && cached.query == *query
        {
            return cached.clone();
        }
        let items = s.catalog.library_items(id, query);
        let mut ids = Vec::with_capacity(items.len());
        let mut h = DefaultHasher::new();
        let mut jump_targets: [Option<Id>; 27] = std::array::from_fn(|_| None);
        let need_jump = query.sort == SortBy::Title;
        for item in &items {
            item.id.hash(&mut h);
            if need_jump {
                let letter = jump_letter(&item.sort_title);
                let idx = if letter == '#' {
                    0
                } else {
                    1 + (letter as u8 - b'A') as usize
                };
                if idx < 27 && jump_targets[idx].is_none() {
                    jump_targets[idx] = Some(item.id.clone());
                }
            }
            ids.push(item.id.clone());
        }
        let built = QueryCache {
            catalog_seq: seq,
            library_id: id.to_owned(),
            query: query.clone(),
            ids: Rc::new(ids),
            ids_hash: h.finish(),
            jump_targets: Rc::new(jump_targets),
        };
        *self.cache.borrow_mut() = Some(built.clone());
        built
    }
}

/// The id of the open library.
fn here(s: &State) -> Option<&str> {
    match &s.route {
        Route::Library(id) => Some(id),
        _ => None,
    }
}

/// The list the open page asks the server for: the library, or the part of it its filters pick.
pub(crate) fn source(s: &State) -> Option<Id> {
    let id = here(s)?;
    // A television has a page for each library instead.
    let kept = s.screens.library.libraries.get(id);
    let picked = kept
        .and_then(|kept| kept.library.as_deref())
        .filter(|_| !s.tv_mode())
        .map(|library| Span::part(id, library))
        .filter(|part| s.catalog.library(part).is_some());
    let list = picked.as_deref().unwrap_or(id);
    Some(kept.map_or_else(|| list.to_owned(), |kept| kept.query.filter.list(list)))
}

/// The list on screen, which is the one before while the open page waits for [`source`].
pub(crate) fn shown(s: &State) -> Option<Id> {
    let source = source(s)?;
    if online::has_library(s, &source) {
        return Some(source);
    }
    let kept = s.screens.library.libraries.get(here(s)?);
    let before = kept.and_then(|kept| kept.before.clone());
    Some(
        before
            .filter(|id| online::has_library(s, id))
            .unwrap_or(source),
    )
}

/// Changes a filter the server has to answer. What is on screen stays until it has.
pub(crate) fn relist(s: &mut State, f: impl FnOnce(&mut Kept)) {
    let before = shown(s);
    edit(s, |kept| {
        kept.before = before;
        f(kept);
    });
}

/// Shows only `library` on the open page, or everything.
pub(crate) fn pick_library(s: &mut State, library: Option<Id>) {
    relist(s, |kept| kept.library = library);
}

/// Goes back to the list on screen when the one the filter picked could not be read. False when
/// `failed` is not that one.
pub(crate) fn fall_back(s: &mut State, failed: &str) -> bool {
    if source(s).as_deref() != Some(failed) {
        return false;
    }
    let Some(shown) = shown(s).filter(|id| id != failed) else {
        return false;
    };
    let (list, audio, subtitles) = Filter::split_list(&shown);
    let library = Span::parse(list).and_then(|span| span.library);
    edit(s, |kept| {
        kept.library = library.map(str::to_owned);
        kept.query.filter.audio = audio.map(str::to_owned);
        kept.query.filter.subtitles = subtitles.map(str::to_owned);
    });
    true
}

/// The page for the server's library `id`: all films or all series, narrowed to it. A library
/// that holds something else, or a bit of both, has a page of its own.
pub(crate) fn route(s: &mut State, id: &str) -> Route {
    let list = match s.catalog.library(id).map(|lib| &lib.kind) {
        _ if s.tv_mode() || id.starts_with("lumen:") => None,
        Some(LibraryKind::Movies) => Some(MOVIES),
        Some(LibraryKind::Series) => Some(SHOWS),
        _ => None,
    };
    let Some(list) = list else {
        return Route::Library(id.to_owned());
    };
    s.screens.library.kept_mut(list).library = s
        .catalog
        .library(&Span::part(list, id))
        .is_some()
        .then(|| id.to_owned());
    Route::Library(list.to_owned())
}

/// Changes what the open library keeps.
fn edit(s: &mut State, f: impl FnOnce(&mut Kept)) {
    if let Some(id) = here(s).map(str::to_owned) {
        f(s.screens.library.kept_mut(&id));
    }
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
    let w = shell::content_width(s, cx);
    let h = cx.window_height();
    let m = t.margin(w);
    let id = here(s).unwrap_or_default();
    let Some(library) = s.catalog.library(id) else {
        return shell::page(s, t, cx, Page::new(grid::unknown(t, m)));
    };
    let kept = s.screens.library.kept(id);
    let source = shown(s).unwrap_or_default();
    let cached = s.screens.library.query_cache(s, &source, &kept.query);
    if t.tv {
        return tv::view(s, t, cx, library, &kept, &cached);
    }
    let item_count = cached.ids.len();
    let filter = &kept.query.filter;
    let narrowed = kept.library.is_some() || filter.audio.is_some() || filter.subtitles.is_some();
    if item_count == 0 && !narrowed && (!kept.filtered() || !s.catalog.has_library_items(&source)) {
        let body = col()
            .w_full()
            .child(toolbar::heading(t, library.label(), m))
            .child(grid::empty_library(t, library, None, m));
        return shell::page(s, t, cx, Page::new(body));
    }

    let count = if kept.query.filter.is_empty() {
        let total = s.catalog.library(&source).map_or(0, |lib| lib.total_count);
        total.max(item_count as u32)
    } else {
        item_count as u32
    };
    let bar = toolbar::bar(s, t, library, &kept, count, cx);
    // Sorted by title, the letters run down the right edge and the tiles leave them room.
    let jump = item_count > 0 && jump::shows(&kept, h);
    let end = if jump { jump::GUTTER } else { m };
    let content = if item_count == 0 {
        grid::no_match(t, s, id, &kept, m)
    } else if kept.list {
        grid::list(t, Rc::clone(&cached.ids), cached.ids_hash, m, end)
    } else {
        grid::grid(
            t,
            Rc::clone(&cached.ids),
            cached.ids_hash,
            shape(&library.kind),
            w,
            m,
            end,
        )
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
        area = area.child(jump::bar(t, &cached.jump_targets, cached.ids_hash, w));
    }
    let body = body.child(area);
    let menus = toolbar::menus(s, t, library, &kept);
    shell::page(s, t, cx, Page::new(body).own_scroll().overlays(menus))
}

/// Keys no focused control took while this page is open. True when the key was used. With
/// nothing focused, an arrow key puts focus on the first tile, and Down does the same from the
/// bar above the grid.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    // Home can know some of the titles before the page is there.
    if crate::app::online::page_state(s).is_some() {
        return false;
    }
    if s.connection.pressed(Act::PlayTitle, key, tx)
        && let Some(id) = tx.focused().and_then(|k| k.strip_prefix("library-tile-"))
        && let Some(target) = s.catalog.item(id).and_then(|item| s.catalog.play_id(item))
    {
        let id = id.to_owned();
        open(&id, Route::Player(target), tx);
        return true;
    }
    if key.mods.cmd || key.mods.alt || key.mods.ctrl || key.mods.shift || key.mods.logo {
        return false;
    }
    let into_grid = match tx.focused() {
        None => matches!(key.key, Key::Down | Key::Right | Key::Up | Key::Left),
        Some(k) => key.key == Key::Down && !k.starts_with("library-tile-"),
    };
    if !into_grid {
        return false;
    }
    let (Some(id), Some(source)) = (here(s), shown(s)) else {
        return false;
    };
    let query = s.screens.library.kept(id).query;
    let cached = s.screens.library.query_cache(s, &source, &query);
    let Some(first) = cached.ids.first().map(|id| tile_key(id)) else {
        return false;
    };
    tx.scroll_into_view(first.clone());
    tx.focus_when_shown(first, true);
    true
}

/// The page's turn between frames. True when it changed something. When a library opens
/// again, its grid goes back to where it was left and the tile that was opened takes focus.
pub fn poll(s: &mut State, _now: f64, tx: &mut Tx) -> bool {
    // There the page itself says when it opens, see `enter`.
    if s.tv_mode() {
        return tv::settle(s, tx);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{self, Session};
    use crate::model::{Catalog, Item, Kind, Library};
    use crate::ui;
    use rune::{Env, Runtime};

    fn library(id: &str, kind: LibraryKind) -> Library {
        Library {
            id: id.into(),
            name: id.into(),
            kind,
            sort_order: 0,
            total_count: 0,
        }
    }

    fn desk() -> Runtime<State> {
        let libraries = vec![
            library("films", LibraryKind::Movies),
            library("shows", LibraryKind::Series),
            library("anime", LibraryKind::Mixed),
            library("audio", LibraryKind::Audiobooks),
        ];
        let mut items = vec![
            Item::new("a", Kind::Movie, "films", "A"),
            Item::new("b", Kind::Movie, "anime", "B"),
            Item::new("c", Kind::Series, "anime", "C"),
        ];
        for item in &mut items {
            item.year = Some(1999);
            item.genres = vec!["Drama".into()];
        }
        let s = State {
            session: Session::SignedIn,
            catalog: Catalog::new(libraries, items, vec![], vec![]),
            route: Route::Home,
            ..State::default()
        };
        let mut rt = Runtime::new(s, ui::view, (1400., 900.), Env::default());
        rt.poll = Some(app::poll);
        for &face in ui::font::FILES {
            rt.add_font(face);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..5 {
            rt.frame(0.1);
        }
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        assert!(rt.find(key).is_some(), "{key} is not there");
        rt.click(key);
        settle(rt);
    }

    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.into());
        settle(rt);
    }

    fn tiles(rt: &Runtime<State>) -> Vec<&'static str> {
        let there = |id: &&str| rt.find(&tile_key(id)).is_some();
        ["a", "b", "c"].into_iter().filter(there).collect()
    }

    /// One place for films and one for series, whatever the libraries are called.
    #[test]
    fn the_header_leads_to_films_and_series_and_not_to_their_libraries() {
        let mut rt = desk();
        let place = |id: &str| format!("header-place-{id}");
        for id in [MOVIES, SHOWS, "audio"] {
            assert!(rt.find(&place(id)).is_some(), "{id}");
        }
        for id in ["films", "shows", "anime"] {
            assert!(rt.find(&place(id)).is_none(), "{id}");
        }
        click(&mut rt, &place(MOVIES));
        assert_eq!(tiles(&rt), ["a", "b"]);
        click(&mut rt, &place(SHOWS));
        assert_eq!(tiles(&rt), ["c"]);
    }

    #[test]
    fn the_library_filter_narrows_the_page_and_clears_with_the_others() {
        let mut rt = desk();
        rt.update(|s, _| s.go(Route::Library(MOVIES.into())));
        settle(&mut rt);
        click(&mut rt, "library-filters-trigger");
        click(&mut rt, "library-source-trigger");
        click(&mut rt, "library-source-item-l:anime");
        assert_eq!(tiles(&rt), ["b"]);
        // Nothing there matches, and the way out is still there.
        click(&mut rt, "library-4k");
        assert!(tiles(&rt).is_empty());
        press(&mut rt, Key::Escape);
        click(&mut rt, "library-clear");
        assert_eq!(tiles(&rt), ["a", "b"]);
    }

    /// The panel stays open for the next filter, and what is set can be taken off in the bar.
    #[test]
    fn filters_are_set_in_the_panel_and_taken_off_in_the_bar() {
        let mut rt = desk();
        rt.update(|s, _| s.go(Route::Library(MOVIES.into())));
        settle(&mut rt);
        let focus = |rt: &Runtime<State>| {
            let focused = rt.elements().into_iter().find(|e| e.focused);
            focused.and_then(|e| e.key).unwrap_or_default()
        };
        let button = "library-filters-trigger";
        rt.update(move |_, tx| tx.focus(button, true));
        settle(&mut rt);
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "library-unwatched");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "library-genre-trigger");
        // There and back without a choice, and then with one.
        for (keys, set) in [
            (vec![Key::Enter, Key::Escape], false),
            (vec![Key::Enter, Key::Left], false),
            (vec![Key::Enter, Key::Up, Key::Enter], false),
            (vec![Key::Enter, Key::Down, Key::Enter], true),
        ] {
            for key in keys {
                press(&mut rt, key);
            }
            assert_eq!(focus(&rt), "library-genre-trigger");
            assert_eq!(rt.find("library-genre-pill").is_some(), set);
        }
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), button);
        assert!(rt.find("library-genre-trigger").is_none());
        rt.update(|_, tx| tx.focus("library-genre-pill", true));
        settle(&mut rt);
        press(&mut rt, Key::Enter);
        assert!(rt.find("library-genre-pill").is_none());
        assert_eq!(focus(&rt), button);
        assert_eq!(rt.state.screens.library.kept(MOVIES), Kept::default());
    }

    /// The scores are a slider in the panel. The arrows along it change a value, and the others
    /// go on to the next line.
    #[test]
    fn a_range_of_scores_is_set_in_the_panel() {
        let mut rt = desk();
        rt.update(|s, _| s.go(Route::Library(MOVIES.into())));
        settle(&mut rt);
        let focus = |rt: &Runtime<State>| {
            let focused = rt.elements().into_iter().find(|e| e.focused);
            focused.and_then(|e| e.key).unwrap_or_default()
        };
        let score = |rt: &Runtime<State>| {
            let kept = rt.state.screens.library.kept(MOVIES);
            kept.query.filter.score
        };
        click(&mut rt, "library-filters-trigger");
        rt.update(|_, tx| tx.focus("library-score-low", true));
        settle(&mut rt);
        press(&mut rt, Key::Right);
        assert_eq!(score(&rt), Some((5, 100)));
        // Nothing here has a score.
        assert!(tiles(&rt).is_empty());
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "library-year-trigger");
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("library-score-"));
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "library-source-trigger");
        assert_eq!(score(&rt), Some((5, 100)));
        rt.update(|_, tx| tx.focus("library-score-high", true));
        settle(&mut rt);
        press(&mut rt, Key::Left);
        assert_eq!(score(&rt), Some((5, 95)));
        // Both ends back where they were is no filter.
        press(&mut rt, Key::End);
        rt.update(|_, tx| tx.focus("library-score-low", true));
        settle(&mut rt);
        press(&mut rt, Key::Home);
        assert_eq!(score(&rt), None);
        assert_eq!(tiles(&rt), ["a", "b"]);
        // The pointer drags a thumb, and the other one stays.
        let rail = ui::tv::tests::place(&rt, "library-score");
        let y = rail[1] + rail[3] / 2.;
        rt.pointer_down(rail[0] + 8., y);
        rt.pointer_move(rail[0] + rail[2] * 0.7, y);
        rt.pointer_up(rail[0] + rail[2] * 0.7, y);
        settle(&mut rt);
        assert_eq!(score(&rt), Some((70, 100)));
    }

    /// Rune fades whatever goes away unless the window says otherwise.
    #[test]
    fn what_goes_away_is_gone_at_once() {
        let mut rt = desk();
        rt.update(|s, _| s.go(Route::Library(MOVIES.into())));
        settle(&mut rt);
        for (key, gone) in [
            ("library-filters-trigger", None),
            ("library-genre-trigger", Some("library-unwatched")),
            ("library-genre-item-v:Drama", Some("library-genre-item-any")),
            ("library-4k", Some("library-tile-a")),
            ("library-filters-clear", Some("library-genre-pill")),
        ] {
            assert!(gone.is_none_or(|gone| rt.find(gone).is_some()), "{gone:?}");
            rt.click(key);
            rt.frame(0.001);
            let elements = rt.elements();
            let leaving: Vec<_> = elements.iter().filter(|e| e.exiting).collect();
            assert!(leaving.is_empty(), "after {key}: {leaving:?}");
            assert!(gone.is_none_or(|gone| rt.find(gone).is_none()), "{gone:?}");
            settle(&mut rt);
        }
    }

    /// A new page is whole in its first frame, and stays as it was then.
    #[test]
    fn a_page_is_there_at_once() {
        let mut rt = desk();
        rt.update(|s, _| s.go(Route::Library(MOVIES.into())));
        settle(&mut rt);
        rt.update(|s, _| s.go(Route::Library(SHOWS.into())));
        rt.frame(0.001);
        // The header's pill is still on its way.
        let below = |rt: &Runtime<State>| -> Vec<String> {
            let header = crate::theme::tok::size::HEADER;
            let all = rt.instances().iter();
            all.filter(|i| i.rect[1] > header)
                .map(|i| format!("{:?}", (i.rect, i.fill, i.border)))
                .collect()
        };
        let first = below(&rt);
        settle(&mut rt);
        let settled = below(&rt);
        assert!(settled.len() > 20);
        let changed: Vec<_> = settled.iter().filter(|i| !first.contains(i)).collect();
        assert!(changed.is_empty(), "{} of {}", changed.len(), settled.len());
    }

    /// Films come from several libraries here and series from one, and a filter that is set takes
    /// a place in the bar.
    #[test]
    fn the_bar_is_the_same_for_films_and_series_and_with_filters() {
        let mut rt = desk();
        rt.update(|s, _| {
            let libraries = vec![
                library("films", LibraryKind::Movies),
                library("anime", LibraryKind::Movies),
                library("shows", LibraryKind::Series),
            ];
            s.catalog.replace_home(libraries, vec![], vec![]);
            assert_eq!(s.catalog.parts(MOVIES).count(), 2);
            assert_eq!(s.catalog.parts(SHOWS).count(), 0);
        });
        for width in [1000., 1240., 1700.] {
            rt.set_viewport((width, 900.), 1.);
            let mut places = Vec::new();
            for (list, set) in [(MOVIES, false), (SHOWS, false), (MOVIES, true)] {
                rt.update(|s, _| {
                    s.go(Route::Library(list.into()));
                    let filter = &mut s.screens.library.kept_mut(list).query.filter;
                    filter.genre = set.then(|| "Drama".into());
                    filter.years = set.then_some((1990, 1999));
                    filter.unwatched = set;
                });
                settle(&mut rt);
                assert_eq!(rt.find("library-genre-pill").is_some(), set);
                let keys = ["library-filters-trigger", "library-sort-trigger", SCROLL];
                places.push(keys.map(|key| rt.find(key).unwrap()));
            }
            assert_eq!(places[0], places[1], "{width} wide");
            assert_eq!(places[0], places[2], "{width} wide");
        }
    }

    /// "See all" on a shelf and the menu bar name a library of the server.
    #[test]
    fn a_library_opens_as_a_filter_of_the_page_that_has_it() {
        let mut rt = desk();
        rt.update(|s, _| {
            assert_eq!(route(s, "films"), Route::Library(MOVIES.into()));
            assert_eq!(source(s), None);
            s.go(Route::Library(MOVIES.into()));
            assert_eq!(source(s), Some(Span::part(MOVIES, "films")));
            // Films and series together have no such page.
            assert_eq!(route(s, "anime"), Route::Library("anime".into()));
        });
    }
}
