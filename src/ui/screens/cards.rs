//! The same gestures on a title everywhere it appears. Keep one stop
//! in the arrow-key grid, with shortcuts for the two hover actions.

use crate::model::ItemText;
use rune::{Align, Cx, El, KeyEvent, PointerPress, Side, Tx};

use super::library;
use crate::app::{Route, State, curation, keys::Act, online};
use crate::backend::Change;
use crate::i18n::{tr, trf};
use crate::model::{Availability, Id, Item, Kind};
use crate::theme::Theme;
use crate::ui::{
    icons,
    kit::{
        overlay::{Entry, Item as MenuItem, Menu, menu},
        tile::{Lane, Mark, Tile, more_button, play_button},
    },
};

const ACTIONS: &str = "card-actions";

#[derive(Clone)]
pub(in crate::ui) struct Selection {
    id: Id,
    tile: String,
    place: Place,
}

/// Where the title's menu opens. An episode in its season is on its own details page already,
/// so its menu has other entries, and hangs from the button.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Card,
    Episode,
}

fn open(s: &mut State, id: &str, route: Route, tx: &mut Tx) {
    if matches!(s.route, Route::Library(_)) {
        library::open(id, route, tx);
    } else {
        s.go(route);
    }
}

/// What a title's play button says when the pointer rests on it.
pub(super) fn play_help(s: &State, item: &Item) -> String {
    match s.connection.keys_label(Act::PlayTitle) {
        Some(keys) => format!("{} ({keys})", item.play_label()),
        None => item.play_label().to_owned(),
    }
}

pub(super) fn build(mut tile: Tile, s: &State, item: &Item, key: &str, t: &Theme) -> El {
    let target = s.catalog.play_id(item);
    let play_key = s.connection.keys_label(Act::PlayTitle);
    if let Some(play) = target.clone() {
        let id = item.id.clone();
        tile = tile.reveal(
            play_button(t, false)
                .key(format!("{key}-play"))
                .help(play_help(s, item))
                .focusable(false)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    open(s, &id, Route::Player(play.clone()), tx)
                }),
        );
    }
    for label in item.quality_labels() {
        tile = tile.badge(&label);
    }
    let choice = Selection {
        id: item.id.clone(),
        tile: key.to_owned(),
        place: Place::Card,
    };
    let more = choice.button(t);
    let context = choice.clone();
    let id = item.id.clone();
    let menu_hint = crate::ui::kit::controls::kbd::CONTEXT_MENU_SHORTCUT;
    tile.more(choice.artwork_key(), more)
        .build(t)
        .key(key.to_owned())
        .shortcut_hint("Enter")
        .key_context_kv(
            "LibraryTitle",
            if target.is_some() { "play" } else { "details" },
        )
        .description(match play_key.filter(|_| target.is_some()) {
            Some(play) => trf!("actions.play_hint", play, keys = menu_hint),
            None => trf!("actions.more_hint", keys = menu_hint),
        })
        .on_secondary_press(move |s: &mut State, at: PointerPress, _: &mut Tx| {
            context.show(s, Some([at.x, at.y]))
        })
        .on_key(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if crate::ui::kit::controls::kbd::is_context_menu_shortcut(ev) {
                choice.show(s, None);
                return true;
            }
            if s.connection.pressed(Act::PlayTitle, ev, tx)
                && let Some(play) = &target
            {
                open(s, &choice.id, Route::Player(play.clone()), tx);
                return true;
            }
            false
        })
        .on_press(move |s: &mut State, tx: &mut Tx| open(s, &id, Route::Detail(id.clone()), tx))
}

impl Selection {
    /// The episode drawn by the element keyed `tile`.
    pub(super) fn episode(id: &str, tile: &str) -> Self {
        Selection {
            id: id.to_owned(),
            tile: tile.to_owned(),
            place: Place::Episode,
        }
    }

    /// The button that opens the menu.
    pub(super) fn button(&self, t: &Theme) -> El {
        let select = self.clone();
        let more = more_button(t)
            .key(self.button_key())
            .help(tr("actions.more"))
            .focusable(false)
            .on_press(move |s: &mut State| select.show(s, None));
        menu::trigger(more, ACTIONS, false)
    }

    /// Opens the menu from `tile` itself, with the other mouse button or from the keyboard.
    pub(super) fn context(self, tile: El) -> El {
        let context = self.clone();
        tile.description(trf!(
            "actions.more_hint",
            keys = crate::ui::kit::controls::kbd::CONTEXT_MENU_SHORTCUT,
        ))
        .on_secondary_press(move |s: &mut State, at: PointerPress, _: &mut Tx| {
            context.show(s, Some([at.x, at.y]))
        })
        .on_key(move |s: &mut State, ev: &KeyEvent, _: &mut Tx| {
            let opens = crate::ui::kit::controls::kbd::is_context_menu_shortcut(ev);
            if opens {
                self.show(s, None);
            }
            opens
        })
    }

    fn button_key(&self) -> String {
        format!("{}-more", self.tile)
    }

    fn artwork_key(&self) -> String {
        format!("{}-art", self.tile)
    }

    fn show(&self, s: &mut State, at: Option<[f32; 2]>) {
        let Some(item) = s.catalog.item(&self.id) else {
            return;
        };
        let items = self.entries(s, item);
        if let Some(point) = at {
            s.menus.show_at(ACTIONS, &items, point);
        } else {
            s.menus.show(ACTIONS, &items);
        }
        s.shell.card = Some(self.clone());
    }

    fn entries(&self, s: &State, item: &Item) -> Vec<Entry> {
        match self.place {
            Place::Card => entries(item),
            Place::Episode => episode_entries(s, item),
        }
    }
}

/// A started episode can be marked either way: watched, or unwatched to forget where it
/// stopped.
fn episode_entries(s: &State, item: &Item) -> Vec<Entry> {
    let (started, played) = (item.is_in_progress(), item.is_played());
    let mut out: Vec<Entry> = Vec::new();
    // A television shows the first lines of it, and has no pointer to hold over them.
    let about = s.tv_mode() && item.overview.is_some();
    if about && item.availability != Availability::Available {
        out.push(about_entry());
        return out;
    }
    if started || played {
        out.push(
            MenuItem::new("restart", tr("detail.play_from_start"))
                .icon(&icons::RESTART)
                .into(),
        );
    }
    if started || !played {
        out.push(
            MenuItem::new("mark-watched", tr("actions.mark_watched"))
                .icon(&icons::EYE_OFF)
                .into(),
        );
    }
    if started || played {
        out.push(
            MenuItem::new("mark-unwatched", tr("actions.mark_unwatched"))
                .icon(&icons::EYE)
                .into(),
        );
    }
    if s.screens.party.available() {
        out.push(
            MenuItem::new("party", tr("party.title"))
                .icon(&icons::USERS)
                .into(),
        );
    }
    if about {
        out.push(about_entry());
    }
    let grants = s.online.curation.grants;
    // The history opens in a browser.
    let history = grants.history && !s.tv_mode();
    if history || grants.metadata {
        out.push(Entry::Separator);
    }
    if history {
        out.push(
            MenuItem::new("history", tr("actions.history"))
                .icon(&icons::HISTORY)
                .into(),
        );
    }
    if grants.metadata {
        out.push(
            MenuItem::new("metadata", tr("actions.metadata_refresh"))
                .icon(&icons::REFRESH)
                .into(),
        );
    }
    out
}

fn about_entry() -> Entry {
    MenuItem::new("about", tr("detail.synopsis"))
        .icon(&icons::INFO)
        .into()
}

fn entries(item: &Item) -> Vec<Entry> {
    vec![
        MenuItem::new("info", tr("actions.details"))
            .icon(&icons::INFO)
            .into(),
        Entry::Separator,
        MenuItem::new(
            "watchlist",
            if item.user.in_watchlist {
                tr("actions.watchlist_remove")
            } else {
                tr("actions.watchlist_add")
            },
        )
        .icon(&icons::BOOKMARK)
        .into(),
        MenuItem::new(
            "favourite",
            if item.user.is_favorite {
                tr("actions.favourite_remove")
            } else {
                tr("actions.favourite_add")
            },
        )
        .icon(&icons::HEART)
        .into(),
        MenuItem::new(
            "watched",
            if item.is_played() {
                tr("actions.mark_unwatched")
            } else {
                tr("actions.mark_watched")
            },
        )
        .icon(&icons::CHECK)
        .into(),
    ]
}

/// The button of the open menu, over the page. The tile shows its own only under the pointer,
/// which the menu takes away, and drawing it here spares the page a rebuild. A menu opened at
/// the pointer has no button to hang from.
pub(in crate::ui) fn held_button(s: &State, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let selected = s.shell.card.as_ref().filter(|_| s.menus.is(ACTIONS))?;
    if s.menus.at.is_some() {
        return None;
    }
    let [x, y, _, _] = cx.window_layout(&selected.button_key())?;
    Some(
        more_button(t)
            .key("card-actions-button")
            .absolute(x, y)
            .a11y_hidden()
            .inert(),
    )
}

pub(in crate::ui) fn menu(s: &State, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let selected = s.shell.card.as_ref().filter(|_| s.menus.is(ACTIONS))?;
    let item = s.catalog.item(&selected.id)?;
    let id = item.id.clone();
    let entries = selected.entries(s, item);
    if selected.place == Place::Episode {
        return Menu::new(ACTIONS, &selected.button_key(), &entries)
            .label(tr("actions.title"))
            .subject(&item.title)
            .width(248.)
            .place(Side::Bottom, Align::End)
            .build(
                t,
                &s.menus,
                |s: &mut State| &mut s.menus,
                move |s, action, tx| pick_episode(s, &id, action, tx),
            )
            .map(|menu| menu.focus_return(&selected.tile));
    }
    let anchor = selected.artwork_key();
    let (width, height) = cx.window_size();
    // Match the artwork as the grid resizes. Wide 16:9 stills keep the
    // normal menu width. If four rows cannot fit vertically, open beside it.
    let (menu_width, side) = if t.tv {
        (0., Side::Right)
    } else {
        let [x, y, w, h] = cx.window_layout(&anchor)?;
        let menu_width = if w > h { w.min(200.) } else { w };
        let beside = y.max(height - y - h) < 152. && x.max(width - x - w) >= menu_width + 14.;
        (menu_width, if beside { Side::Right } else { Side::Bottom })
    };
    Menu::new(ACTIONS, &anchor, &entries)
        .width(menu_width)
        .label(tr("actions.title"))
        .subject(item.heading())
        .place(side, Align::End)
        .build(
            t,
            &s.menus,
            |s: &mut State| &mut s.menus,
            move |s, action, tx| {
                let Some(item) = s.catalog.item(&id) else {
                    return;
                };
                let change = match action {
                    "info" => return open(s, &id, Route::Detail(id.clone()), tx),
                    "watchlist" => Change::Watchlist(!item.user.in_watchlist),
                    "favourite" => Change::Favourite(!item.user.is_favorite),
                    "watched" => Change::Watched(!item.is_played()),
                    _ => return,
                };
                online::change(s, id.clone(), change);
            },
        )
        .map(|menu| menu.focus_return(&selected.tile))
}

fn pick_episode(s: &mut State, id: &str, action: &str, tx: &mut Tx) {
    let id = id.to_owned();
    match action {
        "restart" => {
            s.online.restart = Some(id.clone());
            s.go(Route::Player(id));
        }
        "mark-watched" => online::change(s, id, Change::Watched(true)),
        "mark-unwatched" => online::change(s, id, Change::Watched(false)),
        "party" => super::party::episode(s, id),
        "history" => curation::open_history(s, &id, tx),
        "metadata" => curation::refresh_metadata(s, id),
        "about" => super::detail::open_about(s, id),
        _ => {}
    }
}

pub(super) fn poster(s: &State, item: &Item, t: &Theme, (lane, i): (Lane, usize), key: &str) -> El {
    let tile = match item.kind {
        Kind::Audiobook | Kind::Podcast => Tile::square(s.poster(&item.poster), &item.title),
        _ => Tile::poster(s.poster(&item.poster), item.heading()),
    };
    let meta = match item.kind {
        Kind::Episode => item
            .episode_code()
            .map(|code| format!("{code}  {}", item.title)),
        _ => item.year.map(|y| y.to_string()),
    };
    build(
        tile.lane(lane, i)
            .meta(meta)
            .progress(item.progress())
            .mark(mark(item)),
        s,
        item,
        key,
        t,
    )
}

/// A watched flag takes precedence over a stale unplayed count.
pub(super) fn mark(item: &Item) -> Option<Mark> {
    if item.is_played() {
        return Some(Mark::Watched);
    }
    match (item.kind, item.user.unplayed_count) {
        (Kind::Series | Kind::Season, Some(n)) if n > 0 => Some(Mark::Unplayed(n)),
        _ => None,
    }
}

#[test]
fn watched_mark_precedes_an_unplayed_count_across_pages() {
    for kind in [Kind::Series, Kind::Season] {
        let mut item = Item::new("id", kind, "lib", "Title");
        item.user.unplayed_count = Some(3);
        assert_eq!(mark(&item), Some(Mark::Unplayed(3)));
        item.user.played = true;
        assert_eq!(mark(&item), Some(Mark::Watched));
        item.user.played = false;
        item.user.unplayed_count = Some(0);
        assert_eq!(mark(&item), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use rune::{Env, Runtime};

    /// A season of three episodes: watched, started and new.
    fn season() -> State {
        let mut series = Item::new("show", Kind::Series, "lib", "Show");
        series.user.unplayed_count = Some(2);
        let mut season = Item::new("season", Kind::Season, "lib", "Season 1");
        season.series_id = Some("show".into());
        season.season_number = Some(1);
        let mut items = vec![series, season];
        for (i, id) in ["watched", "started", "new"].into_iter().enumerate() {
            let mut episode = Item::new(id, Kind::Episode, "lib", id);
            episode.series_id = Some("show".into());
            episode.season_id = Some("season".into());
            episode.season_number = Some(1);
            episode.episode_number = Some(i as u32 + 1);
            episode.runtime_seconds = Some(1800);
            episode.user.played = id == "watched";
            episode.user.position_seconds = (id == "started").then_some(600);
            items.push(episode);
        }
        State {
            session: Session::SignedIn,
            route: Route::Detail("show".into()),
            catalog: crate::model::Catalog::new(vec![], items, vec![], vec![]),
            ..State::default()
        }
    }

    fn offered(s: &State, id: &str) -> Vec<String> {
        episode_entries(s, s.catalog.item(id).unwrap())
            .into_iter()
            .map(|entry| match entry {
                Entry::Item(item) => item.id,
                _ => "-".into(),
            })
            .collect()
    }

    #[test]
    fn an_episode_offers_what_fits_its_progress_and_the_profile() {
        let mut s = season();
        assert_eq!(offered(&s, "new"), ["mark-watched"]);
        assert_eq!(offered(&s, "watched"), ["restart", "mark-unwatched"]);
        s.online.curation.grants.metadata = true;
        assert_eq!(offered(&s, "new"), ["mark-watched", "-", "metadata"]);
        s.online.curation.grants.history = true;
        assert_eq!(
            offered(&s, "started"),
            [
                "restart",
                "mark-watched",
                "mark-unwatched",
                "-",
                "history",
                "metadata"
            ]
        );
    }

    #[test]
    fn the_button_on_an_episode_opens_its_menu_and_not_the_player() {
        let mut rt = Runtime::new(season(), crate::ui::view, (1280., 1400.), Env::default());
        rt.frame(0.);
        rt.frame(0.1);
        rt.click("detail-ep-started-more");
        rt.frame(0.2);
        assert_eq!(rt.state.route, Route::Detail("show".into()));
        assert!(
            rt.find(&menu::item_key(ACTIONS, "mark-unwatched"))
                .is_some()
        );
        // The button stays in its place while its menu is open.
        assert_eq!(
            rt.presented("card-actions-button").unwrap().0,
            rt.presented("detail-ep-started-more").unwrap().0
        );
        rt.click(&menu::item_key(ACTIONS, "restart"));
        rt.frame(0.3);
        assert_eq!(rt.state.route, Route::Player("started".into()));
        assert_eq!(rt.state.online.restart.as_deref(), Some("started"));
    }
}
