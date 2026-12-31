//! A movie has the same actions on a card, in the Home hero and on its own page.

use super::{library, party};
use crate::app::{Route, State, online};
use crate::backend::Change;
use crate::i18n::tr;
use crate::model::{Id, Item, Kind};
use crate::ui::icons;
use crate::ui::kit::overlay::{Entry, Item as MenuItem, Toast};
use rune::Tx;

pub(super) fn card_entries(s: &State, item: &Item) -> Vec<Entry> {
    let mut out = vec![
        MenuItem::new("info", tr("actions.details"))
            .icon(&icons::INFO)
            .into(),
    ];
    if item.kind == Kind::Movie && !s.tv_mode() {
        out.extend(more_entries(s, item, []));
    } else {
        out.push(Entry::Separator);
        out.extend(personal(item));
    }
    out
}

/// A series page can also act on the season currently on screen.
pub(super) fn more_entries(
    s: &State,
    item: &Item,
    season_actions: impl IntoIterator<Item = Entry>,
) -> Vec<Entry> {
    let playable = s.catalog.play_id(item).is_some();
    let mut out = vec![
        MenuItem::new("restart", tr("detail.play_from_start"))
            .icon(&icons::SKIP_BACK)
            .disabled(!playable)
            .into(),
    ];
    if playable && s.screens.party.available() {
        out.push(party_entry());
    }
    if item.kind == Kind::Movie {
        out.push(Entry::Separator);
        out.extend(personal(item));
    }
    out.extend(season_actions);
    out.push(Entry::Separator);
    out.push(
        MenuItem::new("copy-link", tr("detail.copy_link"))
            .icon(&icons::COPY)
            .into(),
    );
    out.push(refresh_entry());
    if item.kind != Kind::Series && item.is_in_progress() {
        out.push(Entry::Separator);
        out.push(forget_entry());
    }
    out
}

fn personal(item: &Item) -> [Entry; 3] {
    [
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

pub(super) fn party_entry() -> Entry {
    MenuItem::new("party", tr("party.title"))
        .icon(&icons::USERS)
        .into()
}

pub(super) fn refresh_entry() -> Entry {
    MenuItem::new("refresh", tr("detail.refresh"))
        .icon(&icons::REFRESH)
        .into()
}

pub(super) fn forget_entry() -> Entry {
    MenuItem::new("forget", tr("detail.clear_progress"))
        .icon(&icons::X)
        .danger()
        .into()
}

pub(super) fn open(s: &mut State, id: &str, route: Route, tx: &mut Tx) {
    if matches!(s.route, Route::Library(_)) {
        library::open(id, route, tx);
    } else {
        s.go(route);
    }
}

/// A related movie's menu can be open over a different movie's page.
pub(super) fn pick(s: &mut State, id: Id, action: &str, tx: &mut Tx) {
    let Some(item) = s.catalog.item(&id) else {
        return;
    };
    match action {
        "info" => open(s, &id, Route::Detail(id.clone()), tx),
        "restart" => {
            if let Some(play) = s.catalog.play_id(item) {
                s.online.restart = Some(play.clone());
                open(s, &id, Route::Player(play), tx);
            }
        }
        "party" => {
            if let Some(play) = s.catalog.play_id(item) {
                party::for_item(s, play);
            }
        }
        "watchlist" => online::change(s, id, Change::Watchlist(!item.user.in_watchlist)),
        "favourite" => online::change(s, id, Change::Favourite(!item.user.is_favorite)),
        "watched" => online::change(s, id, Change::Watched(!item.is_played())),
        "copy-link" => {
            if let Some(client) = s.client.as_ref()
                && let Ok(url) = client.item_link(&id)
            {
                tx.copy(url);
                s.toasts.push(Toast::ok(tr("detail.link_copied")), tx);
            }
        }
        "refresh" => online::refresh_details(s, &id),
        "forget" => online::change(s, id, Change::ClearProgress),
        _ => {}
    }
}
