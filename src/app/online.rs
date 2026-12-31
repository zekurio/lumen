//! Load data as the user navigates. Responses are scoped to a profile by
//! Jobs, and to one request by a ticket, so a refresh can supersede a slow
//! page without replacing newer data.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use rune::Tx;

use super::{Route, Session, State, requests};
use crate::backend::ErrorMessage;
use crate::backend::{Change, Client, Error, FAVOURITES, Languages, Previews, WATCHLIST};
use crate::i18n::tr;
use crate::model::{Filter, Id, Item, Library, LibraryKind, TimeOfDay};
use crate::ui::kit::overlay::Toast;
use crate::ui::screens::{detail, library, signin};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Resource {
    Home,
    Library(Id),
    Detail(Id),
    Person(Id),
    Episodes(Id),
    Similar(Id),
    /// What a library can be heard and read in.
    Languages(Id),
    /// A page of media requests, or the account's requests beside one.
    Request(requests::Subject),
}

#[derive(Default)]
struct Load {
    ticket: u64,
    busy: bool,
    done: bool,
    /// A successful result is still on screen while the next one loads.
    visible: bool,
    /// Lumen reads it again by itself, so a failure is not worth a message.
    quiet: bool,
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
    pub curation: super::curation::Curation,
    requests: HashMap<Resource, Load>,
    ticket: u64,
    query: String,
    due: Option<f64>,
    pub searching: bool,
    pub results: Vec<Id>,
    /// Why the last search found nothing, for the page that has room to say so.
    pub search_problem: Option<String>,
    pub people: HashMap<Id, crate::model::Person>,
    pub similar: HashMap<Id, Vec<Id>>,
    pub languages: HashMap<Id, Languages>,
    search_ticket: u64,
    /// The results on screen may be out of date. They stay until the new ones are there.
    search_again: bool,
    pub versions: HashMap<Id, Id>,
    pub restart: Option<Id>,
    pub writing: HashSet<Id>,
    minute: Option<i64>,
    previews: Option<Previews>,
    preview_request: Option<(Id, f64)>,
}

impl Online {
    pub fn preview(&self, file: &str, at: f64) -> Option<lumen_silo::Preview> {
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

    pub(super) fn finish(&mut self, resource: &Resource, ticket: u64, success: bool) -> bool {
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
        for (key, load) in &mut self.requests {
            // A list would fall back to its first page. Playing something does not change it.
            if !matches!(key, Resource::Request(requests::Subject::List(_))) {
                load.invalidate();
            }
        }
        self.search_again = true;
    }

    /// Drops what is known about a load along with its result.
    pub(super) fn forget(&mut self, key: &Resource) {
        self.requests.remove(key);
    }

    /// Like `invalidate`, for something nobody waits for.
    pub(super) fn reread(&mut self, key: &Resource) {
        if let Some(load) = self.requests.get_mut(key) {
            load.invalidate();
            load.quiet = true;
        }
    }

    pub(super) fn invalidate(&mut self, key: &Resource) {
        if let Some(load) = self.requests.get_mut(key) {
            load.invalidate();
        }
    }

    /// Has `list` read again, with every part of it.
    fn invalidate_list(&mut self, list: &str) {
        for (key, load) in &mut self.requests {
            if matches!(key, Resource::Library(id) if Filter::split_list(id).0 == list) {
                load.invalidate();
            }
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
        Route::Library(_) => library::source(s).map(Resource::Library),
        Route::Detail(id) => Some(Resource::Detail(
            s.catalog
                .item(id)
                .and_then(|i| i.series_id.clone())
                .unwrap_or_else(|| id.clone()),
        )),
        route => requests::subject(route).map(Resource::Request),
    }
}

pub fn page_state(s: &State) -> Option<Result<(), &str>> {
    s.client.as_ref()?;
    let key = current(s)?;
    let Some(load) = s.online.requests.get(&key) else {
        return opening(s, &key);
    };
    if load.visible {
        return match &key {
            Resource::Request(page) if s.requests.holds_up(page) => Some(Ok(())),
            _ => None,
        };
    }
    if let Some(error) = &load.error {
        return Some(Err(error));
    }
    opening(s, &key)
}

/// What a page shows before its data is there: the loader, unless it can start without.
fn opening(s: &State, key: &Resource) -> Option<Result<(), &'static str>> {
    match key {
        Resource::Request(page) if s.requests.has_first_frame(page) => None,
        // Another part of the same page is still on screen.
        Resource::Library(id) if library::shown(s).as_ref() != Some(id) => None,
        _ => Some(Ok(())),
    }
}

/// Whether the list `id` has been read, so that its page can show it.
pub fn has_library(s: &State, id: &str) -> bool {
    let key = Resource::Library(id.to_owned());
    s.client.is_none() || s.online.requests.get(&key).is_some_and(|l| l.visible)
}

pub fn retry(s: &mut State) {
    if let Some(key) = current(s) {
        s.online.requests.remove(&key);
    }
}

/// Keep the series and season picker available while one season loads.
pub fn season_state<'a>(s: &'a State, season: &str) -> Option<Result<(), &'a str>> {
    s.client.as_ref()?;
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

pub(super) fn failed(s: &mut State, key: Resource, reason: Error, tx: &mut Tx) {
    let (mut visible, mut quiet) = (false, false);
    if let Some(load) = s.online.requests.get_mut(&key) {
        load.error = Some(reason.message());
        load.replacement = None;
        (visible, quiet) = (load.visible, load.quiet);
    }
    let open = current(s).as_ref() == Some(&key);
    let kept = matches!(&key, Resource::Library(id) if library::fall_back(s, id));
    if kept {
        // The next try starts over.
        s.online.requests.remove(&key);
    }
    let tell = match key {
        _ if kept => true,
        Resource::Episodes(_) => visible,
        // One that is not open was read for another page, which does without it.
        Resource::Request(_) => visible && open && !quiet,
        _ => visible || !open,
    };
    if tell || matches!(reason, Error::Expired | Error::Locked) {
        error(s, reason, tx);
    }
}

pub(super) fn request(s: &mut State, client: Client, key: Resource) {
    let Some(ticket) = s.online.begin(&key) else {
        return;
    };
    let refreshing = s.online.requests[&key].visible;
    match &key {
        Resource::Home => {
            s.jobs.run(
                move || {
                    let mut home = client.home()?;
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
                move || client.browse(&library, cursor.as_deref(), None),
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
                move || client.detail_with_hint(&id, &library, known_series),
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
                move || client.episodes(&season),
                move |s, result, tx| {
                    complete_items(s, key, ticket, result, tx);
                },
            );
        }
        Resource::Person(id) => {
            let id = id.clone();
            let subject = id.clone();
            s.jobs.run(
                move || client.person(&subject),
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
                move || client.similar(&subject),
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
        Resource::Languages(id) => {
            let list = id.clone();
            s.jobs.run(
                move || client.languages(&list),
                move |s, result, tx| {
                    if !s.online.finish(&key, ticket, result.is_ok()) {
                        return;
                    }
                    let Resource::Languages(id) = key else {
                        unreachable!()
                    };
                    match result {
                        Ok(found) => {
                            s.online.languages.insert(id, found);
                        }
                        Err(reason @ (Error::Expired | Error::Locked)) => error(s, reason, tx),
                        Err(_) => {} // The page does without these filters.
                    }
                },
            );
        }
        Resource::Request(subject) => requests::load(s, client, subject.clone(), ticket),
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
                    && s.catalog.item(&item.id).is_some()
                {
                    s.catalog.update_episode_links(&item);
                } else {
                    s.catalog.insert(item, true);
                }
            }
        }
        Err(reason) => failed(s, key, reason, tx),
    }
}

/// Runs a search that failed again.
pub fn retry_search(s: &mut State) {
    s.online.search_again = true;
    requests::retry_search(s);
}

/// What to search for, in the header or on the page for it. `None` while that page waits
/// behind something opened from it, so its results are still there on the way back.
fn typed(s: &State) -> Option<String> {
    if s.shell.jump || s.route == Route::Search {
        Some(s.search.text.trim().to_owned())
    } else if s.history.contains(&Route::Search) {
        None
    } else {
        Some(String::new())
    }
}

fn search(s: &mut State, client: &Client, now: f64, tx: &mut Tx) -> bool {
    let Some(typed) = typed(s) else {
        return false;
    };
    let titles = requests::search(s, client, &typed, now, tx);
    let changed = typed != s.online.query || titles;
    let again = std::mem::take(&mut s.online.search_again);
    if typed != s.online.query {
        s.online.results.clear();
        s.online.search_problem = None;
        s.online.search_ticket = s.online.search_ticket.wrapping_add(1);
        s.online.searching = !typed.is_empty();
        s.online.due = s.online.searching.then_some(now + 0.22);
        s.online.query = typed;
    } else if again && !typed.is_empty() && s.online.due.is_none() {
        // After a failure there is nothing on screen to keep until the answer.
        s.online.searching |= s.online.search_problem.take().is_some();
        s.online.search_ticket = s.online.search_ticket.wrapping_add(1);
        s.online.due = Some(now);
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

        s.jobs.run(
            move || client.browse("", None, Some(&term)),
            move |s, result, tx| {
                if ticket != s.online.search_ticket {
                    return;
                }
                s.online.searching = false;
                match result {
                    Ok(batch) => {
                        s.online.results = batch.items.iter().map(|item| item.id.clone()).collect();
                        for item in batch.items {
                            s.catalog.insert(item, false);
                        }
                    }
                    Err(reason) => {
                        s.online.search_problem = Some(reason.message());
                        // The page for it says so itself.
                        let signs_out = matches!(reason, Error::Expired | Error::Locked);
                        if signs_out || s.route != Route::Search {
                            error(s, reason, tx);
                        }
                    }
                }
            },
        );
    }
    changed
}

/// Home and search can jump straight to a watch id. Only fetch this
/// episode's season and the two adjacent seasons for Previous and Next.
fn neighbours(s: &mut State, client: Client) {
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
        request(s, client, Resource::Detail(series));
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
        request(s, client.clone(), Resource::Episodes(season));
    }
}

/// Wait for a hover or drag before requesting a signed manifest. While
/// waiting or after an error, the seek bar can still show chapter times.
fn previews(s: &mut State, client: &Client, now: f64) {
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
    let (client, request) = (client.clone(), file.clone());
    s.jobs.run(
        move || client.previews(&id, &request),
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
    if s.session != Session::SignedIn {
        return false;
    }
    let Some(client) = s.client.clone() else {
        return false;
    };
    super::curation::poll(s, &client, now, tx);
    let mut changed = requests::poll(s, &client, now, tx);
    changed |= search(s, &client, now, tx);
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
        previews(s, &client, now);
        neighbours(s, client);
    } else if let Some(key) = current(s) {
        if let Resource::Detail(id) = &key
            && s.catalog.item(id).is_some_and(|item| item.kind.is_video())
        {
            request(s, client.clone(), Resource::Similar(id.clone()));
        }
        request(s, client.clone(), key);
        if let Route::Library(id) = &s.route {
            let languages = Resource::Languages(id.clone());
            request(s, client.clone(), languages);
        }
        if let Some(season) = detail::selected_season(s) {
            request(s, client, Resource::Episodes(season));
        }
    }
    changed
}

/// A movie card can request fresh details without opening its page.
pub fn refresh_details(s: &mut State, id: &str) {
    let key = Resource::Detail(id.to_owned());
    if current(s).as_ref() == Some(&key) {
        s.online.refresh();
    } else if let Some(client) = s.client.clone() {
        s.online.invalidate(&key);
        request(s, client, key);
    }
}

/// Reads a title's page again, with the episodes when it belongs to a series. What is on
/// screen stays until the answer arrives.
pub(super) fn reload(s: &mut State, id: &str) {
    let root = s
        .catalog
        .item(id)
        .and_then(|i| i.series_id.clone())
        .unwrap_or_else(|| id.to_owned());
    s.online.invalidate(&Resource::Detail(root));
    for (key, load) in &mut s.online.requests {
        if matches!(key, Resource::Episodes(_)) {
            load.invalidate();
        }
    }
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
                    if let Some(user) = s.catalog.user_mut(&id) {
                        user.in_watchlist = value;
                    }
                    s.online.invalidate_list(WATCHLIST);
                    if value {
                        tr("actions.watchlist_added")
                    } else {
                        tr("actions.watchlist_removed")
                    }
                }
                Change::Favourite(value) => {
                    if let Some(user) = s.catalog.user_mut(&id) {
                        user.is_favorite = value;
                    }
                    s.online.invalidate_list(FAVOURITES);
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
                    if let Some(user) = s.catalog.user_mut(&id) {
                        user.position_seconds = None;
                    }
                    tr("actions.progress_cleared")
                }
            };
            if matches!(change, Change::Watched(_) | Change::ClearProgress) {
                reload(s, &id);
            }
            s.online.dirty_home();
            s.toasts.push(Toast::ok(message), tx);
        },
    );
}

/// As if the server had answered for the open page.
#[cfg(test)]
pub(crate) fn pretend_loaded(s: &mut State) {
    let there = Load {
        done: true,
        visible: true,
        ..Load::default()
    };
    s.online.requests.insert(current(s).unwrap(), there);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A television with a client nobody answers, so that a test says when a page is there.
    fn offline(route: Route) -> State {
        State {
            session: Session::SignedIn,
            client: Some(crate::backend::client("http://127.0.0.1:1", "device".into()).unwrap()),
            route,
            catalog: crate::ui::tv::tests::catalogue(),
            requests: requests::Requests::sample(),
            ..State::default()
        }
    }

    fn arrive(rt: &mut rune::Runtime<State>) {
        rt.update(|s, _| pretend_loaded(s));
        for _ in 0..4 {
            rt.frame(0.1);
        }
    }

    #[test]
    fn refreshing_a_movie_from_home_updates_only_its_details() {
        let server = lumen_silo::test_server::Server::new(|path, _, _| {
            if path.starts_with("/api/v2/catalog/items/item-1?") {
                (
                    200,
                    br#"{"type":"movie","content_id":"item-1","title":"Updated"}"#.to_vec(),
                )
            } else {
                (404, vec![])
            }
        });
        let mut s = offline(Route::Home);
        s.client = Some(
            crate::backend::client(&server.url(), "device".into())
                .unwrap()
                .as_profile("one", None),
        );
        pretend_loaded(&mut s);
        let mut rt = rune::Runtime::new(s, crate::ui::view, (1280., 960.), rune::Env::default());
        rt.frame(0.);
        rt.update(|_, tx| tx.focus("home-shelf-0-1", true));
        crate::ui::tv::tests::press(&mut rt, rune::Key::ContextMenu);
        rt.click("card-actions-item-refresh");
        let start = std::time::Instant::now();
        while !rt.state.jobs.idle() {
            assert!(start.elapsed() < Duration::from_secs(5));
            rt.update(|s, tx| {
                crate::app::jobs::poll(s, tx);
            });
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(rt.state.catalog.item("item-1").unwrap().title, "Updated");
        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.state.online.requests[&Resource::Home].done);
    }

    #[test]
    fn a_page_that_loads_on_a_second_try_takes_the_remote() {
        use crate::ui::tv::tests::{focus, television};
        for (route, first) in [
            (Route::Home, "home-hero-play"),
            (Route::Detail("item-0".into()), "detail-play"),
            (Route::Requests, "requests-find"),
            (Route::MyRequests, "request-request-106"),
        ] {
            let mut rt = television(offline(route));
            // Fails here and not at the network, which takes seconds to refuse on Windows. This
            // replaces the load that began as the page opened, so its answer no longer counts.
            rt.update(|s, _| {
                let load = Load {
                    done: true,
                    error: Some("Offline".into()),
                    ..Load::default()
                };
                s.online.requests.insert(current(s).unwrap(), load);
            });
            rt.frame(0.1);
            rt.frame(0.1);
            assert_eq!(focus(&rt), "page-retry");
            rt.key(rune::Key::Enter.into());
            rt.frame(0.1);
            assert_ne!(page_state(&rt.state), Some(Err("Offline")));
            arrive(&mut rt);
            assert_eq!(focus(&rt), first);
        }
    }

    /// Home, with a library that was chosen in the sidebar and is on its way.
    fn waiting_for_films() -> rune::Runtime<State> {
        use crate::ui::tv::tests::{focus, press, television};
        use rune::Key;
        let mut s = offline(Route::Home);
        pretend_loaded(&mut s);
        let coming = Load {
            busy: true,
            ..Load::default()
        };
        let films = Route::Library("films".into());
        s.online
            .requests
            .insert(Resource::Library("films".into()), coming);
        let mut rt = television(s);
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "tv-movies");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, films);
        assert_eq!(page_state(&rt.state), Some(Ok(())));
        rt
    }

    #[test]
    fn back_calls_off_a_page_on_its_way() {
        use crate::ui::tv::tests::{focus, press};
        let mut rt = waiting_for_films();
        press(&mut rt, rune::Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
        assert_eq!(focus(&rt), "home-hero-play");
    }

    #[test]
    fn a_late_page_leaves_the_remote_in_the_sidebar() {
        use crate::ui::tv::tests::{focus, press};
        let mut rt = waiting_for_films();
        press(&mut rt, rune::Key::Down);
        let row = focus(&rt);
        arrive(&mut rt);
        assert_eq!(focus(&rt), row);
        press(&mut rt, rune::Key::Right);
        assert_eq!(focus(&rt), "library-tile-item-0");
        // Without a move in the sidebar the page takes the remote as it opens.
        let mut rt = waiting_for_films();
        arrive(&mut rt);
        assert_eq!(focus(&rt), "library-tile-item-0");
    }

    /// The list that was there stays until the new one is, and comes back when that fails.
    #[test]
    fn a_library_filter_keeps_the_list_until_the_next_one_is_there() {
        use crate::model::{Catalog, MOVIES, Span};
        let library = |id: &str| Library {
            id: id.into(),
            name: id.into(),
            kind: LibraryKind::Movies,
            sort_order: 0,
            total_count: 0,
        };
        let mut s = State {
            session: Session::SignedIn,
            client: Some(crate::backend::client("http://127.0.0.1:1", "device".into()).unwrap()),
            catalog: Catalog::new(vec![library("1"), library("2")], vec![], vec![], vec![]),
            route: Route::Library(MOVIES.into()),
            ..State::default()
        };
        assert_eq!(page_state(&s), Some(Ok(())));
        pretend_loaded(&mut s);
        let part = Span::part(MOVIES, "2");
        library::pick_library(&mut s, Some("2".into()));
        assert_eq!(library::source(&s).as_ref(), Some(&part));
        assert_eq!(library::shown(&s).as_deref(), Some(MOVIES));
        assert_eq!(page_state(&s), None);

        let key = Resource::Library(part.clone());
        s.online.begin(&key).unwrap();
        assert!(library::fall_back(&mut s, &part));
        assert_eq!(library::source(&s).as_deref(), Some(MOVIES));

        library::pick_library(&mut s, Some("2".into()));
        pretend_loaded(&mut s);
        assert_eq!(library::shown(&s).as_ref(), Some(&part));

        // A language is a list of its own as well, and only its filter goes when that fails.
        library::relist(&mut s, |kept| kept.query.filter.audio = Some("de".into()));
        let german = format!("{part}?audio=de");
        assert_eq!(library::source(&s).as_ref(), Some(&german));
        assert_eq!(library::shown(&s).as_ref(), Some(&part));
        assert!(library::fall_back(&mut s, &german));
        assert_eq!(library::source(&s), Some(part));
    }

    #[test]
    fn returning_from_playback_keeps_visible_pages_through_refresh_and_failure() {
        let mut s = State {
            session: Session::SignedIn,
            client: Some(crate::backend::client("http://127.0.0.1", "device".into()).unwrap()),
            ..State::default()
        };
        let series_id = "series-1";
        let season_id = "season-2";
        for route in [
            Route::Home,
            Route::Detail(series_id.into()),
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
        let key = Resource::Episodes(season_id.into());
        assert_eq!(season_state(&s, season_id), Some(Ok(())));
        let ticket = s.online.begin(&key).unwrap();
        assert!(s.online.finish(&key, ticket, true));
        s.online.refresh();
        assert_eq!(season_state(&s, season_id), None);
        assert!(s.online.begin(&key).is_some());
        assert_eq!(season_state(&s, season_id), None);
    }
}
