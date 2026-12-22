//! Load data as the user navigates. Responses are scoped to a profile by
//! Jobs, and to one request by a ticket, so a refresh can supersede a slow
//! page without replacing newer data.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use rune::Tx;

use super::{Route, Session, State};
use crate::backend::{Artwork, Change, Client, Error, FAVOURITES, Image, Previews, WATCHLIST};
use crate::i18n::tr;
use crate::model::{Id, Item, Library, LibraryKind, TimeOfDay};
use crate::ui::kit::overlay::Toast;
use crate::ui::screens::{detail, signin};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Resource {
    Home,
    Library(Id),
    Detail(Id),
    Person(Id),
    Episodes(Id),
    Similar(Id),
}

#[derive(Default)]
struct Load {
    ticket: u64,
    busy: bool,
    done: bool,
    /// A successful result is still on screen while the next one loads.
    visible: bool,
    error: Option<String>,
    cursor: Option<String>,
    seen: HashSet<String>,
    replacement: Option<Vec<Id>>,
}

impl Load {
    fn invalidate(&mut self) {
        // Drop the ticket as well. A request started before the final
        // playback sample must not overwrite the next response.
        *self = Self {
            visible: self.visible,
            ..Self::default()
        };
    }
}

#[derive(Default)]
pub struct Online {
    pub dashboard: crate::backend::dashboard::Dashboard,
    pub refreshing_dashboard: bool,
    pub next_activity: f64,
    pub notifications: crate::ui::shell::Notifications,
    pub subtitles: crate::ui::screens::watch::Finder,
    requests: HashMap<Resource, Load>,
    ticket: u64,
    query: String,
    due: Option<f64>,
    pub searching: bool,
    pub results: Vec<Id>,
    pub people: HashMap<Id, crate::model::Person>,
    pub similar: HashMap<Id, Vec<Id>>,
    search_ticket: u64,
    pub versions: HashMap<Id, Id>,
    pub restart: Option<Id>,
    pub writing: HashSet<Id>,
    minute: Option<i64>,
    previews: Option<Previews>,
    preview_request: Option<(Id, f64)>,
}

impl Online {
    pub fn preview(&self, file: &str, at: f64) -> Option<Image> {
        self.previews
            .as_ref()
            .filter(|p| p.current(file))
            .map(|p| p.at(at))
    }

    fn begin(&mut self, resource: &Resource) -> Option<u64> {
        let load = self.requests.entry(resource.clone()).or_default();
        if load.busy || load.done || load.error.is_some() {
            return None;
        }
        self.ticket = self.ticket.wrapping_add(1);
        load.ticket = self.ticket;
        load.busy = true;
        Some(load.ticket)
    }

    fn finish(&mut self, resource: &Resource, ticket: u64, success: bool) -> bool {
        let Some(load) = self.requests.get_mut(resource) else {
            return false;
        };
        if !load.busy || load.ticket != ticket {
            return false;
        }
        load.busy = false;
        load.done = true;
        load.visible |= success;
        true
    }

    pub fn refresh(&mut self) {
        self.requests.values_mut().for_each(Load::invalidate);
        self.query.clear();
    }

    fn invalidate(&mut self, key: &Resource) {
        if let Some(load) = self.requests.get_mut(key) {
            load.invalidate();
        }
    }

    pub fn dirty_home(&mut self) {
        self.invalidate(&Resource::Home);
    }
}

fn current(s: &State) -> Option<Resource> {
    match &s.route {
        Route::Home => Some(Resource::Home),
        Route::Person(id) => Some(Resource::Person(id.clone())),
        Route::Library(id) => Some(Resource::Library(id.clone())),
        Route::Detail(id) => Some(Resource::Detail(
            s.catalog
                .item(id)
                .and_then(|i| i.series_id.clone())
                .unwrap_or_else(|| id.clone()),
        )),
        _ => None,
    }
}

pub fn page_state(s: &State) -> Option<Result<(), &str>> {
    if s.is_demo() || s.client.is_none() {
        return None;
    }
    let key = current(s)?;
    let Some(load) = s.online.requests.get(&key) else {
        return Some(Ok(()));
    };
    if load.visible {
        return None;
    }
    if let Some(error) = &load.error {
        return Some(Err(error));
    }
    Some(Ok(()))
}

pub fn retry(s: &mut State) {
    if let Some(key) = current(s) {
        s.online.requests.remove(&key);
    }
}

/// Keep the series and season picker available while one season loads.
pub fn season_state<'a>(s: &'a State, season: &str) -> Option<Result<(), &'a str>> {
    if s.is_demo() || s.client.is_none() {
        return None;
    }
    let load = s.online.requests.get(&Resource::Episodes(season.into()));
    if load.is_some_and(|l| l.visible) {
        None
    } else if let Some(reason) = load.and_then(|l| l.error.as_deref()) {
        Some(Err(reason))
    } else {
        Some(Ok(()))
    }
}

pub fn retry_season(s: &mut State) {
    if let Some(season) = detail::selected_season(s) {
        s.online.requests.remove(&Resource::Episodes(season));
    }
}

pub fn error(s: &mut State, error: Error, tx: &mut Tx) {
    match error {
        Error::Expired => {
            s.sign_out();
            s.screens.signin.problem = Some(error.message());
        }
        Error::Locked => {
            if let Some(id) = s.catalog.profile().map(|p| p.id.clone()) {
                signin::lock(s, &id);
                s.screens.signin.problem = Some(error.message());
            }
        }
        _ => s.toasts.push(Toast::error(error.message()), tx),
    }
}

fn failed(s: &mut State, key: Resource, reason: Error, tx: &mut Tx) {
    if let Some(load) = s.online.requests.get_mut(&key) {
        load.error = Some(reason.message());
        load.replacement = None;
    }
    if matches!(reason, Error::Expired | Error::Locked)
        || s.online.requests.get(&key).is_some_and(|l| l.visible)
        || (!matches!(key, Resource::Episodes(_))
            && !matches!(current(s),Some(current) if current==key))
    {
        error(s, reason, tx);
    }
}

fn request(s: &mut State, client: Client, art: Artwork, key: Resource) {
    let Some(ticket) = s.online.begin(&key) else {
        return;
    };
    let refreshing = s.online.requests[&key].visible;
    match &key {
        Resource::Home => {
            s.jobs.run(
                move || {
                    let mut home = client.home(&art)?;
                    // First launch streams the rows. A refresh swaps the complete
                    // layout at once so the bottom shelves never disappear.
                    if refreshing && let Some(remaining) = home.remaining.take() {
                        let rest = remaining.load()?;
                        home.sections = rest.sections;
                        home.items.extend(rest.items);
                    }
                    Ok(home)
                },
                move |s, result, tx| {
                    if !s.online.finish(&key, ticket, result.is_ok()) {
                        return;
                    }
                    match result {
                        Ok(mut home) => {
                            for (id, name) in [
                                (WATCHLIST, tr("common.watchlist")),
                                (FAVOURITES, tr("common.favourites")),
                            ] {
                                home.libraries.push(Library {
                                    id: id.into(),
                                    name: name.into(),
                                    kind: LibraryKind::Movies,
                                    sort_order: u32::MAX,
                                    total_count: 0,
                                });
                            }
                            s.catalog
                                .replace_home(home.libraries, home.sections, home.items);
                            if let Some(remaining) = home.remaining {
                                s.jobs.run(
                                    move || remaining.load(),
                                    move |s, result, tx| {
                                        // A profile switch drops the mailbox. Refreshing
                                        // Home or changing progress replaces its ticket.
                                        if s.online
                                            .requests
                                            .get(&key)
                                            .is_none_or(|load| load.ticket != ticket)
                                        {
                                            return;
                                        }
                                        match result {
                                            Ok(page) => {
                                                s.catalog.finish_home(page.sections, page.items)
                                            }
                                            Err(reason) => error(s, reason, tx),
                                        }
                                    },
                                );
                            }
                        }
                        Err(reason) => failed(s, key, reason, tx),
                    }
                },
            );
        }
        Resource::Library(id) => {
            let library = id.clone();
            let cursor = s.online.requests[&key].cursor.clone();
            let first = cursor.is_none();
            s.jobs.run(
                move || client.browse(&art, &library, cursor.as_deref(), None),
                move |s, result, tx| {
                    if !s.online.finish(&key, ticket, result.is_ok()) {
                        return;
                    }
                    match result {
                        Ok(batch) => {
                            let Resource::Library(id) = &key else {
                                unreachable!()
                            };
                            let load = s.online.requests.get_mut(&key).unwrap();
                            if let Some(next) = &batch.next
                                && !load.seen.insert(next.clone())
                            {
                                failed(s, key, Error::Response, tx);
                                return;
                            }
                            load.cursor = batch.next;
                            load.done = load.cursor.is_none();
                            // Keep the whole grid, including its scroll range, while
                            // replacing a previously loaded multi-page library.
                            let ids = batch.items.into_iter().map(|item| {
                                let id = item.id.clone();
                                s.catalog.insert(item, false);
                                id
                            });
                            if first && refreshing {
                                load.replacement = Some(Vec::new());
                            }
                            if let Some(pending) = &mut load.replacement {
                                pending.extend(ids);
                                if load.done {
                                    s.catalog.append_page(
                                        id,
                                        std::mem::take(pending),
                                        batch.total,
                                        true,
                                    );
                                }
                            } else {
                                let ids = ids.collect();
                                s.catalog.append_page(id, ids, batch.total, first);
                            }
                        }
                        Err(reason) => failed(s, key, reason, tx),
                    }
                },
            );
        }
        Resource::Detail(id) => {
            let id = id.clone();
            let item = s.catalog.item(&id);
            let library = item.map(|i| i.library_id.clone()).unwrap_or_default();
            let known_series = item.is_some_and(|i| i.kind == crate::model::Kind::Series);
            s.jobs.run(
                move || client.detail_with_hint(&art, &id, &library, known_series),
                move |s, result, tx| {
                    complete_items(s, key, ticket, result, tx);
                },
            );
        }
        Resource::Episodes(id) => {
            let Some(season) = s.catalog.item(id).cloned() else {
                return;
            };
            s.jobs.run(
                move || client.episodes(&art, &season),
                move |s, result, tx| {
                    complete_items(s, key, ticket, result, tx);
                },
            );
        }
        Resource::Person(id) => {
            let id = id.clone();
            let subject = id.clone();
            s.jobs.run(
                move || client.person(&art, &subject),
                move |s, result, tx| {
                    if !s.online.finish(&key, ticket, result.is_ok()) {
                        return;
                    }
                    match result {
                        Ok((person, items)) => {
                            for item in items {
                                if s.catalog.item(&item.id).is_none() {
                                    s.catalog.insert(item, false);
                                }
                            }
                            s.online.people.insert(id, person);
                        }
                        Err(reason) => failed(s, key, reason, tx),
                    }
                },
            );
        }
        Resource::Similar(id) => {
            let subject = id.clone();
            s.jobs.run(
                move || client.similar(&art, &subject),
                move |s, result, tx| {
                    if !s.online.finish(&key, ticket, result.is_ok()) {
                        return;
                    }
                    let Resource::Similar(id) = key else {
                        unreachable!()
                    };
                    match result {
                        Ok(items) => {
                            let mut ids = Vec::with_capacity(items.len());
                            for item in items {
                                ids.push(item.id.clone());
                                // A recommendation can repeat an in-progress item
                                // without any of its current playback state.
                                if s.catalog.item(&item.id).is_none() {
                                    s.catalog.insert(item, false);
                                }
                            }
                            s.online.similar.insert(id, ids);
                        }
                        Err(reason @ (Error::Expired | Error::Locked)) => error(s, reason, tx),
                        Err(_) => {} // Recommendations never gate a title.
                    }
                },
            );
        }
    }
}

fn complete_items(
    s: &mut State,
    key: Resource,
    ticket: u64,
    items: crate::backend::Result<Vec<Item>>,
    tx: &mut Tx,
) {
    if !s.online.finish(&key, ticket, items.is_ok()) {
        return;
    }
    match items {
        Ok(items) => {
            for mut item in items {
                if let Some(file) = s.online.versions.get(&item.id)
                    && let Some(i) = item.versions.iter().position(|v| v.file_id == *file)
                {
                    item.versions.swap(0, i);
                }
                // A background season fetch must not replace the active plan's
                // ordered audio/subtitle inventory with a summary projection.
                if s.player
                    .as_ref()
                    .is_some_and(|p| p.id == item.id && p.info.is_some())
                    && let Some(current) = s.catalog.item_mut(&item.id)
                {
                    current.season_id = item.season_id;
                    current.series_id = item.series_id;
                    current.series_title = item.series_title;
                } else {
                    s.catalog.insert(item, true);
                }
            }
        }
        Err(reason) => failed(s, key, reason, tx),
    }
}

fn search(s: &mut State, client: &Client, art: &Artwork, now: f64, tx: &mut Tx) -> bool {
    let typed = if s.shell.jump {
        s.search.text.trim()
    } else {
        ""
    };
    let changed = typed != s.online.query;
    if changed {
        s.online.query = typed.into();
        s.online.results.clear();
        s.online.search_ticket = s.online.search_ticket.wrapping_add(1);
        s.online.searching = !typed.is_empty();
        s.online.due = s.online.searching.then_some(now + 0.22);
    }
    if let Some(due) = s.online.due {
        if now < due {
            tx.wake_at(due);
            return changed;
        }
        s.online.due = None;
        let ticket = s.online.search_ticket;
        let term = s.online.query.clone();
        let client = client.clone();
        let art = art.clone();
        s.jobs.run(
            move || client.browse(&art, "", None, Some(&term)),
            move |s, result, tx| {
                if ticket != s.online.search_ticket {
                    return;
                }
                s.online.searching = false;
                match result {
                    Ok(batch) => {
                        for item in batch.items {
                            s.online.results.push(item.id.clone());
                            s.catalog.insert(item, false);
                        }
                    }
                    Err(reason) => error(s, reason, tx),
                }
            },
        );
    }
    changed
}

/// Home and search can jump straight to a watch id. Only fetch this
/// episode's season and the two adjacent seasons for Previous and Next.
fn neighbours(s: &mut State, client: Client, art: Artwork) {
    let Some(player) = s.player.as_ref().filter(|p| p.info.is_some()) else {
        return;
    };
    let Some(item) = s.catalog.item(&player.id) else {
        return;
    };
    let (Some(series), Some(number)) = (&item.series_id, item.season_number) else {
        return;
    };
    let seasons = s.catalog.seasons(series);
    if seasons.is_empty() {
        let series = series.clone();
        request(s, client, art, Resource::Detail(series));
        return;
    }
    let Some(at) = seasons
        .iter()
        .position(|season| season.season_number == Some(number))
    else {
        return;
    };
    let neighbours: Vec<_> = seasons
        .iter()
        .enumerate()
        .filter(|(index, season)| index.abs_diff(at) <= 1 && season.season_number != Some(0))
        .map(|(_, season)| season.id.clone())
        .collect();
    for season in neighbours {
        request(s, client.clone(), art.clone(), Resource::Episodes(season));
    }
}

/// Wait for a hover or drag before requesting a signed manifest. While
/// waiting or after an error, the seek bar can still show chapter times.
fn previews(s: &mut State, client: &Client, art: &Artwork, now: f64) {
    let chrome = &s.screens.watch.chrome;
    if chrome.hover.is_none() && chrome.scrub.is_none() {
        return;
    }
    let Some(player) = s.player.as_ref().filter(|p| p.info.is_some()) else {
        return;
    };
    let Some(file) = s
        .catalog
        .item(&player.id)
        .and_then(|i| i.versions.first())
        .filter(|file| file.trickplay_available)
    else {
        return;
    };
    let file = &file.file_id;
    if s.online.previews.as_ref().is_some_and(|p| p.current(file))
        || s.online
            .preview_request
            .as_ref()
            .is_some_and(|(key, until)| key == file && now < *until)
    {
        return;
    }
    let id = player.id.clone();
    let file = file.clone();
    s.online.preview_request = Some((file.clone(), f64::INFINITY));
    let (client, art, request) = (client.clone(), art.clone(), file.clone());
    s.jobs.run(
        move || client.previews(&art, &id, &request),
        move |s, result, tx| {
            if !s
                .online
                .preview_request
                .as_ref()
                .is_some_and(|(key, _)| *key == file)
            {
                return;
            }
            s.online.preview_request = None;
            match result {
                Ok(previews) => s.online.previews = Some(previews),
                Err(reason @ (Error::Expired | Error::Locked)) => error(s, reason, tx),
                Err(_) => s.online.preview_request = Some((file, tx.clock() + 30.)),
            }
        },
    );
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if s.is_demo() || s.session != Session::SignedIn {
        return false;
    }
    let (Some(client), Some(art)) = (s.client.clone(), s.artwork.clone()) else {
        return false;
    };
    let mut changed = search(s, &client, &art, now, tx);
    let utc = time::OffsetDateTime::now_utc();
    let minute = utc.unix_timestamp() / 60;
    if s.online.minute != Some(minute) {
        s.online.minute = Some(minute);
        let local = time::OffsetDateTime::now_local().unwrap_or(utc);
        s.catalog.now = TimeOfDay::new(local.hour(), local.minute());
        changed = true;
    }
    tx.wake_after(Duration::from_secs(60 - u64::from(utc.second())));
    if matches!(s.route, Route::Player(_)) {
        previews(s, &client, &art, now);
        neighbours(s, client, art);
    } else if let Some(key) = current(s) {
        if let Resource::Detail(id) = &key
            && s.catalog.item(id).is_some_and(|item| item.kind.is_video())
        {
            request(
                s,
                client.clone(),
                art.clone(),
                Resource::Similar(id.clone()),
            );
        }
        request(s, client.clone(), art.clone(), key);
        if let Some(season) = detail::selected_season(s) {
            request(s, client, art, Resource::Episodes(season));
        }
    }
    changed
}

/// Silo's watched mutations also affect history. Submit exactly once, and
/// change local state only when Silo acknowledges the operation.
pub fn change(s: &mut State, id: Id, change: Change) {
    let Some(client) = s.client.clone() else {
        return;
    };
    if !s.online.writing.insert(id.clone()) {
        return;
    }
    let item_id = id.clone();
    s.jobs.run(
        move || client.change(&item_id, change),
        move |s, result, tx| {
            s.online.writing.remove(&id);
            if let Err(reason) = result {
                error(s, reason, tx);
                return;
            }
            let message = match change {
                Change::Watchlist(value) => {
                    if let Some(item) = s.catalog.item_mut(&id) {
                        item.user.in_watchlist = value;
                    }
                    s.online.invalidate(&Resource::Library(WATCHLIST.into()));
                    if value {
                        tr("actions.watchlist_added")
                    } else {
                        tr("actions.watchlist_removed")
                    }
                }
                Change::Favourite(value) => {
                    if let Some(item) = s.catalog.item_mut(&id) {
                        item.user.is_favorite = value;
                    }
                    s.online.invalidate(&Resource::Library(FAVOURITES.into()));
                    if value {
                        tr("actions.favourite_added")
                    } else {
                        tr("actions.favourite_removed")
                    }
                }
                Change::Watched(value) => {
                    s.catalog.mark_group(&id, value);
                    if value {
                        tr("actions.marked_watched")
                    } else {
                        tr("actions.marked_unwatched")
                    }
                }
                Change::ClearProgress => {
                    if let Some(item) = s.catalog.item_mut(&id) {
                        item.user.position_seconds = None;
                    }
                    tr("actions.progress_cleared")
                }
            };
            if matches!(change, Change::Watched(_) | Change::ClearProgress) {
                let root = s
                    .catalog
                    .item(&id)
                    .and_then(|i| i.series_id.clone())
                    .unwrap_or_else(|| id.clone());
                s.online.invalidate(&Resource::Detail(root));
                for (key, load) in &mut s.online.requests {
                    if matches!(key, Resource::Episodes(_)) {
                        load.invalidate();
                    }
                }
            }
            s.online.dirty_home();
            s.toasts.push(Toast::ok(message), tx);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::{TIDEWATER, TIDEWATER_S2};

    #[test]
    fn returning_from_playback_keeps_visible_pages_through_refresh_and_failure() {
        let mut s = State::demo();
        s.demo = false;
        s.client = Some(Client::new("http://127.0.0.1", "device".into()).unwrap());
        for route in [
            Route::Home,
            Route::Detail(TIDEWATER.into()),
            Route::Library("movies".into()),
        ] {
            s.route = route;
            let key = current(&s).unwrap();
            assert_eq!(page_state(&s), Some(Ok(())));
            let first = s.online.begin(&key).unwrap();
            assert!(s.online.finish(&key, first, true));
            s.online.refresh();
            assert_eq!(page_state(&s), None);
            let second = s.online.begin(&key).unwrap();
            assert_eq!(page_state(&s), None);
            s.online.refresh();
            let third = s.online.begin(&key).unwrap();
            assert!(!s.online.finish(&key, second, true));
            assert!(s.online.finish(&key, third, false));
            s.online.requests.get_mut(&key).unwrap().error = Some("Offline".into());
            assert_eq!(page_state(&s), None);
        }
        let key = Resource::Episodes(TIDEWATER_S2.into());
        assert_eq!(season_state(&s, TIDEWATER_S2), Some(Ok(())));
        let ticket = s.online.begin(&key).unwrap();
        assert!(s.online.finish(&key, ticket, true));
        s.online.refresh();
        assert_eq!(season_state(&s, TIDEWATER_S2), None);
        assert!(s.online.begin(&key).is_some());
        assert_eq!(season_state(&s, TIDEWATER_S2), None);
    }
}
