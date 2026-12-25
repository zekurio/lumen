//! Media requests: what the profile may ask for, what it asked for and how that is going.
//! Titles come from TMDB and stay out of the catalogue, which offers playback and the
//! watchlist for everything it holds.

mod standing;
pub use standing::*;

use std::collections::{HashMap, HashSet};

use rune::Tx;
use time::OffsetDateTime;

use super::online::{self, Resource};
use super::{Route, State};
use crate::backend::requests::{
    Asked, BrandPage, DiscoverRow, Heading, NewRequest, Page, RowContent,
};
pub use crate::backend::requests::{
    Brand, Detail, Media, MediaRequest, Outcome, Presence, Reason, Season, Shelf, Sort, Stage,
    Status, TargetStep, Title,
};
use crate::backend::{Client, Error, ErrorMessage, Rejection, Result};
use crate::i18n::{self, tr};
use crate::model::{Id, ImageRef};
use crate::ui::kit::overlay::Toast;

/// Seconds between two looks at a running download.
const LOOK_EVERY: f64 = 30.;
/// Seconds an action waits for a write whose answer was lost.
const HOLD: f64 = 60.;
/// Seconds until a status check that failed is repeated.
const ASK_AGAIN: f64 = 60.;
/// Seconds after which coming back to the window checks the status again.
const STATUS_AGE: f64 = 300.;
/// The pages in a row that may bring nothing new before the list stops by itself. A rating
/// limit can empty hundreds of them.
const DRY_PAGES: u8 = 5;
/// Seconds of quiet before a search goes out.
const PAUSE: f64 = 0.22;
const SHORTEST_SEARCH: usize = 2;

/// A list of titles with a page of its own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum List {
    /// A row of Discover, by its key.
    Row(String),
    /// A studio, network or genre, by its slug.
    Brand(Shelf, String),
    /// Everything a search finds.
    Search(String),
}

impl List {
    pub fn key(&self) -> String {
        match self {
            Self::Row(key) => format!("row-{key}"),
            Self::Brand(shelf, slug) => format!("{}-{slug}", shelf.as_str()),
            Self::Search(text) => format!("search-{text}"),
        }
    }
}

type Key = (Media, i64);

fn key(title: &Title) -> Key {
    (title.media, title.tmdb_id)
}

/// Something the server answers with one call, which `online` loads and retries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Subject {
    Discover,
    Mine,
    /// The first page of a list. The rest follow on demand.
    List(List),
    Title(Media, i64),
}

/// What the page of a route is about.
pub(super) fn subject(route: &Route) -> Option<Subject> {
    Some(match route {
        Route::Requests => Subject::Discover,
        Route::MyRequests => Subject::Mine,
        Route::RequestList(list) => Subject::List(list.clone()),
        Route::Request(media, id) => Subject::Title(*media, *id),
        _ => return None,
    })
}

/// A row of Discover.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    /// In the window's language when the server still has its own name for the row.
    pub title: String,
    pub content: Content,
    /// Its place in the server's order.
    place: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Titles {
        titles: Vec<Title>,
        /// Its own page has more than fit here.
        more: bool,
    },
    Brands {
        shelf: Shelf,
        brands: Vec<Brand>,
    },
}

/// The titles of a list so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Pages {
    pub name: String,
    pub logo: Option<ImageRef>,
    pub titles: Vec<Title>,
    /// More follow after these.
    pub more: bool,
    pub busy: bool,
    /// The last page did not arrive. The titles before it stay.
    pub failed: bool,
    pub sort: Sort,
    /// Films or series. Only a genre has both.
    pub media: Media,
    next: Option<u32>,
    dry: u8,
    ticket: u64,
}

impl Pages {
    fn new(list: &List) -> Self {
        Self {
            name: String::new(),
            logo: None,
            titles: Vec::new(),
            more: false,
            busy: false,
            failed: false,
            sort: Sort::default(),
            media: match list {
                List::Brand(Shelf::Network, _) => Media::Series,
                _ => Media::Movie,
            },
            next: None,
            dry: 0,
            ticket: 0,
        }
    }

    /// Adds a page. TMDB's lists move between two reads, so a title can come twice. False
    /// when all of them were there already.
    fn take(&mut self, page: Page) -> bool {
        let mut seen: HashSet<Key> = self.titles.iter().map(key).collect();
        let before = self.titles.len();
        let new = page.titles.into_iter().filter(|t| seen.insert(key(t)));
        self.titles.extend(new);
        self.next = page.next;
        self.more = self.next.is_some();
        self.titles.len() > before
    }
}

/// The entries used last, the latest at the end. Few enough to look through.
struct Recent<K, V, const ROOM: usize>(Vec<(K, V)>);

impl<K, V, const ROOM: usize> Default for Recent<K, V, ROOM> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: PartialEq, V, const ROOM: usize> Recent<K, V, ROOM> {
    fn get(&self, key: &K) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn touch(&mut self, key: &K) {
        if let Some(at) = self.0.iter().position(|(k, _)| k == key) {
            self.0[at..].rotate_left(1);
        }
    }

    /// Returns the entry that had to make room.
    fn put(&mut self, key: K, value: V) -> Option<K> {
        self.0.retain(|(k, _)| *k != key);
        self.0.push((key, value));
        (self.0.len() > ROOM).then(|| self.0.remove(0).0)
    }
}

/// A write on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Write {
    Create,
    Cancel,
    Remove,
    Follow,
}

/// What Lumen knew about a title when a write went out. The write is settled once this changes.
#[derive(Clone, Debug, PartialEq)]
struct Mark {
    own: Option<(Id, Option<OffsetDateTime>)>,
    active: Option<Stage>,
}

struct Hold {
    until: f64,
    mark: Mark,
}

/// Titles to request beside the library's results.
#[derive(Default)]
struct Search {
    query: String,
    due: Option<f64>,
    ticket: u64,
    busy: bool,
    failed: bool,
    found: Vec<Title>,
    /// There are more pages than the first.
    more: bool,
}

#[derive(Default)]
pub struct Requests {
    status: Status,
    asked: bool,
    ask_at: f64,
    asked_at: f64,
    /// The way to the open page led forwards, to a list.
    afresh: bool,
    probe: u64,
    seq: u64,
    ticket: u64,
    rows: Vec<Row>,
    /// Which answer the rows come from, so brands of an older one stay out.
    layout: u64,
    mine: Vec<MediaRequest>,
    /// `mine` as cards, for the pages opened from it.
    mine_cards: Vec<Title>,
    mine_settled: bool,
    lists: Recent<List, Pages, 12>,
    details: Recent<Key, Detail, 80>,
    /// The cards of the last pages opened. What they were opened from can go away first.
    opened: Recent<Key, Title, 16>,
    writes: HashMap<Key, Write>,
    held: HashMap<Key, Hold>,
    /// A refused write and what the title said before. The next read has to explain it.
    puzzled: Option<(Key, Asked)>,
    /// What a write made stale, for the next turn.
    stale: Vec<Subject>,
    visit: Option<Subject>,
    look: Option<f64>,
    search: Search,
}

impl Requests {
    /// Whether this profile may ask for media at all. Every way in is hidden without it.
    pub fn available(&self) -> bool {
        self.status.available()
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Grows with every change a page could draw.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Discover in the server's order. A row of brands joins once its list is there.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// What the account asked for, newest first.
    pub fn mine(&self) -> &[MediaRequest] {
        &self.mine
    }

    /// `None` until its page was opened.
    pub fn list(&self, list: &List) -> Option<&Pages> {
        self.lists.get(list)
    }

    /// What to call a list, also while its first page loads.
    pub fn list_name<'a>(&'a self, list: &'a List) -> Option<&'a str> {
        if let Some(pages) = self.list(list).filter(|p| !p.name.is_empty()) {
            return Some(&pages.name);
        }
        match list {
            List::Row(key) => self
                .rows
                .iter()
                .find(|row| row.key == *key)
                .map(|row| row.title.as_str()),
            List::Brand(shelf, slug) => self.brand(*shelf, slug).map(|b| b.name.as_str()),
            List::Search(text) => Some(text),
        }
    }

    /// Whether [`set_media`] has something to choose from.
    pub fn both_media(&self, list: &List) -> bool {
        match list {
            List::Brand(Shelf::Genre, slug) => {
                self.brand(Shelf::Genre, slug).is_none_or(|b| b.series)
            }
            _ => false,
        }
    }

    fn brand(&self, of: Shelf, slug: &str) -> Option<&Brand> {
        self.rows.iter().find_map(|row| match &row.content {
            Content::Brands { shelf, brands } if *shelf == of => {
                brands.iter().find(|brand| brand.slug == slug)
            }
            _ => None,
        })
    }

    /// `None` until the server has answered for the title.
    pub fn title(&self, media: Media, id: i64) -> Option<&Detail> {
        self.details.get(&(media, id))
    }

    /// The card a title was opened from, for the first frame of its page.
    pub fn seed(&self, media: Media, id: i64) -> Option<&Title> {
        let wanted = (media, id);
        if let Some(title) = self.opened.get(&wanted) {
            return Some(title);
        }
        let rows = self.rows.iter().filter_map(|row| match &row.content {
            Content::Titles { titles, .. } => Some(titles),
            Content::Brands { .. } => None,
        });
        rows.chain(self.lists.0.iter().map(|(_, pages)| &pages.titles))
            .chain(self.details.0.iter().map(|(_, d)| &d.recommendations))
            .chain([&self.search.found, &self.mine_cards])
            .flatten()
            .find(|title| key(title) == wanted)
    }

    /// The latest that is known of a title: from its own page, else from its card.
    pub fn card(&self, media: Media, id: i64) -> Option<&Title> {
        self.title(media, id)
            .map(|detail| &detail.card)
            .or_else(|| self.seed(media, id))
    }

    /// The account's request for a title: the newest open one, else the newest. `None` when
    /// that was cancelled.
    pub fn own(&self, media: Media, id: i64) -> Option<&MediaRequest> {
        let of_title = || {
            self.mine
                .iter()
                .filter(move |r| (r.media, r.tmdb_id) == (media, id))
        };
        of_title()
            .find(|r| r.outcome == Outcome::Active)
            .or_else(|| of_title().next())
            .filter(|r| r.outcome != Outcome::Cancelled)
    }

    /// A write is on its way, or nobody knows yet what became of it. No other one starts.
    pub fn busy(&self, media: Media, id: i64) -> bool {
        let key = (media, id);
        self.writes.contains_key(&key) || self.held.contains_key(&key)
    }

    /// Titles the search found that are not in the library.
    pub fn found(&self) -> &[Title] {
        &self.search.found
    }

    /// The list with everything the search found, when there is more than the first `shown`.
    pub fn found_more(&self, shown: usize) -> Option<List> {
        let search = &self.search;
        (search.more || search.found.len() > shown).then(|| List::Search(search.query.clone()))
    }

    pub fn searching(&self) -> bool {
        self.search.busy
    }

    pub fn search_failed(&self) -> bool {
        self.search.failed
    }

    fn bump(&mut self) {
        self.seq = self.seq.wrapping_add(1);
    }

    /// Discover waits for the account's own requests, which come first on its page. After the
    /// first answer, or without one, it never does again.
    pub(super) fn holds_up(&self, subject: &Subject) -> bool {
        *subject == Subject::Discover && !self.mine_settled
    }

    /// The way to the open page led back.
    pub(super) fn returned(&mut self) {
        self.afresh = false;
    }

    /// The page can open on its card while the rest loads.
    pub(super) fn has_first_frame(&self, subject: &Subject) -> bool {
        matches!(subject, Subject::Title(media, id) if self.seed(*media, *id).is_some())
    }

    fn each_card(&mut self, mut change: impl FnMut(&mut Title)) {
        let rows = self
            .rows
            .iter_mut()
            .filter_map(|row| match &mut row.content {
                Content::Titles { titles, .. } => Some(titles),
                Content::Brands { .. } => None,
            });
        rows.chain(self.lists.0.iter_mut().map(|(_, pages)| &mut pages.titles))
            .chain([&mut self.search.found, &mut self.mine_cards])
            .flatten()
            .chain(self.opened.0.iter_mut().map(|(_, title)| title))
            .for_each(&mut change);
        for (_, detail) in &mut self.details.0 {
            change(&mut detail.card);
            detail.recommendations.iter_mut().for_each(&mut change);
        }
    }

    /// Puts what the server says about a title on every card that shows it.
    fn patch(&mut self, title: Key, change: impl Fn(&mut Title)) {
        self.each_card(|card| {
            if key(card) == title {
                change(card);
            }
        });
        self.bump();
    }

    fn set_mine(&mut self, mine: Vec<MediaRequest>) {
        self.mine_settled = true;
        if self.mine != mine {
            self.mine_cards = mine.iter().map(Title::from).collect();
            self.mine = mine;
        }
        self.settle();
        self.bump();
    }

    /// Takes the answer to a write: the request as it is now.
    fn adopt(&mut self, request: MediaRequest) {
        let title = (request.media, request.tmdb_id);
        let asked = request.asked();
        self.patch(title, |card| card.request = asked.clone());
        if let Some(detail) = self.details.get_mut(&title) {
            for season in &mut detail.seasons {
                if request.seasons.is_empty() || request.seasons.contains(&season.number) {
                    season.requested = asked.active.is_some();
                }
            }
        }
        let mut mine = std::mem::take(&mut self.mine);
        match mine.iter_mut().find(|r| r.id == request.id) {
            Some(known) => *known = request,
            None => {
                // Silo replaces a failed request when the account asks again.
                mine.retain(|r| (r.media, r.tmdb_id) != title || r.outcome != Outcome::Failed);
                mine.insert(0, request);
            }
        }
        let settled = self.mine_settled;
        self.set_mine(mine);
        self.mine_settled = settled;
    }

    fn mark(&self, title: Key) -> Mark {
        let own = self.own(title.0, title.1);
        let card = self.card(title.0, title.1);
        Mark {
            own: own.map(|r| (r.id.clone(), r.updated_at)),
            active: card.and_then(|c| c.request.active.as_ref().map(|a| a.stage)),
        }
    }

    /// Lets go of a write without an answer once the server shows what came of it.
    fn settle(&mut self) {
        let mut held = std::mem::take(&mut self.held);
        held.retain(|title, hold| self.mark(*title) == hold.mark);
        self.held = held;
    }

    /// The title a request is for.
    fn title_of(&self, request: &str) -> Option<Key> {
        let mine = self.mine.iter().find(|r| r.id == request);
        mine.map(|r| (r.media, r.tmdb_id)).or_else(|| {
            let mut cards = self.details.0.iter().map(|(_, detail)| &detail.card);
            let card = cards.find(|card| {
                let active = card.request.active.as_ref();
                active.is_some_and(|a| a.id.as_deref() == Some(request))
            });
            card.map(key)
        })
    }

    fn next_ticket(&mut self) -> u64 {
        self.ticket += 1;
        self.ticket
    }
}

/// Where a card leads: to the library item when it is simply there, else to its request page.
pub fn open(title: &Title) -> Route {
    match &title.library_id {
        Some(id)
            if title.available && !title.request.requestable && title.request.active.is_none() =>
        {
            Route::Detail(id.clone())
        }
        _ => Route::Request(title.media, title.tmdb_id),
    }
}

/// The turn between frames, before the search and the open page get theirs.
pub(super) fn poll(s: &mut State, client: &Client, now: f64, tx: &mut Tx) -> bool {
    let seq = s.requests.seq;
    ask_status(s, client, now, tx);
    visit(s);
    let held = &mut s.requests.held;
    let before = held.len();
    held.retain(|_, hold| now < hold.until);
    for hold in held.values() {
        tx.wake_at(hold.until);
    }
    if held.len() < before {
        s.requests.bump();
    }
    look(s, now, tx);
    for subject in std::mem::take(&mut s.requests.stale) {
        online::request(s, client.clone(), Resource::Request(subject));
    }
    if let Some(Subject::Discover | Subject::Title(..)) = s.requests.visit {
        online::request(s, client.clone(), Resource::Request(Subject::Mine));
    }
    s.requests.seq != seq
}

/// The window has the focus again. An administrator may have changed what the profile may do.
pub(super) fn window_focused(s: &mut State, now: f64) {
    if now - s.requests.asked_at > STATUS_AGE {
        s.requests.asked = false;
    }
}

/// Asks what the profile may do. Without an answer the way in stays hidden, or what an earlier
/// answer said stays true, and the question is repeated.
fn ask_status(s: &mut State, client: &Client, now: f64, tx: &mut Tx) {
    if s.requests.asked {
        return;
    }
    if now < s.requests.ask_at {
        tx.wake_at(s.requests.ask_at);
        return;
    }
    s.requests.asked = true;
    s.requests.asked_at = now;
    s.requests.probe += 1;
    let probe = s.requests.probe;
    let client = client.clone();
    s.jobs.run(
        move || client.request_status(),
        move |s, result, tx| {
            let r = &mut s.requests;
            if r.probe != probe {
                return;
            }
            let Ok(status) = result else {
                r.asked = false;
                r.ask_at = tx.clock() + ASK_AGAIN;
                return;
            };
            if r.status != status {
                r.status = status;
                r.bump();
            }
            if !s.requests.available() {
                leave(s);
            }
        },
    );
}

/// The server says that there are no requests. Goes back to where they were opened from.
fn leave(s: &mut State) {
    s.history.retain(|route| subject(route).is_none());
    if subject(&s.route).is_some() {
        s.back_or_home();
    }
}

/// A list that is opened starts at its top and is read again. Back to one leaves it as it was.
pub(super) fn opened(s: &mut State, route: &Route) {
    s.requests.afresh = matches!(route, Route::RequestList(_));
}

/// Forgets the pages of a list, but not how it is sorted.
fn reopen(s: &mut State, list: &List) {
    let ticket = s.requests.next_ticket();
    if let Some(pages) = s.requests.lists.get_mut(list) {
        *pages = Pages {
            sort: pages.sort,
            media: pages.media,
            ticket,
            ..Pages::new(list)
        };
        s.requests.bump();
    }
    s.online
        .forget(&Resource::Request(Subject::List(list.clone())));
}

/// Notices a page that was opened since the last turn. It shows what is there and reads it
/// again. A list stays as it is, with the pages the viewer already went through.
fn visit(s: &mut State) {
    let open = subject(&s.route);
    if open == s.requests.visit {
        return;
    }
    match &open {
        Some(Subject::List(list)) => {
            s.requests.lists.touch(list);
            if std::mem::take(&mut s.requests.afresh) {
                reopen(s, list);
            }
        }
        Some(page) => {
            if let Subject::Title(media, id) = *page {
                let r = &mut s.requests;
                r.details.touch(&(media, id));
                if let Some(card) = r.seed(media, id).cloned() {
                    r.opened.put((media, id), card);
                }
            }
            s.online.invalidate(&Resource::Request(page.clone()));
            if *page != Subject::Mine {
                s.online.invalidate(&Resource::Request(Subject::Mine));
            }
        }
        None => {}
    }
    s.requests.visit = open;
    s.requests.look = None;
}

/// Reads the open page again every so often while something downloads.
fn look(s: &mut State, now: f64, tx: &mut Tx) {
    let r = &mut s.requests;
    let moving = match r.visit {
        Some(Subject::Discover | Subject::Mine) => r.mine.iter().any(|r| r.download.is_some()),
        Some(Subject::Title(media, id)) => {
            let active = r.card(media, id).and_then(|c| c.request.active.as_ref());
            active.is_some_and(|a| a.download.is_some())
                || r.own(media, id).is_some_and(|r| r.download.is_some())
        }
        _ => false,
    };
    if !moving {
        r.look = None;
        return;
    }
    let mut due = r.look.unwrap_or(now + LOOK_EVERY);
    if now >= due {
        due = now + LOOK_EVERY;
        s.online.reread(&Resource::Request(Subject::Mine));
        if let Some(page @ Subject::Title(..)) = r.visit.clone() {
            s.online.reread(&Resource::Request(page));
        }
    }
    r.look = Some(due);
    tx.wake_at(due);
}

/// Reads a title and My Requests again after a write, wherever the viewer is by then.
fn reread(s: &mut State, title: Key) {
    for subject in [Subject::Title(title.0, title.1), Subject::Mine] {
        s.online.reread(&Resource::Request(subject.clone()));
        if !s.requests.stale.contains(&subject) {
            s.requests.stale.push(subject);
        }
    }
}

/// Loads for `online`, which gives out the ticket.
pub(super) fn load(s: &mut State, client: Client, subject: Subject, ticket: u64) {
    let resource = Resource::Request(subject.clone());
    match subject {
        Subject::Discover => {
            let brands = client.clone();
            s.jobs.run(
                move || client.discover_rows(),
                move |s, result, tx| {
                    if !s.online.finish(&resource, ticket, result.is_ok()) {
                        return;
                    }
                    match result {
                        Ok(rows) => lay_out(s, &brands, rows),
                        Err(reason) => failed(s, resource, reason, tx),
                    }
                },
            );
        }
        Subject::Mine => s.jobs.run(
            move || client.my_requests(),
            move |s, result, tx| {
                if !s.online.finish(&resource, ticket, result.is_ok()) {
                    return;
                }
                match result {
                    Ok(mine) => s.requests.set_mine(mine),
                    Err(reason) => {
                        s.requests.mine_settled = true;
                        s.requests.bump();
                        failed(s, resource, reason, tx);
                    }
                }
            },
        ),
        Subject::Title(media, id) => s.jobs.run(
            move || client.title_detail(media, id),
            move |s, result, tx| {
                if !s.online.finish(&resource, ticket, result.is_ok()) {
                    return;
                }
                match result {
                    Ok(detail) => learn(s, (media, id), detail, tx),
                    Err(reason) => failed(s, resource, reason, tx),
                }
            },
        ),
        Subject::List(list) => {
            let mine = s.requests.next_ticket();
            let pages = pages(s, &list);
            pages.busy = true;
            pages.failed = false;
            pages.dry = 0;
            // A page after the ones this replaces must not follow the new first one.
            pages.ticket = mine;
            let (sort, media) = (pages.sort, pages.media);
            s.requests.bump();
            let wanted = list.clone();
            s.jobs.run(
                move || read(&client, &wanted, sort, media, 1),
                move |s, result, tx| {
                    if !s.online.finish(&resource, ticket, result.is_ok()) {
                        return;
                    }
                    s.requests.bump();
                    let Some(pages) = s.requests.lists.get_mut(&list) else {
                        return;
                    };
                    match result {
                        Ok(first) => {
                            pages.name = first.name;
                            pages.logo = first.logo;
                            pages.titles.clear();
                            append(s, &list, first.page);
                        }
                        Err(reason) => {
                            pages.busy = false;
                            pages.failed = true;
                            failed(s, resource, reason, tx);
                        }
                    }
                },
            );
        }
    }
}

fn failed(s: &mut State, resource: Resource, reason: Error, tx: &mut Tx) {
    ask_again_after(s, &reason);
    online::failed(s, resource, reason, tx);
}

/// The feature may have gone away since the status was read.
fn ask_again_after(s: &mut State, reason: &Error) {
    if let Error::Rejected(Rejection::RequestsOff | Rejection::RequestsBlocked) = reason {
        s.requests.asked = false;
        s.requests.ask_at = 0.;
    }
}

fn heading(heading: &Heading) -> String {
    heading
        .key()
        .and_then(|(key, values)| i18n::keyed(key, &values))
        .unwrap_or_else(|| heading.title.clone())
}

/// Shows the rows that came with their titles. Brands have a list of their own, which joins
/// when it arrives and is kept from then on.
fn lay_out(s: &mut State, client: &Client, rows: Vec<DiscoverRow>) {
    let layout = s.requests.next_ticket();
    let r = &mut s.requests;
    r.layout = layout;
    let mut before = std::mem::take(&mut r.rows);
    for (place, row) in rows.into_iter().enumerate() {
        let title = heading(&row.heading);
        let content = match row.content {
            RowContent::Titles(page) => Content::Titles {
                more: page.next.is_some() || page.total as usize > page.titles.len(),
                titles: page.titles,
            },
            RowContent::Brands(shelf) => {
                let known = before.iter().position(
                    |row| matches!(&row.content, Content::Brands { shelf: s, .. } if *s == shelf),
                );
                let Some(known) = known else {
                    let client = client.clone();
                    s.jobs.run(
                        move || client.brands(shelf),
                        move |s, result, _| {
                            let r = &mut s.requests;
                            let brands = result.unwrap_or_default();
                            if r.layout != layout || brands.is_empty() {
                                return;
                            }
                            let at = r.rows.partition_point(|row| row.place < place);
                            let content = Content::Brands { shelf, brands };
                            let key = row.key;
                            r.rows.insert(
                                at,
                                Row {
                                    key,
                                    title,
                                    content,
                                    place,
                                },
                            );
                            r.bump();
                        },
                    );
                    continue;
                };
                before.swap_remove(known).content
            }
        };
        r.rows.push(Row {
            key: row.key,
            title,
            content,
            place,
        });
    }
    r.bump();
}

/// Keeps what the server says about a title, and tells the cards that show it.
fn learn(s: &mut State, title: Key, detail: Detail, tx: &mut Tx) {
    let r = &mut s.requests;
    let puzzled = r.puzzled.take_if(|(key, _)| *key == title);
    if puzzled.is_some_and(|(_, before)| before == detail.card.request) {
        let reason = Error::Rejected(Rejection::RequestConflict);
        s.toasts.push(Toast::error(reason.message()), tx);
    }
    if r.details.get(&title) == Some(&detail) {
        r.settle();
        return;
    }
    let card = detail.card.clone();
    r.patch(title, |known| {
        known.request = card.request.clone();
        known.available = card.available;
        known.library_id = card.library_id.clone();
        known.in_watchlist = card.in_watchlist;
    });
    if let Some((media, id)) = r.details.put(title, detail) {
        s.online
            .forget(&Resource::Request(Subject::Title(media, id)));
    }
    s.requests.settle();
}

fn pages<'a>(s: &'a mut State, list: &List) -> &'a mut Pages {
    if s.requests.lists.get(list).is_none()
        && let Some(old) = s.requests.lists.put(list.clone(), Pages::new(list))
    {
        s.online.forget(&Resource::Request(Subject::List(old)));
    }
    s.requests.lists.get_mut(list).unwrap()
}

/// Reads one page of a list. A row's name and titles come in the same shape as a brand's.
fn read(client: &Client, list: &List, sort: Sort, media: Media, page: u32) -> Result<BrandPage> {
    match list {
        List::Row(key) => client.discover_row(key, page).map(|section| BrandPage {
            name: heading(&section.heading),
            logo: None,
            page: section.page,
        }),
        List::Brand(shelf, slug) => client.brand(*shelf, slug, media, sort, page),
        List::Search(text) => client.find_titles(text, None, page).map(|page| BrandPage {
            name: String::new(),
            logo: None,
            page,
        }),
    }
}

/// Adds a page that arrived. One without anything new asks for the next at once, a few times.
fn append(s: &mut State, list: &List, page: Page) {
    let Some(pages) = s.requests.lists.get_mut(list) else {
        return;
    };
    pages.busy = false;
    if pages.take(page) || !pages.more {
        pages.dry = 0;
        return;
    }
    pages.dry += 1;
    if pages.dry < DRY_PAGES {
        advance(s, list);
    } else {
        pages.failed = true;
    }
}

fn advance(s: &mut State, list: &List) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let ticket = s.requests.next_ticket();
    let Some(pages) = s.requests.lists.get_mut(list) else {
        return;
    };
    let Some(next) = pages.next.filter(|_| !pages.busy) else {
        return;
    };
    pages.busy = true;
    pages.failed = false;
    pages.ticket = ticket;
    let (sort, media) = (pages.sort, pages.media);
    s.requests.bump();
    let (wanted, list) = (list.clone(), list.clone());
    s.jobs.run(
        move || read(&client, &wanted, sort, media, next),
        move |s, result, tx| {
            let pages = s.requests.lists.get_mut(&list);
            let Some(pages) = pages.filter(|pages| pages.ticket == ticket) else {
                return;
            };
            match result {
                Ok(page) => append(s, &list, page.page),
                // The administrator took the row away. What was read of it stays.
                Err(Error::Status(404, _)) => {
                    pages.busy = false;
                    pages.more = false;
                    pages.next = None;
                }
                Err(reason) => {
                    pages.busy = false;
                    pages.failed = true;
                    ask_again_after(s, &reason);
                    // The list says itself that a page is missing.
                    if matches!(reason, Error::Expired | Error::Locked) {
                        online::error(s, reason, tx);
                    }
                }
            }
            s.requests.bump();
        },
    );
}

/// Asks for the next page of a list, for when the end of what is there comes into view. Does
/// nothing while one is on its way, after the last one, and after one that failed.
pub fn want_more(s: &mut State, list: &List) {
    if s.requests.list(list).is_some_and(|p| p.more && !p.failed) {
        advance(s, list);
    }
}

/// Goes on with a list that stopped with `failed`.
pub fn retry_more(s: &mut State, list: &List) {
    let Some(pages) = s.requests.lists.get_mut(list).filter(|p| p.failed) else {
        return;
    };
    if pages.more {
        pages.dry = 0;
        advance(s, list);
    } else {
        start_over(s, list, |_| true);
    }
}

pub fn set_sort(s: &mut State, list: &List, sort: Sort) {
    start_over(s, list, |pages| {
        std::mem::replace(&mut pages.sort, sort) != sort
    });
}

/// Films or series, for a genre.
pub fn set_media(s: &mut State, list: &List, media: Media) {
    if s.requests.both_media(list) {
        start_over(s, list, |pages| {
            std::mem::replace(&mut pages.media, media) != media
        });
    }
}

/// Reads a list from its first page when `change` says that it is another one now.
fn start_over(s: &mut State, list: &List, change: impl FnOnce(&mut Pages) -> bool) {
    let ticket = s.requests.next_ticket();
    let pages = pages(s, list);
    if !change(pages) {
        return;
    }
    pages.titles.clear();
    pages.more = false;
    pages.next = None;
    pages.failed = false;
    pages.busy = true;
    pages.ticket = ticket;
    s.requests.bump();
    s.online
        .invalidate(&Resource::Request(Subject::List(list.clone())));
}

/// Looks for titles to request with what is typed into the library's search.
pub(super) fn search(s: &mut State, client: &Client, typed: &str, now: f64, tx: &mut Tx) -> bool {
    let r = &mut s.requests;
    let typed = if r.available() && typed.chars().count() >= SHORTEST_SEARCH {
        typed
    } else {
        ""
    };
    let changed = typed != r.search.query;
    if changed {
        r.search = Search {
            query: typed.into(),
            due: (!typed.is_empty()).then_some(now + PAUSE),
            ticket: r.search.ticket + 1,
            busy: !typed.is_empty(),
            ..Search::default()
        };
        r.bump();
    }
    let Some(due) = r.search.due else {
        return changed;
    };
    if now < due {
        tx.wake_at(due);
        return changed;
    }
    r.search.due = None;
    let ticket = r.search.ticket;
    let (client, name) = (client.clone(), typed.to_owned());
    s.jobs.run(
        move || client.find_titles(&name, None, 1),
        move |s, result, tx| {
            let search = &mut s.requests.search;
            if search.ticket != ticket {
                return;
            }
            search.busy = false;
            search.failed = result.is_err();
            match result {
                Ok(page) => {
                    search.more = page.next.is_some();
                    search.found = page.titles;
                    search.found.retain(|title| !title.available);
                }
                Err(reason @ (Error::Expired | Error::Locked)) => online::error(s, reason, tx),
                Err(reason) => ask_again_after(s, &reason),
            }
            s.requests.bump();
        },
    );
    changed
}

/// Runs a search that failed again.
pub fn retry_search(s: &mut State) {
    let search = &mut s.requests.search;
    if search.failed {
        search.query.clear();
    }
}

/// Asks for a title. `None` for the seasons leaves the choice to the server.
pub fn create(s: &mut State, media: Media, id: i64, seasons: Option<Vec<u32>>) {
    // Silo reads an empty choice as every season.
    if seasons.as_ref().is_some_and(Vec::is_empty) {
        return;
    }
    let r = &s.requests;
    let new = if let Some(detail) = r.title(media, id) {
        NewRequest::from(detail)
    } else if let Some(own) = r.own(media, id) {
        NewRequest::from(own)
    } else if let Some(card) = r.seed(media, id) {
        NewRequest::from(card)
    } else {
        return;
    };
    let new = new.seasons(seasons.filter(|_| media == Media::Series));
    write(
        s,
        (media, id),
        Write::Create,
        move |client| client.create_request(&new),
        |s, made, tx| {
            let toast = match made.stage {
                Stage::Failed => Toast::error(tr("requests.failed_long")),
                Stage::Pending => Toast::ok(tr("requests.sent_pending")),
                _ => Toast::ok(tr("requests.sent")),
            };
            s.requests.adopt(made);
            s.toasts.push(toast, tx);
        },
    );
}

/// Withdraws a request nothing was sent for yet.
pub fn cancel(s: &mut State, id: &str) {
    let Some(title) = s.requests.title_of(id) else {
        return;
    };
    let id = id.to_owned();
    write(
        s,
        title,
        Write::Cancel,
        move |client| client.cancel_request(&id),
        |s, cancelled, tx| {
            s.requests.adopt(cancelled);
            s.toasts.push(Toast::ok(tr("requests.withdrawn")), tx);
        },
    );
}

/// Deletes a failed request that brought nothing.
pub fn remove(s: &mut State, id: &str) {
    let Some(title) = s.requests.title_of(id) else {
        return;
    };
    let id = id.to_owned();
    let gone = id.clone();
    write(
        s,
        title,
        Write::Remove,
        move |client| client.remove_request(&id),
        move |s, (), tx| {
            let mut mine = std::mem::take(&mut s.requests.mine);
            mine.retain(|r| r.id != gone);
            s.requests.set_mine(mine);
            s.toasts.push(Toast::ok(tr("requests.removed")), tx);
        },
    );
}

/// Has the server tell this profile when a title somebody else asked for is there, or not.
pub fn follow(s: &mut State, media: Media, id: i64, on: bool) {
    let title = (media, id);
    write(
        s,
        title,
        Write::Follow,
        move |client| {
            if on {
                client.follow_title(media, id).map(Some)
            } else {
                client.unfollow_title(media, id).map(|()| None)
            }
        },
        move |s, state: Option<Asked>, tx| {
            s.requests.patch(title, |card| match &state {
                Some(asked) => card.request = asked.clone(),
                None => card.request.following = false,
            });
            let message = if on {
                tr("requests.following")
            } else {
                tr("requests.unfollowed")
            };
            s.toasts.push(Toast::ok(message), tx);
        },
    );
}

/// Sends a write once and changes what is on screen only when the server has answered.
fn write<T: Send + 'static>(
    s: &mut State,
    title: Key,
    kind: Write,
    send: impl FnOnce(&Client) -> Result<T> + Send + 'static,
    done: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
) {
    let Some(client) = s.client.clone() else {
        return;
    };
    if s.requests.busy(title.0, title.1) {
        return;
    }
    s.requests.writes.insert(title, kind);
    s.requests.bump();
    s.jobs.run(
        move || send(&client),
        move |s, result, tx| {
            s.requests.writes.remove(&title);
            s.requests.bump();
            reread(s, title);
            match result {
                Ok(answer) => done(s, answer, tx),
                Err(reason) => refused(s, title, reason, tx),
            }
        },
    );
}

fn refused(s: &mut State, title: Key, reason: Error, tx: &mut Tx) {
    ask_again_after(s, &reason);
    match reason {
        // It has moved on, and the page says where to as soon as it is read again.
        Error::Rejected(Rejection::RequestConflict) => {
            let card = s.requests.card(title.0, title.1);
            s.requests.puzzled = card.map(|card| (title, card.request.clone()));
            return;
        }
        Error::Rejected(Rejection::RequestUnconfirmed) => {
            let mark = s.requests.mark(title);
            let until = tx.clock() + HOLD;
            s.requests.held.insert(title, Hold { until, mark });
        }
        _ => {}
    }
    online::error(s, reason, tx);
}

#[cfg(test)]
mod sample;
#[cfg(test)]
mod tests;
