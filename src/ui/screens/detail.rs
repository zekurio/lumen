//! The page of one film or series: a hero on the backdrop, the synopsis and credits, the
//! version card, and for a series the season picker over its episodes.
//!
//! The route may name a series, a season, an episode or a film. A season or an episode opens
//! its series with that season selected.

mod actions;
mod episodes;
mod hero;
mod info;
mod related;
use crate::i18n::tr;
pub use related::person;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use rune::{Cx, El, Key, KeyEvent, Tx, VirtualFill, col, el, text};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::{Route, State};
use crate::model::{Id, Item, Kind};
use crate::theme::{Theme, tok::space};
use crate::ui::font;
use crate::ui::shell::{self, Chrome, Page};

/// Short windows use a shorter hero and tighter space after the last row.
const SHORT_BELOW: f32 = 560.0;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen {
    /// The season picked by hand, per series, with the route it was picked under. A route that
    /// names a different season or episode of the series wins over it.
    seasons: HashMap<Id, (Id, Id)>,
    #[cfg(any(debug_assertions, test))]
    start_at: Option<f32>,
    #[cfg(any(debug_assertions, test))]
    loading_episodes: bool,
}

impl Screen {
    /// Picks a season of a series while the page shows `route_id`.
    pub fn pick_season(&mut self, series: &str, route_id: &str, season: &str) {
        self.seasons
            .insert(series.to_owned(), (route_id.to_owned(), season.to_owned()));
    }
}

/// What the route resolves to.
pub(super) struct Target<'a> {
    /// The id the route names.
    pub route_id: &'a str,
    /// The film or series the page is about.
    pub item: &'a Item,
    /// The season on show, for a series.
    pub season: Option<&'a Item>,
}

/// The page's subject and the season it shows.
pub(super) fn target(s: &State) -> Option<Target<'_>> {
    let Route::Detail(id) = &s.route else {
        return None;
    };
    let named = s.catalog.item(id)?;
    let item = match named.kind {
        Kind::Season | Kind::Episode => s.catalog.series_of(named).unwrap_or(named),
        _ => named,
    };
    let season = if item.kind == Kind::Series {
        season_of(s, item, named)
    } else {
        None
    };
    Some(Target {
        route_id: id,
        item,
        season,
    })
}

pub fn selected_season(s: &State) -> Option<Id> {
    target(s)?.season.map(|season| season.id.clone())
}

/// The season a series shows: the one picked by hand under this route, else the one the route
/// names, else the season of the episode that is next up, else the first.
fn season_of<'a>(s: &'a State, series: &'a Item, named: &'a Item) -> Option<&'a Item> {
    let seasons = s.catalog.seasons(&series.id);
    let by_id = |id: &str| seasons.iter().copied().find(|x| x.id == id);
    if let Some((route_id, season)) = s.screens.detail.seasons.get(&series.id)
        && (*route_id == named.id || named.kind == Kind::Series)
        && let Some(found) = by_id(season)
    {
        return Some(found);
    }
    let from_route = match named.kind {
        Kind::Season => Some(named.id.as_str()),
        Kind::Episode => named.season_id.as_deref(),
        _ => None,
    };
    if let Some(found) = from_route.and_then(by_id) {
        return Some(found);
    }
    if named.kind == Kind::Episode
        && let Some(number) = named.season_number
        && let Some(season) = seasons.iter().find(|x| x.season_number == Some(number))
    {
        return Some(season);
    }
    if let Some(chosen) = &series.play_content_id
        && let Some(season) = seasons.iter().find(|season| {
            season.play_content_id.as_ref() == Some(chosen)
                || s.catalog
                    .item(chosen)
                    .is_some_and(|ep| ep.season_number == season.season_number)
        })
    {
        return Some(season);
    }
    let next = s
        .catalog
        .next_up(&series.id)
        .and_then(|e| e.season_id.as_deref())
        .and_then(by_id);
    next.or_else(|| {
        seasons
            .iter()
            .copied()
            .find(|x| x.season_number.is_some_and(|n| n > 0))
    })
    .or_else(|| seasons.first().copied())
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let Some(target) = target(s) else {
        return missing(s, t, cx);
    };
    let width = cx.window_width();
    let height = cx.window_height();
    let m = shell::margin(width);
    let theme_fp = t.fingerprint();
    let catalog_seq = s.catalog.change_seq();

    let (hero, actions_top) = hero::hero(s, t, &target, width, height, theme_fp, catalog_seq);
    let mut below: Vec<&'static str> = Vec::with_capacity(3);
    if target.item.kind == Kind::Series {
        below.push("detail-sec-episodes");
    }
    if related::has_people(target.item) {
        below.push("detail-sec-people");
    }
    if related::has_similar(s, target.item) {
        below.push("detail-sec-similar");
    }
    let ep_paging = if target.item.kind == Kind::Series {
        episodes::paging(s, &target, cx)
    } else {
        (false, false)
    };
    let people_paging = related::people_paging(target.item, cx);
    let similar_paging = related::similar_paging(s, target.item, cx);

    let mut body = col().key("detail").w_full().child(hero).child(info::info(
        s,
        t,
        &target,
        width,
        m,
        theme_fp,
        catalog_seq,
    ));
    if !below.is_empty() {
        let sections: Rc<Vec<&'static str>> = Rc::new(below);
        let keys = Rc::clone(&sections);
        let built = Rc::clone(&sections);
        let t = *t;
        let list_version = (
            theme_fp,
            catalog_seq,
            target.route_id,
            target.item.id.as_str(),
            target
                .season
                .map(|x| (x.id.as_str(), episodes::state(s, &x.id))),
            width.to_bits(),
            ep_paging,
            people_paging,
            similar_paging,
            sections.len(),
        );
        let virtual_sections = col()
            .key("detail-sections")
            .w_full()
            .growth(crate::ui::kit::tile::settled())
            .virtual_rows(
                sections.len(),
                320.0,
                move |_: &State, i| Cow::Borrowed(keys.get(i).copied().unwrap_or("")),
                move |s: &State, i| {
                    let Some(target) = self::target(s) else {
                        return el();
                    };
                    match built.get(i).copied() {
                        Some("detail-sec-episodes") => episodes::section(
                            s,
                            &t,
                            &target,
                            width,
                            ep_paging,
                            theme_fp,
                            catalog_seq,
                        ),
                        Some("detail-sec-people") => related::people(
                            target.item,
                            &t,
                            width,
                            people_paging,
                            theme_fp,
                            catalog_seq,
                        )
                        .unwrap_or_else(el),
                        Some("detail-sec-similar") => related::similar(
                            s,
                            target.item,
                            &t,
                            width,
                            similar_paging,
                            theme_fp,
                            catalog_seq,
                        )
                        .unwrap_or_else(el),
                        _ => el(),
                    }
                },
            )
            .virtual_overscan(0.75, 0.35)
            .virtual_fill(VirtualFill::Budgeted)
            .virtual_rows_version(list_version);
        body = body.child(virtual_sections);
    }
    let bottom = if height < SHORT_BELOW {
        space::S5
    } else {
        space::S7
    };
    body = body.child(rune::el().h(bottom));

    #[cfg(any(debug_assertions, test))]
    if s.screens.detail.start_at.is_some() {
        body = body.on_mount(|_: &mut State, tx: &mut Tx| tx.wake_at(tx.clock()));
    }
    let pinned = s.shell.scrolled.then(|| hero::pinned(s, t, &target, width));
    let overlays = actions::menus(s, t, &target);
    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .chrome(Chrome::OverArt)
            .hero(actions_top)
            .overlays(pinned)
            .overlays(overlays),
    )
}

/// The route names nothing in the catalogue.
fn missing(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let body = col()
        .key("detail-missing")
        .w_full()
        .pt(160.0)
        .items_center()
        .gap(space::S2)
        .child(
            text(tr("This title is not in the library"))
                .font(font::HEAD_L)
                .color(t.fg),
        )
        .child(
            text(tr("It may have been removed. Press Escape to go back."))
                .font(font::BODY)
                .color(t.fg_3),
        );
    shell::page(s, t, cx, Page::new(body).chrome(Chrome::Solid))
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(s: &mut State, key: &KeyEvent, _tx: &mut Tx) -> bool {
    if key.mods.ctrl || key.mods.alt || key.mods.cmd || key.mods.logo {
        return false;
    }
    match key.key {
        Key::Escape | Key::BrowserBack | Key::Backspace => {
            s.back_or_home();
            true
        }
        _ => false,
    }
}

/// The page's turn between frames. True when it changed something.
pub fn poll(_s: &mut State, _now: f64, _tx: &mut Tx) -> bool {
    #[cfg(any(debug_assertions, test))]
    if let Some(y) = _s.screens.detail.start_at.take() {
        _tx.scroll_to_instant(shell::SCROLL_KEY, 0., y);
        return true;
    }
    false
}

/// Opens the page on `id` with the More menu open.
#[cfg(any(debug_assertions, test))]
fn with_menu(s: &mut State) {
    let entries = {
        let target = target(s).expect("the scene names an item");
        actions::more_entries(s, &target)
    };
    s.menus.show(actions::MORE_MENU, &entries);
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("detail-person", |s| {
        *s = State::demo();
        let credit = &s
            .catalog
            .item(crate::model::fixtures::TIDEWATER)
            .unwrap()
            .cast[0];
        let id = credit.person_id.clone();
        let name = credit.name.clone();
        related::open(s, &id, &name);
    }),
    ("detail", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::TIDEWATER.into());
    }),
    ("detail-scrolled", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::TIDEWATER.into());
        s.screens.detail.start_at = Some(494.);
        s.shell.scrolled = true;
    }),
    ("detail-season-loading", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::TIDEWATER.into());
        s.screens.detail.loading_episodes = true;
        s.shell.scrolled = true;
        s.screens.detail.start_at = Some(494.);
    }),
    ("detail-season", |s| {
        *s = State::demo();
        let series = crate::model::fixtures::TIDEWATER;
        let season = s
            .catalog
            .season(series, 1)
            .map(|x| x.id.clone())
            .unwrap_or_default();
        s.screens.detail.pick_season(series, series, &season);
        s.route = Route::Detail(series.into());
    }),
    ("detail-film", |s| {
        *s = State::demo();
        s.route = Route::Detail(tests_support::partly_watched_film(s));
    }),
    ("detail-long-title", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::LONG_TITLE.into());
    }),
    ("detail-no-year", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::NO_YEAR.into());
    }),
    ("detail-finished", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::FINISHED_SERIES.into());
    }),
    ("detail-unstarted", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::UNSTARTED_SERIES.into());
    }),
    ("detail-menu", |s| {
        *s = State::demo();
        s.route = Route::Detail(crate::model::fixtures::TIDEWATER.into());
        with_menu(s);
    }),
];

/// Helpers the scenes and the tests share.
#[cfg(any(debug_assertions, test))]
pub(super) mod tests_support {
    use crate::app::State;
    use crate::model::Kind;

    /// A film part way through, else any film.
    pub fn partly_watched_film(s: &State) -> String {
        let films = || s.catalog.items().iter().filter(|i| i.kind == Kind::Movie);
        films()
            .find(|i| i.is_in_progress())
            .or_else(|| films().next())
            .map(|i| i.id.clone())
            .unwrap_or_default()
    }
}
