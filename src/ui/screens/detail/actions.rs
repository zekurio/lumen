//! What the page does: play, the watchlist, favourite, mark as watched, the More menu and the
//! version menu. Changes go through `s.catalog.item_mut` and confirm with a toast.

use crate::model::{ItemText, MediaVersionText};
use rune::{Align, El, Side, Tx, row};

use super::{Target, target};
use crate::app::{Route, State, online, requests::Media};
use crate::backend::Change;
use crate::i18n::{mid_sentence, tr, trf};
use crate::model::{Kind, format};
use crate::theme::{Theme, tok::space};
use crate::ui::icons;
use crate::ui::kit::overlay::{Entry, Item as MenuItem, Menu, Toast, menu};
use crate::ui::kit::{Button, IconButton, button::Size};

/// The key of the More menu.
pub const MORE_MENU: &str = "detail-more";
/// The key of the version menu.
pub const VERSION_MENU: &str = "detail-version";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Full,
    Compact,
    Pinned,
}

/// Both rows resolve the same episode and use the same catalogue mutations. The full row takes
/// the colours of [`Theme::hero`], which are the page's own in a light theme.
pub(super) fn actions(s: &State, t: &Theme, target: &Target, layout: Layout) -> El {
    let item = target.item;
    let pinned = layout == Layout::Pinned;
    let prefix = prefix(pinned);
    let size = if pinned { Size::Md } else { Size::Lg };
    let fav = item.user.is_favorite;
    let favourite = IconButton::new(
        if fav {
            &icons::HEART_FILL
        } else {
            &icons::HEART
        },
        tr("detail.favourite"),
    )
    .size(size)
    .tonal(!pinned)
    .on_art(!pinned && t.dark)
    .on(fav)
    .build(t)
    .key(format!("{prefix}-favourite"))
    .checked(fav)
    .on_press(toggle_favourite);

    let buttons = row()
        .key(format!("{prefix}-actions"))
        .items_center()
        .gap(space::S2)
        .child(play(s, t, target, pinned))
        .child(watchlist(t, target, layout))
        .child(favourite);
    if pinned {
        return buttons;
    }

    let watched = is_watched(s, target);
    let mark = IconButton::new(
        &icons::CHECK,
        if watched {
            tr("actions.mark_unwatched")
        } else {
            tr("actions.mark_watched")
        },
    )
    .lg()
    .tonal(true)
    .on_art(t.dark)
    .on(watched)
    .build(t)
    .key("detail-watched")
    .checked(watched)
    .on_press(|s: &mut State, tx: &mut Tx| toggle_watched(s, tx));

    let open = s.menus.is(MORE_MENU);
    let more = menu::trigger(
        IconButton::new(&icons::MORE, tr("common.more"))
            .lg()
            .tonal(true)
            .on_art(t.dark)
            .build(t),
        MORE_MENU,
        open,
    )
    .key("detail-more-trigger")
    .on_press(|s: &mut State| {
        let entries = match super::target(s) {
            Some(target) => more_entries(s, &target),
            None => return,
        };
        s.menus.toggle(MORE_MENU, &entries);
    });

    buttons.child(mark).child(more)
}

fn prefix(pinned: bool) -> &'static str {
    if pinned { "detail-pinned" } else { "detail" }
}

/// Plays the film, or the episode that is next.
pub(super) fn play(s: &State, t: &Theme, target: &Target, pinned: bool) -> El {
    let size = if pinned { Size::Md } else { Size::Lg };
    let item = target.item;
    let play_id = s.catalog.play_id(item);
    let play_label = match play_id.as_deref().and_then(|id| s.catalog.item(id)) {
        Some(p) if !pinned => p.play_label(),
        Some(p) if p.is_in_progress() => tr("common.resume").into(),
        _ => tr("common.play").into(),
    };
    let mut play = Button::new(&play_label)
        .primary()
        .size(size)
        .icon(&icons::PLAY)
        .disabled(play_id.is_none())
        .build(t)
        .key(format!("{}-play", prefix(pinned)));
    if let Some(id) = play_id {
        play = play.on_press(move |s: &mut State| s.go(Route::Player(id.clone())));
    }
    play
}

pub(super) fn watchlist(t: &Theme, target: &Target, layout: Layout) -> El {
    let pinned = layout == Layout::Pinned;
    let size = if pinned { Size::Md } else { Size::Lg };
    let listed = target.item.user.in_watchlist;
    let watchlist_label = if listed {
        tr("detail.in_watchlist")
    } else {
        tr("common.watchlist")
    };
    let glyph = if listed {
        &icons::CHECK
    } else {
        &icons::BOOKMARK
    };
    if layout == Layout::Full {
        Button::new(watchlist_label)
            .size(size)
            .on_art(t.dark)
            .icon(glyph)
            .build(t)
    } else {
        IconButton::new(glyph, watchlist_label)
            .size(size)
            .tonal(!pinned)
            .on_art(!pinned && t.dark)
            .on(listed)
            .build(t)
    }
    .key(format!("{}-watchlist", prefix(pinned)))
    .checked(listed)
    .on_press(toggle_watchlist)
}

/// The More menu's items for the page's subject.
pub fn more_entries(s: &State, target: &Target) -> Vec<Entry> {
    let item = target.item;
    let mut out: Vec<Entry> = Vec::new();
    let playable = s.catalog.play_id(item);
    out.push(
        MenuItem::new("restart", tr("detail.play_from_start"))
            .icon(&icons::SKIP_BACK)
            .disabled(playable.is_none())
            .into(),
    );
    if playable.is_some() && s.screens.party.available() {
        out.push(party_entry());
    }
    out.extend(season_entry(s, target));
    out.extend(seasons_entry(s, target));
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

/// Leads to where missing seasons can be asked for. Only that page knows which there are, as
/// the server compares them with TMDB for one title at a time.
pub(super) fn seasons_entry(s: &State, target: &Target) -> Option<Entry> {
    more_seasons(s, target)?;
    let label = tr("requests.request_more");
    Some(
        MenuItem::new("request-seasons", label)
            .icon(&icons::REQUEST)
            .into(),
    )
}

fn more_seasons(s: &State, target: &Target) -> Option<Route> {
    let asks = s.requests.available() && s.requests.status().missing_seasons_requestable;
    let id = target
        .item
        .tmdb_id
        .filter(|_| asks && target.item.kind == Kind::Series)?;
    Some(Route::Request(Media::Series, id))
}

/// Marks the whole season on show, one way or the other.
pub(super) fn season_entry(s: &State, target: &Target) -> Option<Entry> {
    let season = target.season?;
    let name = mid_sentence(
        &season
            .season_number
            .map(format::season_name)
            .unwrap_or_else(|| season.title.clone()),
    );
    let (total, watched) = s.catalog.season_tally(&season.id);
    let all = total > 0 && watched >= total;
    let label = if all {
        trf!("detail.mark_unwatched", name)
    } else {
        trf!("detail.mark_watched", name)
    };
    Some(
        MenuItem::new("season-watched", label)
            .icon(&icons::EYE)
            .disabled(total == 0)
            .into(),
    )
}

/// The version menu: every version of what Play would play, the first checked.
pub(super) fn version_entries(s: &State, target: &Target) -> Vec<Entry> {
    let Some(p) = s.catalog.playable(target.item) else {
        return Vec::new();
    };
    let mut out = vec![Entry::heading(tr("detail.version"))];
    out.extend(p.versions.iter().enumerate().map(|(i, v)| {
        MenuItem::new(i.to_string(), v.label())
            .checked(i == 0)
            .into()
    }));
    out
}

/// Opens the version menu.
pub fn open_versions(s: &mut State) {
    let entries = match target(s) {
        Some(target) => version_entries(s, &target),
        None => return,
    };
    s.menus.toggle(VERSION_MENU, &entries);
}

/// The page's menus, for the shell's overlay layer.
pub fn menus(s: &State, t: &Theme, target: &Target) -> Vec<El> {
    if t.tv {
        return super::tv::sheets(s, t, target);
    }
    let mut out = Vec::new();
    if s.menus.is(MORE_MENU) {
        let entries = more_entries(s, target);
        out.extend(
            Menu::new(MORE_MENU, "detail-more-trigger", &entries)
                .label(tr("common.more"))
                .width(264.0)
                .place(Side::Bottom, Align::Start)
                .build(t, &s.menus, |s| &mut s.menus, pick_more),
        );
    }
    if s.menus.is(VERSION_MENU) {
        let entries = version_entries(s, target);
        out.extend(
            Menu::new(VERSION_MENU, "detail-version-change", &entries)
                .label(tr("detail.version"))
                .place(Side::Bottom, Align::End)
                .build(t, &s.menus, |s| &mut s.menus, pick_version),
        );
    }
    out
}

pub(super) fn pick_more(s: &mut State, id: &str, tx: &mut Tx) {
    match id {
        "restart" => restart(s, tx),
        "party" => crate::ui::screens::party::open(s),
        "season-watched" => toggle_season(s, tx),
        "request-seasons" => {
            if let Some(route) = target(s).and_then(|target| more_seasons(s, &target)) {
                s.go(route);
            }
        }
        "copy-link" => {
            if let Some(client) = s.client.as_ref()
                && let Some(id) = subject(s)
                && let Ok(url) = client.item_link(&id)
            {
                tx.copy(url);
                s.toasts.push(Toast::ok(tr("detail.link_copied")), tx);
            }
        }
        "refresh" => s.online.refresh(),
        "forget" => forget(s, tx),
        _ => {}
    }
}

pub(super) fn pick_version(s: &mut State, id: &str, tx: &mut Tx) {
    if let Ok(index) = id.parse::<usize>()
        && let Some(item_id) = target(s).and_then(|t| s.catalog.play_id(t.item))
        && let Some(file) = s.catalog.select_version(&item_id, index)
    {
        s.online.versions.insert(item_id, file);
        s.toasts.push(Toast::ok(tr("detail.version_selected")), tx);
    }
}

/// The id of the page's subject.
fn subject(s: &State) -> Option<String> {
    target(s).map(|t| t.item.id.clone())
}

fn toggle_watchlist(s: &mut State, _tx: &mut Tx) {
    let Some(id) = subject(s) else { return };
    let Some(user) = s.catalog.user_mut(&id) else {
        return;
    };
    let add = !user.in_watchlist;
    online::change(s, id, Change::Watchlist(add));
}

pub(super) fn toggle_favourite(s: &mut State, _tx: &mut Tx) {
    let Some(id) = subject(s) else { return };
    let Some(user) = s.catalog.user_mut(&id) else {
        return;
    };
    let add = !user.is_favorite;
    online::change(s, id, Change::Favourite(add));
}

/// Whether the subject counts as watched.
pub fn is_watched(_s: &State, target: &Target) -> bool {
    target.item.is_played()
}

pub(super) fn toggle_watched(s: &mut State, _tx: &mut Tx) {
    let Some(target) = target(s) else { return };
    let watched = is_watched(s, &target);
    online::change(s, target.item.id.clone(), Change::Watched(!watched));
}

fn toggle_season(s: &mut State, _tx: &mut Tx) {
    let Some(target) = target(s) else { return };
    let Some(season) = target.season else { return };
    let (total, watched) = s.catalog.season_tally(&season.id);
    let played = !(total > 0 && watched >= total);
    online::change(s, season.id.clone(), Change::Watched(played));
}

/// Plays from the start: forgets where playback stopped and opens the player.
fn restart(s: &mut State, _tx: &mut Tx) {
    let Some(target) = target(s) else { return };
    let Some(id) = s.catalog.play_id(target.item) else {
        return;
    };
    s.online.restart = Some(id.clone());
    s.go(Route::Player(id));
}

fn forget(s: &mut State, _tx: &mut Tx) {
    let Some(id) = subject(s) else { return };
    online::change(s, id, Change::ClearProgress);
}
