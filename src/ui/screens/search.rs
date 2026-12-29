//! Search for a television: a keyboard that is always there and the results beside it, which
//! follow what is typed.

use rune::{Cx, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text};

use super::{cards, requests};
use crate::app::{Route, State, online};
use crate::backend::WATCHLIST;
use crate::i18n::{self, tr, trf};
use crate::model::{Item, LibraryQuery, SectionText, SectionType};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::font;
use crate::ui::kit::{
    Button, brand, tile,
    tile::{Lane, Shape},
    tv::{self, ink, lit},
};
use crate::ui::shell::{self, Hit, Page};
use crate::ui::tv::keyboard::{Cap, Cursor, Place};

const KEYS: &str = "search-keys";
const RESULTS: &str = "search-results";
const RETRY: &str = "search-retry";
/// Under the results, when only the search for titles to request failed.
const RETRY_MISSING: &str = "search-retry-missing";

const CAP: f32 = 48.;
const GAP: f32 = 4.;
const PER_LINE: usize = 6;
const KEYS_W: f32 = PER_LINE as f32 * (CAP + GAP) - GAP;
/// Results stand this many across.
const ACROSS: usize = 4;
/// Room for the ring of a tile at the edge of the scrolling part.
const BLEED: f32 = space::S3;
/// Between the keys and the results.
const BETWEEN: f32 = space::S6;
/// More than this nobody walks through with a remote. One more letter is quicker.
const MOST: usize = 40;
/// How many titles stand in for results before anything is typed, two rows a list.
const OFFERED: usize = 2 * ACROSS;
/// How many characters fit over the keys. Of a longer text it is the end.
const SHOWN: usize = 24;

#[derive(Default)]
pub struct Screen {
    cursor: Cursor,
    /// The text comes from a real keyboard, so Enter means the results and not the key under
    /// the remote.
    by_hand: bool,
}

fn keys() -> Vec<Place> {
    // Few people know a layout by heart with a remote in hand. The alphabet everyone knows.
    let caps = if i18n::code() == "de" {
        "abcdefghijklmnopqrstuvwxyzäöüß1234567890-'"
    } else {
        "abcdefghijklmnopqrstuvwxyz1234567890"
    };
    let mut keys: Vec<_> = caps
        .chars()
        .enumerate()
        .map(|(i, c)| Place::new(Cap::Char(c), i % PER_LINE, i / PER_LINE))
        .collect();
    let line = keys.len() / PER_LINE;
    for (i, cap) in [Cap::Space, Cap::Delete, Cap::Clear]
        .into_iter()
        .enumerate()
    {
        keys.push(Place {
            wide: 2,
            ..Place::new(cap, 2 * i, line)
        });
    }
    keys
}

fn key_name(cap: Cap) -> String {
    match cap {
        Cap::Char(c) => format!("search-key-{c}"),
        Cap::Space => "search-key-space".into(),
        Cap::Delete => "search-key-delete".into(),
        _ => "search-key-clear".into(),
    }
}

fn result_name(i: usize) -> String {
    format!("search-result-{i}")
}

/// The lists on the right, each under its heading. Before anything is typed they hold what the
/// app already knows, so that they are there at once.
fn lists<'s>(s: &'s State) -> Vec<(String, Vec<Hit<'s>>)> {
    let some =
        |items: Vec<&'s Item>, most: usize| items.into_iter().take(most).map(Hit::Item).collect();
    let mut lists: Vec<(String, Vec<Hit>)> = Vec::new();
    if s.search.text.trim().is_empty() {
        lists.push((
            tr("common.watchlist").to_owned(),
            some(
                s.catalog.library_items(WATCHLIST, &LibraryQuery::default()),
                OFFERED,
            ),
        ));
        let added = s
            .catalog
            .home()
            .into_iter()
            .filter(|h| h.section.section_type == SectionType::RecentlyAdded);
        lists.extend(added.map(|h| (h.section.heading(), some(h.items, OFFERED))));
    } else {
        let found = shell::search_matches(s);
        lists.push((tr("search.results").to_owned(), some(found, MOST)));
        let more = s.requests.found_more(OFFERED).map(Hit::More);
        let missing = s.requests.found().iter();
        let missing = missing.take(OFFERED - usize::from(more.is_some()));
        lists.push((
            tr("search.missing").to_owned(),
            missing.map(Hit::Missing).chain(more).collect(),
        ));
    }
    lists.retain(|(_, items)| !items.is_empty());
    lists
}

/// Starts over: an empty field and the remote on the first key.
pub fn open(s: &mut State, tx: &mut Tx) {
    // There is one text, so an earlier Search page has nothing left to show.
    if let Some(i) = s.history.iter().position(|r| *r == Route::Search) {
        s.history.remove(i);
        s.tv.forget(i);
    }
    s.search.clear();
    s.screens.search = Screen::default();
    to_keys(s, tx);
}

/// Comes back to where the remote was, as far as it is still there.
pub fn resume(s: &mut State, key: &str, tx: &mut Tx) {
    let shown: usize = lists(s).iter().map(|(_, items)| items.len()).sum();
    let result = key
        .strip_prefix("search-result-")
        .and_then(|i| i.parse().ok())
        .filter(|&i: &usize| i < shown);
    match result {
        Some(i) => to_result(i, tx),
        None => to_keys(s, tx),
    }
}

/// Puts the remote on the key it used last.
pub fn to_keys(s: &State, tx: &mut Tx) {
    let keys = keys();
    let at = s.screens.search.cursor.at.min(keys.len() - 1);
    tx.focus(key_name(keys[at].cap), true);
}

fn to_result(i: usize, tx: &mut Tx) {
    tx.focus(result_name(i), true);
    tx.scroll_into_view(result_name(i));
}

/// Where Right leads from the keys. It stays when there is nothing yet.
fn to_results(s: &State, tx: &mut Tx) {
    if s.online.search_problem.is_some() {
        tx.focus(RETRY, true);
    } else if !lists(s).is_empty() {
        to_result(0, tx);
    } else if s.requests.search_failed() {
        tx.focus(RETRY_MISSING, true);
    }
}

fn edit(s: &mut State, tx: &mut Tx, change: impl FnOnce(&mut TextEdit)) {
    let end = s.search.text.len();
    s.search.set_caret(end);
    change(&mut s.search);
    tx.scroll_to(RESULTS, 0., 0.);
}

fn delete(s: &mut State, tx: &mut Tx) {
    edit(s, tx, |text| {
        text.key(&Key::Backspace.into(), None);
    });
}

fn press(s: &mut State, cap: Cap, tx: &mut Tx) {
    s.screens.search.by_hand = false;
    match cap {
        Cap::Char(c) => edit(s, tx, |text| {
            text.insert(c.encode_utf8(&mut [0; 4]));
        }),
        Cap::Space if s.search.text.is_empty() => {}
        Cap::Space => edit(s, tx, |text| {
            text.insert(" ");
        }),
        Cap::Delete => delete(s, tx),
        _ => edit(s, tx, |text| {
            text.clear();
        }),
    }
}

/// Typing on a real keyboard, wherever the remote is.
fn typed(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo {
        return false;
    }
    match &ev.key {
        Key::Text(typed) => edit(s, tx, |text| {
            text.insert(typed);
        }),
        Key::Backspace => delete(s, tx),
        _ => return false,
    }
    s.screens.search.by_hand = true;
    // The results change, and with them the one that had the focus.
    if !tx.focus_within(KEYS) {
        to_keys(s, tx);
    }
    true
}

fn on_keys(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match ev.key {
        Key::Enter if s.screens.search.by_hand => {
            to_results(s, tx);
            return true;
        }
        Key::ContextMenu => {
            delete(s, tx);
            return true;
        }
        Key::Left | Key::Right | Key::Up | Key::Down => {}
        _ => return false,
    }
    let keys = keys();
    let page = &mut s.screens.search;
    page.by_hand = false;
    let at = keys
        .iter()
        .position(|k| tx.focused() == Some(key_name(k.cap).as_str()));
    if let Some(at) = at
        && at != page.cursor.at
    {
        page.cursor = Cursor::on(&keys, at);
    }
    if page.cursor.step(&keys, &ev.key) {
        tx.focus(key_name(keys[page.cursor.at].cap), true);
        return true;
    }
    match ev.key {
        // On to the sidebar.
        Key::Left => return false,
        Key::Right => to_results(s, tx),
        _ => {}
    }
    true
}

/// The result an arrow leads to, over lists of these lengths.
fn step(lists: &[usize], at: usize, arrow: &Key) -> Option<usize> {
    let mut rows = Vec::new();
    let mut start = 0;
    for &n in lists {
        rows.extend(
            (0..n)
                .step_by(ACROSS)
                .map(|i| start + i..start + (i + ACROSS).min(n)),
        );
        start += n;
    }
    let line = rows.iter().position(|r| r.contains(&at))?;
    let column = at - rows[line].start;
    let in_row = |r: &std::ops::Range<usize>| (r.start + column).min(r.end - 1);
    match arrow {
        Key::Left => column.checked_sub(1).map(|_| at - 1),
        Key::Right => (at + 1 < rows[line].end).then_some(at + 1),
        Key::Up => line.checked_sub(1).map(|l| in_row(&rows[l])),
        _ => rows.get(line + 1).map(in_row),
    }
}

fn on_results(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down) {
        return false;
    }
    let sizes: Vec<_> = lists(s).iter().map(|(_, items)| items.len()).collect();
    let at = tx
        .focused()
        .and_then(|key| key.strip_prefix("search-result-"))
        .and_then(|i| i.parse().ok());
    let shown: usize = sizes.iter().sum();
    let next = if tx.focused() == Some(RETRY_MISSING) {
        shown.checked_sub(1).filter(|_| ev.key == Key::Up)
    } else {
        at.and_then(|at| step(&sizes, at, &ev.key))
    };
    match next {
        Some(next) => to_result(next, tx),
        None if ev.key == Key::Left => to_keys(s, tx),
        None if ev.key == Key::Down && at.is_some() && s.requests.search_failed() => {
            tx.focus(RETRY_MISSING, true);
            tx.scroll_into_view(RETRY_MISSING);
        }
        None => {}
    }
    true
}

fn key(t: &Theme, place: &Place) -> El {
    let (words, style) = match place.cap {
        Cap::Char(c) => (c.to_string(), font::HEAD_L),
        Cap::Space => (tr("keyboard.space_short").to_owned(), font::BODY_L),
        Cap::Delete => (tr("keyboard.delete").to_owned(), font::BODY_L),
        _ => (tr("keyboard.clear").to_owned(), font::BODY_L),
    };
    let cap = place.cap;
    let letter = matches!(cap, Cap::Char(_));
    let body = row()
        .key(key_name(cap))
        .absolute(
            place.column as f32 * (CAP + GAP),
            place.line as f32 * (CAP + GAP),
        )
        .size(place.wide as f32 * (CAP + GAP) - GAP, CAP)
        .center()
        .role("button")
        .label(words.clone())
        .child(ink(
            text(words).font(style),
            t,
            if letter { t.fg } else { t.fg_2 },
        ));
    let body = if letter { body } else { body.fill(t.surface_2) };
    lit(body, t).on_press(move |s: &mut State, tx: &mut Tx| press(s, cap, tx))
}

fn field(s: &State, t: &Theme) -> El {
    let typed = &s.search.text;
    let count = typed.chars().count();
    let shown = if count > SHOWN {
        let tail = typed.chars().skip(count - SHOWN + 1);
        std::iter::once('…').chain(tail).collect()
    } else {
        typed.clone()
    };
    let caret = el().size(2., 28.).fill(t.accent).a11y_hidden();
    let (fill, edge) = t.field_colors();
    let line = row()
        .key("search-text")
        .w_full()
        .h(tv::LINE)
        .px(space::S4)
        .items_center()
        .gap(2.)
        .radius(radius::R2)
        .fill(fill)
        .border(1., edge)
        .label(tr("common.search"));
    if typed.is_empty() {
        let prompt = text(tr("search.prompt"))
            .font(font::BODY_L)
            .color(t.fg_3)
            .ml(space::S1);
        line.child(caret).child(prompt)
    } else {
        line.child(text(shown).font(font::HEAD_L).color(t.fg))
            .child(caret)
    }
}

fn message(t: &Theme, title: &str, help: Option<&str>) -> El {
    col()
        .role("status")
        .w_full()
        .gap(space::S2)
        .child(text(title.to_owned()).font(font::HEAD_L).color(t.fg).wrap())
        .children(help.map(|help| {
            text(help.to_owned())
                .font(font::BODY_L)
                .color(t.fg_2)
                .wrap()
        }))
}

fn results(s: &State, t: &Theme, cx: &Cx<State>, width: f32) -> El {
    let typed = s.search.text.trim();
    let searching = s.online.searching || s.requests.searching();
    let missing_failed = (!typed.is_empty() && s.requests.search_failed()).then(|| {
        col()
            .gap(space::S3)
            .items_start()
            .child(message(t, tr("search.missing_failed"), None))
            .child(retry(t, RETRY_MISSING))
    });
    let mut body = col()
        .w_full()
        .px(BLEED)
        .pt(tv::TOP)
        .pb(space::S7)
        .gap(space::S6);
    if let Some(problem) = &s.online.search_problem {
        return body.child(message(t, problem, None)).child(retry(t, RETRY));
    }
    let lists = lists(s);
    if lists.is_empty() {
        let words = if typed.is_empty() {
            message(t, tr("search.start"), None)
        } else if searching {
            row()
                .role("status")
                .items_center()
                .gap(space::S3)
                .child(brand::loader(t, cx, 24.).a11y_hidden())
                .child(
                    text(tr("search.busy"))
                        .font(font::BODY_L)
                        .color(t.fg_2)
                        .wrap(),
                )
        } else {
            message(
                t,
                &trf!("search.no_match", text = typed),
                Some(tr("search.no_match_help")),
            )
        };
        return body.child(words).children(missing_failed);
    }
    let lane = Lane::fill(width, width / ACROSS as f32, tile::COL_GAP);
    let mut first = 0;
    for (title, items) in lists {
        let mut list = col().gap(tile::row_gap(t)).child(
            row()
                .gap(space::S3)
                .items_center()
                .child(
                    text(title)
                        .font(font::HEAD_L)
                        .color(t.fg)
                        .truncate()
                        .shrink()
                        .role("heading"),
                )
                .children(
                    (searching && !typed.is_empty())
                        .then(|| brand::loader(t, cx, 18.).a11y_hidden()),
                ),
        );
        for (line, items) in items.chunks(ACROSS).enumerate() {
            let tiles = items.iter().enumerate().map(|(i, hit)| {
                let key = result_name(first + line * ACROSS + i);
                match hit {
                    Hit::Item(item) => cards::poster(s, item, t, (lane, i), &key),
                    Hit::Missing(title) => requests::card(s, title, t, (lane, i), &key),
                    Hit::More(list) => {
                        let (w, route) = (lane.width(i), Route::RequestList(list.clone()));
                        tile::see_all_tile(t, w, Shape::Poster.height(w))
                            .key(key)
                            .label(tr("tile.see_all"))
                            .on_press(move |s: &mut State| s.go(route.clone()))
                    }
                }
            });
            list = list.child(row().gap(tile::COL_GAP).items_start().children(tiles));
        }
        first += items.len();
        body = body.child(list);
    }
    body.children(missing_failed)
}

fn retry(t: &Theme, key: &str) -> El {
    Button::new(tr("common.try_again"))
        .primary()
        .build(t)
        .key(key.to_owned())
        .on_press(|s: &mut State, tx: &mut Tx| {
            online::retry_search(s);
            to_keys(s, tx);
        })
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let keys = keys();
    let lines = keys.last().map_or(0, |k| k.line + 1);
    let left = col()
        .w(size::MARGIN_TV + KEYS_W)
        .pl(size::MARGIN_TV)
        .pt(tv::TOP)
        .gap(space::S4)
        .child(field(s, t))
        .child(
            el().key(KEYS)
                .size(KEYS_W, lines as f32 * (CAP + GAP) - GAP)
                .children(keys.iter().map(|place| key(t, place)))
                .on_key_preview(on_keys),
        );
    let width = shell::content_width(s, cx) - 2. * size::MARGIN_TV - BETWEEN - KEYS_W;
    let right = col()
        .key(RESULTS)
        .w(width + 2. * BLEED)
        .ml(BETWEEN - BLEED)
        .h_full()
        .scroll(ScrollSpec::default())
        .scroll_margin(space::S8 + space::S3)
        .child(results(s, t, cx, width))
        .on_key(on_results);
    let body = row()
        .w_full()
        .h_full()
        .min_h(0.)
        .items_start()
        .child(left)
        .child(right)
        .on_key_preview(typed);
    shell::page(s, t, cx, Page::new(body).own_scroll())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Route, Session};
    use crate::ui::tv::testing::Remote;
    use lumen_silo::test_server::Server;
    use serde_json::json;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    /// A server with ten titles that all match, which fails while `down` is set.
    fn silo(down: Arc<AtomicBool>) -> Server {
        Server::new(move |path, _, _| {
            if !path.starts_with("/api/v2/catalog?") || !path.contains("q=") {
                return (404, Vec::new());
            }
            if down.load(Ordering::Relaxed) {
                return (500, Vec::new());
            }
            let items: Vec<_> = (0..if path.contains("zz") { 0 } else { 10 })
                .map(|i| {
                    json!({"content_id": format!("film-{i}"), "title": format!("Bee {i}"),
                           "type": "movie", "year": 2000 + i})
                })
                .collect();
            (200, json!({ "items": items }).to_string().into_bytes())
        })
    }

    fn window(silo: &Server) -> Remote {
        let mut s = State {
            route: Route::Search,
            session: Session::SignedIn,
            client: Some(crate::backend::client(&silo.url(), String::new()).unwrap()),
            ..State::default()
        };
        s.history.push(Route::Home);
        Remote::new(s)
    }

    fn found(s: &State) -> bool {
        !s.online.results.is_empty()
    }

    #[test]
    fn from_the_first_key_to_a_title_and_back() {
        let silo = silo(Arc::default());
        let mut remote = window(&silo);
        assert_eq!(remote.focus(), "search-key-a");
        assert!(remote.words().contains(tr("search.start")));
        // Nothing to go to yet.
        remote.walk(vec![Key::Right; 7]);
        assert_eq!(remote.focus(), "search-key-f");
        remote.walk(vec![Key::Left; 4]);
        remote.press(Key::Enter);
        assert_eq!(remote.rt.state.search.text, "b");
        // No press confirms the text.
        remote.wait(found);
        assert!(remote.words().contains("Bee 7"));
        assert_eq!(remote.focus(), "search-key-b");

        remote.walk(vec![Key::Right; 5]);
        assert_eq!(remote.focus(), "search-result-0");
        for (arrow, result) in [
            (Key::Up, 0),
            (Key::Right, 1),
            (Key::Down, 5),
            (Key::Right, 6),
            (Key::Right, 7),
            (Key::Right, 7),
            // The last row is short.
            (Key::Down, 9),
            (Key::Down, 9),
        ] {
            remote.press(arrow);
            assert_eq!(remote.focus(), format!("search-result-{result}"));
        }
        remote.press(Key::Enter);
        assert_eq!(remote.rt.state.route, Route::Detail("film-9".into()));
        remote.press(Key::Escape);
        assert_eq!(remote.rt.state.route, Route::Search);
        assert_eq!(remote.focus(), "search-result-9");
        assert_eq!(remote.rt.state.search.text, "b");
        assert!(remote.words().contains("Bee 9"));

        // Left leads back to the key used last.
        remote.walk([Key::Left, Key::Left]);
        assert_eq!(remote.focus(), "search-key-f");
        remote.press(Key::ContextMenu);
        assert_eq!(remote.rt.state.search.text, "");
        assert!(remote.words().contains(tr("search.start")));
        remote.walk(vec![Key::Left; 5]);
        assert_eq!(remote.focus(), "search-key-a");
        remote.press(Key::Left);
        assert_eq!(remote.focus(), "tv-search");
        remote.press(Key::Right);
        assert_eq!(remote.focus(), "search-key-a");
    }

    #[test]
    fn a_real_keyboard_types_from_anywhere() {
        let silo = silo(Arc::default());
        let mut remote = window(&silo);
        remote.press(Key::Text("be".into()));
        remote.wait(found);
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "search-result-0");
        remote.press(Key::Text("zz".into()));
        assert_eq!(remote.focus(), "search-key-a");
        remote.wait(|s| !s.online.searching);
        assert!(remote.words().contains("bezz"));
        assert!(remote.words().contains(tr("search.no_match_help")));
        // The remote takes over again, and Enter is the key under it.
        remote.walk([Key::Down, Key::Enter]);
        assert_eq!(remote.rt.state.search.text, "bezzg");
    }

    #[test]
    fn a_search_that_failed_can_be_tried_again() {
        let down = Arc::new(AtomicBool::new(true));
        let silo = silo(down.clone());
        let mut remote = window(&silo);
        remote.press(Key::Enter);
        remote.wait(|s| s.online.search_problem.is_some());
        assert!(!remote.words().contains(tr("search.no_match_help")));
        down.store(false, Ordering::Relaxed);
        remote.walk(vec![Key::Right; 6]);
        assert_eq!(remote.focus(), RETRY);
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "search-key-f");
        remote.wait(found);
        assert!(remote.words().contains("Bee 0"));
    }

    /// The server above with five library titles for each search, and titles to request, which
    /// fail while `down` is set. Nothing in the library matches `zz`.
    fn with_requests(down: Arc<AtomicBool>) -> Server {
        Server::new(move |path, _, _| {
            let answer = if path.starts_with("/api/v2/requests/status") {
                json!({"requests_enabled": true, "allowed": true, "state": "available"})
            } else if path.starts_with("/api/v2/requests/search") {
                if down.load(Ordering::Relaxed) {
                    return (500, Vec::new());
                }
                let title = |id| {
                    json!({"tmdb_id": id, "media_type": "movie", "title": format!("Wasp {id}"),
                           "availability": "missing", "request": {"requestable": true}})
                };
                json!({"page": 1, "total_pages": 1, "total_results": 2,
                       "results": [title(1), title(2)]})
            } else if path.starts_with("/api/v2/catalog?") && path.contains("q=") {
                let some = if path.contains("zz") { 0 } else { 5 };
                let items: Vec<_> = (0..some)
                    .map(|i| {
                        json!({"content_id": format!("film-{i}"), "title": format!("Bee {i}"),
                               "type": "movie", "year": 2000 + i})
                    })
                    .collect();
                json!({ "items": items })
            } else {
                return (404, Vec::new());
            };
            (200, answer.to_string().into_bytes())
        })
    }

    #[test]
    fn titles_to_request_stand_under_the_library() {
        let silo = with_requests(Arc::default());
        let mut remote = window(&silo);
        remote.wait(|s| s.requests.available());
        remote.press(Key::Text("be".into()));
        remote.wait(|s| found(s) && !s.requests.found().is_empty());
        assert!(remote.words().contains(tr("search.missing")));
        // Five titles over two.
        remote.press(Key::Enter);
        remote.walk([Key::Down, Key::Down, Key::Right]);
        assert_eq!(remote.focus(), "search-result-6");
        remote.press(Key::Enter);
        let request = Route::Request(crate::app::requests::Media::Movie, 2);
        assert_eq!(remote.rt.state.route, request);
        remote.press(Key::Escape);
        assert_eq!(remote.rt.state.route, Route::Search);
        assert_eq!(remote.focus(), "search-result-6");
        assert!(remote.words().contains("Wasp 2"));
    }

    #[test]
    fn a_failed_search_for_requests_leaves_the_library_alone() {
        let down = Arc::new(AtomicBool::new(true));
        let silo = with_requests(down.clone());
        let mut remote = window(&silo);
        remote.wait(|s| s.requests.available());
        remote.press(Key::Text("be".into()));
        remote.wait(|s| found(s) && s.requests.search_failed());
        assert!(remote.words().contains("Bee 4"));
        remote.press(Key::Enter);
        remote.walk([Key::Down, Key::Down]);
        assert_eq!(remote.focus(), RETRY_MISSING);
        remote.press(Key::Up);
        assert_eq!(remote.focus(), "search-result-4");
        remote.press(Key::Down);
        down.store(false, Ordering::Relaxed);
        remote.press(Key::Enter);
        remote.wait(|s| !s.requests.found().is_empty());
        assert!(remote.words().contains("Wasp 1") && remote.words().contains("Bee 4"));

        // It is also there when the library has nothing.
        down.store(true, Ordering::Relaxed);
        remote.press(Key::Text("zz".into()));
        remote.wait(|s| !s.online.searching && s.requests.search_failed());
        assert!(remote.words().contains(tr("search.no_match_help")));
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), RETRY_MISSING);
    }

    #[test]
    fn arrows_over_two_lists() {
        // Five titles over three.
        let at = |from, arrow| step(&[5, 3], from, &arrow);
        assert_eq!(at(3, Key::Right), None);
        assert_eq!(at(3, Key::Down), Some(4));
        assert_eq!(at(4, Key::Left), None);
        assert_eq!(at(4, Key::Down), Some(5));
        assert_eq!(at(7, Key::Up), Some(4));
        assert_eq!(at(7, Key::Down), None);
        assert_eq!(at(0, Key::Up), None);
    }
}
