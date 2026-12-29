//! The catalogue: everything the client knows, and the questions a screen asks of it.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::{
    Availability, Badge, Date, Id, Item, Kind, Library, LibraryKind, LibraryQuery, MOVIES,
    MediaVersion, Production, Profile, SHOWS, Section, SortBy, SortOrder, Span, TimeOfDay,
};

/// Everything Lumen knows about one server for one profile. Owns the data and answers what a
/// view asks, so a view never joins ids itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalog {
    libraries: Vec<Library>,
    /// Films and series across the libraries, and the parts of them each library holds. See
    /// [`Span`].
    spans: Vec<Library>,
    /// Lists opened from credits, never destinations in the header.
    productions: HashMap<Id, Library>,
    items: Vec<Item>,
    index: HashMap<Id, usize>,
    /// Secondary indices so lookups never scan the whole catalogue.
    seasons_by_series: HashMap<Id, Vec<usize>>,
    episodes_by_season: HashMap<Id, Vec<usize>>,
    episodes_by_series: HashMap<Id, Vec<usize>>,
    top_level_by_library: HashMap<Id, Vec<usize>>,
    top_level: Vec<usize>,
    sections: Vec<Section>,
    /// The same title may appear in multiple libraries or saved lists.
    pages: HashMap<Id, HashSet<Id>>,
    pub revision: u64,
    /// Monotonic counter bumped on every catalogue mutation so views can cache derived queries.
    change_seq: u64,
    profiles: Vec<Profile>,
    active_profile: usize,
    /// The wall clock, for "Ends at 22:14". Fixed in fixtures so renders do not drift.
    pub now: TimeOfDay,
}

/// One home row with its items resolved, in the server's order.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeSection<'a> {
    pub section: &'a Section,
    pub items: Vec<&'a Item>,
}

/// Whether a library of `kind` can hold what the list `list` shows.
fn provides(kind: &LibraryKind, list: &str) -> bool {
    match kind {
        LibraryKind::Movies => list == MOVIES,
        LibraryKind::Series => list == SHOWS,
        LibraryKind::Mixed => true,
        _ => false,
    }
}

/// The lists that span `libraries`. One that a single library fills has no parts.
fn spans(libraries: &[Library]) -> Vec<Library> {
    let mut out = Vec::new();
    for (list, name, kind) in [
        (MOVIES, "Movies", LibraryKind::Movies),
        (SHOWS, "Shows", LibraryKind::Series),
    ] {
        // The two personal lists are not libraries, though they look like some.
        let from: Vec<&Library> = libraries
            .iter()
            .filter(|lib| !lib.id.starts_with("lumen:") && provides(&lib.kind, list))
            .collect();
        if from.is_empty() {
            continue;
        }
        out.push(Library {
            id: list.to_owned(),
            name: name.to_owned(),
            kind: kind.clone(),
            sort_order: 0,
            total_count: 0,
        });
        if from.len() > 1 {
            out.extend(from.into_iter().map(|lib| Library {
                id: Span::part(list, &lib.id),
                name: lib.name.clone(),
                kind: kind.clone(),
                sort_order: lib.sort_order,
                total_count: 0,
            }));
        }
    }
    out
}

impl Catalog {
    /// Builds a catalogue. Libraries are put in server order. Series and season roll-ups,
    /// `unplayed_count` and `watched_count`, are counted from the episodes when the catalogue
    /// holds any for them, and kept as the server sent them otherwise.
    pub fn new(
        mut libraries: Vec<Library>,
        items: Vec<Item>,
        sections: Vec<Section>,
        profiles: Vec<Profile>,
    ) -> Self {
        libraries.sort_by_key(|l| l.sort_order);
        let index = items
            .iter()
            .enumerate()
            .map(|(i, item)| (item.id.clone(), i))
            .collect();
        let active_profile = profiles.iter().position(|p| p.is_primary).unwrap_or(0);
        let mut catalog = Catalog {
            spans: spans(&libraries),
            productions: HashMap::new(),
            libraries,
            items,
            index,
            seasons_by_series: HashMap::new(),
            episodes_by_season: HashMap::new(),
            episodes_by_series: HashMap::new(),
            top_level_by_library: HashMap::new(),
            top_level: Vec::new(),
            sections,
            pages: HashMap::new(),
            revision: 0,
            change_seq: 1,
            profiles,
            active_profile,
            now: TimeOfDay::new(21, 56),
        };
        for pos in 0..catalog.items.len() {
            catalog.index_item(pos);
        }
        catalog.roll_up();
        catalog
    }

    /// Monotonic version counter bumped on every mutation to items, libraries, pages, or sections.
    pub fn change_seq(&self) -> u64 {
        self.change_seq
    }

    fn bump(&mut self) {
        self.change_seq = self.change_seq.wrapping_add(1);
    }

    fn push_unique(map: &mut HashMap<Id, Vec<usize>>, key: &str, pos: usize) {
        let bucket = match map.get_mut(key) {
            Some(b) => b,
            None => map.entry(key.to_owned()).or_default(),
        };
        if !bucket.contains(&pos) {
            bucket.push(pos);
        }
    }

    fn remove_pos(map: &mut HashMap<Id, Vec<usize>>, key: &str, pos: usize) {
        if let Some(bucket) = map.get_mut(key)
            && let Some(i) = bucket.iter().position(|&p| p == pos)
        {
            bucket.swap_remove(i);
        }
    }

    fn index_item(&mut self, pos: usize) {
        let item = &self.items[pos];
        let kind = item.kind;
        if kind.is_top_level() {
            if !self.top_level.contains(&pos) {
                self.top_level.push(pos);
            }
            if !item.library_id.is_empty() {
                let lib = item.library_id.clone();
                Self::push_unique(&mut self.top_level_by_library, &lib, pos);
            }
        } else if kind == Kind::Season {
            if let Some(series) = item.series_id.clone() {
                Self::push_unique(&mut self.seasons_by_series, &series, pos);
            }
        } else if kind == Kind::Episode {
            if let Some(season) = item.season_id.clone() {
                Self::push_unique(&mut self.episodes_by_season, &season, pos);
            }
            if let Some(series) = item.series_id.clone() {
                Self::push_unique(&mut self.episodes_by_series, &series, pos);
            }
        }
    }

    fn deindex_item(&mut self, pos: usize) {
        let item = &self.items[pos];
        let kind = item.kind;
        if kind.is_top_level() {
            if let Some(i) = self.top_level.iter().position(|&p| p == pos) {
                self.top_level.swap_remove(i);
            }
            if !item.library_id.is_empty() {
                let lib = item.library_id.clone();
                Self::remove_pos(&mut self.top_level_by_library, &lib, pos);
            }
        } else if kind == Kind::Season {
            if let Some(series) = item.series_id.clone() {
                Self::remove_pos(&mut self.seasons_by_series, &series, pos);
            }
        } else if kind == Kind::Episode {
            if let Some(season) = item.season_id.clone() {
                Self::remove_pos(&mut self.episodes_by_season, &season, pos);
            }
            if let Some(series) = item.series_id.clone() {
                Self::remove_pos(&mut self.episodes_by_series, &series, pos);
            }
        }
    }

    pub fn replace_home(
        &mut self,
        mut libraries: Vec<Library>,
        sections: Vec<Section>,
        cards: Vec<Item>,
    ) {
        libraries.sort_by_key(|l| l.sort_order);
        let mut spans = spans(&libraries);
        for lib in libraries.iter_mut().chain(&mut spans) {
            if let Some(old) = self.library(&lib.id) {
                lib.total_count = old.total_count;
            }
        }
        self.libraries = libraries;
        self.spans = spans;
        self.sections.clear();
        self.finish_home(sections, cards);
    }

    /// Each batch supplies the complete row order but only its new cards.
    /// Keep active resume points when a later row repeats a title.
    pub fn finish_home(&mut self, sections: Vec<Section>, mut cards: Vec<Item>) {
        let continuing: HashSet<_> = self
            .sections
            .iter()
            .flat_map(|row| &row.item_ids)
            .filter(|id| self.item(id).is_some_and(Item::is_in_progress))
            .cloned()
            .collect();
        self.sections = sections;
        self.revision = self.revision.wrapping_add(1);
        self.bump();
        // A recently-added card can repeat a Continue Watching title without
        // its position. Keep the richer card from this response, even when
        // the shelf order changes. A later response can still clear progress.
        // The layout order lives in the sections' item_ids.
        cards.sort_by_key(|card| (card.is_in_progress(), card.user.progress_updated_at));
        for card in cards {
            if !continuing.contains(&card.id) || card.is_in_progress() {
                self.insert(card, false);
            }
        }
    }

    /// Keep library membership separate from the shared item records.
    /// On refresh the new list becomes visible only once it is complete.
    pub fn append_page(&mut self, library: &str, ids: Vec<Id>, total: Option<u32>, first: bool) {
        let page = self.pages.entry(library.into()).or_default();
        if first {
            page.clear();
        }
        page.extend(ids);
        let mut lists = self.libraries.iter_mut().chain(&mut self.spans);
        if let Some(lib) = lists
            .find(|l| l.id == library)
            .or_else(|| self.productions.get_mut(library))
        {
            lib.total_count = total.unwrap_or(lib.total_count).max(page.len() as u32);
        }
        self.bump();
    }

    /// Keep rich details, episode links, and large artwork when smaller
    /// representations of a title arrive later. Progress always comes from
    /// the current profile.
    pub fn insert(&mut self, mut item: Item, detailed: bool) {
        self.bump();
        if let Some(&pos) = self.index.get(&item.id) {
            let old = &self.items[pos];
            let key_changed = old.kind != item.kind
                || (!item.library_id.is_empty() && old.library_id != item.library_id)
                || (item.series_id.is_some() && old.series_id != item.series_id)
                || (item.season_id.is_some() && old.season_id != item.season_id);
            if key_changed {
                self.deindex_item(pos);
            }
            let old = &mut self.items[pos];
            if detailed {
                if item.library_id.is_empty() {
                    item.library_id.clone_from(&old.library_id);
                }
                item.season_id = item.season_id.or_else(|| old.season_id.clone());
                item.series_id = item.series_id.or_else(|| old.series_id.clone());
                item.series_title = item.series_title.or_else(|| old.series_title.clone());
                item.tmdb_id = item.tmdb_id.or(old.tmdb_id);
                item.original_language = item
                    .original_language
                    .or_else(|| old.original_language.clone());
                if item.card_quality.is_empty() {
                    item.card_quality.clone_from(&old.card_quality);
                }
                if item.poster.remote.is_none() {
                    item.poster = old.poster.clone();
                }
                if item.backdrop.remote.is_none() {
                    item.backdrop = old.backdrop.clone();
                }
                if item.still.is_none() {
                    item.still.clone_from(&old.still);
                }
                *old = item;
            } else {
                if old.library_id.is_empty() {
                    old.library_id = item.library_id;
                }
                if !item.card_quality.is_empty() {
                    old.card_quality = item.card_quality;
                }
                if old.versions.is_empty() && old.cast.is_empty() && old.crew.is_empty() {
                    if item.poster.remote.is_some() {
                        old.poster = item.poster;
                    }
                    if item.backdrop.remote.is_some() && old.backdrop.remote.is_none() {
                        old.backdrop = item.backdrop;
                    }
                    if !item.summary_badges.is_empty() {
                        old.summary_badges = item.summary_badges;
                    }
                    if item.added_at != Date::new(2000, 1, 1) {
                        old.added_at = item.added_at;
                    }
                }
                if item.play_content_id.is_some() {
                    old.play_content_id = item.play_content_id;
                }
                old.runtime_seconds = item.runtime_seconds.or(old.runtime_seconds);
                old.original_language = item
                    .original_language
                    .or_else(|| old.original_language.take());
                old.user = item.user;
            }
            if key_changed {
                self.index_item(pos);
            }
        } else {
            let pos = self.items.len();
            self.index.insert(item.id.clone(), pos);
            self.items.push(item);
            self.index_item(pos);
        }
    }

    /// A watch response describes the media and resume point, not the
    /// complete cast, shelf membership or favourite/watchlist state.
    pub fn merge_watch(&mut self, item: Item) {
        if let Some(&pos) = self.index.get(&item.id) {
            self.bump();
            let series_changed =
                item.series_id.is_some() && self.items[pos].series_id != item.series_id;
            if series_changed {
                self.deindex_item(pos);
            }
            let old = &mut self.items[pos];
            old.series_id = item.series_id.or_else(|| old.series_id.take());
            old.series_title = item.series_title.or_else(|| old.series_title.take());
            old.season_number = item.season_number.or(old.season_number);
            old.episode_number = item.episode_number.or(old.episode_number);
            old.versions = item.versions;
            old.runtime_seconds = item.runtime_seconds.or(old.runtime_seconds);
            old.user.position_seconds = item.user.position_seconds;
            old.user.played = item.user.played;
            if series_changed {
                self.index_item(pos);
            }
        } else {
            self.insert(item, true);
        }
    }

    fn roll_up(&mut self) {
        let mut counts: HashMap<Id, (u32, u32)> = HashMap::new();
        for ep in self.items.iter().filter(|i| i.kind == Kind::Episode) {
            if ep.availability != Availability::Available {
                continue;
            }
            for owner in [&ep.series_id, &ep.season_id].into_iter().flatten() {
                let entry = counts.entry(owner.clone()).or_default();
                if ep.user.played {
                    entry.1 += 1;
                } else {
                    entry.0 += 1;
                }
            }
        }
        for item in &mut self.items {
            if let Some(&(unplayed, watched)) = counts.get(&item.id) {
                item.user.unplayed_count = Some(unplayed);
                item.user.watched_count = Some(watched);
                item.user.played = unplayed == 0 && watched > 0;
            }
        }
    }

    /// Every library, in the server's order.
    pub fn libraries(&self) -> &[Library] {
        &self.libraries
    }

    pub fn library(&self, id: &str) -> Option<&Library> {
        self.libraries
            .iter()
            .chain(&self.spans)
            .find(|l| l.id == id)
            .or_else(|| self.productions.get(id))
    }

    /// Keep a separate grid and count for each studio or network the viewer opens.
    pub fn production_list(&mut self, kind: Production, name: &str) -> Id {
        let id = kind.list(name);
        if let std::collections::hash_map::Entry::Vacant(slot) = self.productions.entry(id.clone())
        {
            slot.insert(Library {
                id: id.clone(),
                name: name.to_owned(),
                kind: LibraryKind::Mixed,
                sort_order: 0,
                total_count: 0,
            });
            self.bump();
        }
        id
    }

    /// The libraries that fill `list`, one of [`MOVIES`] and [`SHOWS`], when it has several.
    /// Their ids are those of the parts.
    pub fn parts(&self, list: &str) -> impl Iterator<Item = &Library> {
        self.spans.iter().filter(move |lib| {
            lib.id
                .strip_prefix(list)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// The top-level items of a library or of a list that spans some. `None` when nothing is
    /// known about it.
    fn members(&self, library_id: &str) -> Option<Vec<&Item>> {
        if let Some(page) = self.pages.get(library_id) {
            return Some(
                page.iter()
                    .filter_map(|id| self.item(id))
                    .filter(|i| i.kind.is_top_level())
                    .collect(),
            );
        }
        if let Some((kind, name)) = Production::parse(library_id) {
            let items = self.top_level.iter().map(|&i| &self.items[i]);
            return Some(
                items
                    .filter(|item| {
                        let names = match kind {
                            Production::Studio => &item.studios,
                            Production::Network => &item.networks,
                        };
                        names.iter().any(|n| n.trim() == name)
                    })
                    .collect(),
            );
        }
        let Some(span) = Span::parse(library_id) else {
            let indices = self.top_level_by_library.get(library_id)?;
            return Some(indices.iter().map(|&i| &self.items[i]).collect());
        };
        let held = |i: &&Item| {
            i.kind == span.kind && span.library.is_none_or(|library| i.library_id == library)
        };
        let items = self.top_level.iter().map(|&i| &self.items[i]);
        Some(items.filter(held).collect())
    }

    /// Every item, in no particular order.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Any item by id: a film, a series, a season or an episode.
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.index.get(id).map(|&i| &self.items[i])
    }

    /// An item to change in place, such as its watched mark or its position. A real client
    /// sends the change to Silo and applies the answer. The sample catalogue only changes here.
    fn mutable_item(&mut self, id: &str) -> Option<&mut Item> {
        let pos = *self.index.get(id)?;
        self.bump();
        Some(&mut self.items[pos])
    }

    /// Only fixture builders and tests may edit arbitrary fields.
    #[cfg(feature = "test-support")]
    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.mutable_item(id)
    }

    pub fn user_mut(&mut self, id: &str) -> Option<&mut super::UserData> {
        Some(&mut self.mutable_item(id)?.user)
    }

    pub fn select_version(&mut self, id: &str, index: usize) -> Option<Id> {
        let item = self.mutable_item(id)?;
        let file = item.versions.get(index)?.file_id.clone();
        item.versions.swap(0, index);
        Some(file)
    }

    /// Keep a playing item's active track inventory while updating its episode links.
    pub fn update_episode_links(&mut self, episode: &Item) {
        let Some(&pos) = self.index.get(&episode.id) else {
            return;
        };
        self.deindex_item(pos);
        let item = &mut self.items[pos];
        item.season_id.clone_from(&episode.season_id);
        item.series_id.clone_from(&episode.series_id);
        item.series_title.clone_from(&episode.series_title);
        self.index_item(pos);
        self.bump();
    }

    /// A mark on a season or series applies to all of its available episodes.
    /// The authoritative rollups arrive with the refreshed detail.
    pub fn mark_group(&mut self, id: &str, played: bool) {
        self.bump();
        let mut targets: Vec<usize> = Vec::new();
        if let Some(&pos) = self.index.get(id) {
            targets.push(pos);
        }
        if let Some(seasons) = self.seasons_by_series.get(id) {
            targets.extend_from_slice(seasons);
        }
        if let Some(eps) = self.episodes_by_series.get(id) {
            targets.extend_from_slice(eps);
        }
        if let Some(eps) = self.episodes_by_season.get(id) {
            targets.extend_from_slice(eps);
        }
        targets.sort_unstable();
        targets.dedup();
        for pos in targets {
            let item = &mut self.items[pos];
            if item.availability == Availability::Available {
                item.user.played = played;
                item.user.position_seconds = None;
                if let (Some(a), Some(b)) = (item.user.unplayed_count, item.user.watched_count) {
                    item.user.unplayed_count = Some(if played { 0 } else { a.saturating_add(b) });
                    item.user.watched_count = Some(if played { a.saturating_add(b) } else { 0 });
                }
            }
        }
    }

    /// Marks items played or not and forgets where they stopped. The counts on their series
    /// and seasons follow.
    pub fn set_played(&mut self, ids: &[Id], played: bool) {
        for id in ids {
            if let Some(item) = self.mutable_item(id) {
                item.user.played = played;
                item.user.position_seconds = None;
            }
        }
        self.roll_up();
    }

    /// Records where playback of an item stopped, as Silo does after a stop. `played` ends the
    /// item and drops its resume point. Otherwise `position_seconds` becomes the resume point,
    /// and a position of zero clears it. The change is stamped newest, so Continue watching
    /// lists the item first. The counts on its series and season follow.
    pub fn set_progress(&mut self, id: &str, position_seconds: u32, played: bool) {
        let stamp = self
            .items
            .iter()
            .filter_map(|i| i.user.progress_updated_at)
            .max()
            .map_or(1, |newest| newest + 1);
        let Some(item) = self.mutable_item(id) else {
            return;
        };
        if played {
            item.user.played = true;
            item.user.position_seconds = None;
        } else if position_seconds > 0 {
            item.user.played = false;
            item.user.position_seconds = Some(position_seconds);
        } else {
            item.user.position_seconds = None;
        }
        item.user.progress_updated_at = Some(stamp);
        self.roll_up();
    }

    /// The home rows with their items, in the server's order. A row whose items all fail to
    /// resolve is left out, as Silo asks of clients.
    pub fn home(&self) -> Vec<HomeSection<'_>> {
        self.sections
            .iter()
            .map(|section| HomeSection {
                section,
                items: section
                    .item_ids
                    .iter()
                    .filter_map(|id| self.item(id))
                    .collect(),
            })
            .filter(|s| !s.items.is_empty())
            .collect()
    }

    /// The raw home rows, items unresolved.
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The series an episode or a season belongs to.
    pub fn series_of(&self, item: &Item) -> Option<&Item> {
        self.item(item.series_id.as_deref()?)
    }

    /// The seasons of a series: season 1 upwards, then the specials.
    pub fn seasons(&self, series_id: &str) -> Vec<&Item> {
        let Some(indices) = self.seasons_by_series.get(series_id) else {
            return Vec::new();
        };
        let mut out: Vec<&Item> = indices.iter().map(|&i| &self.items[i]).collect();
        out.sort_by_key(|s| match s.season_number {
            Some(0) | None => u32::MAX,
            Some(n) => n,
        });
        out
    }

    /// One season of a series by number. 0 is the specials.
    pub fn season(&self, series_id: &str, number: u32) -> Option<&Item> {
        self.seasons(series_id)
            .into_iter()
            .find(|s| s.season_number == Some(number))
    }

    /// How many seasons a series has, not counting the specials. "3 seasons".
    pub fn season_count(&self, series_id: &str) -> u32 {
        self.seasons_by_series.get(series_id).map_or(0, |indices| {
            indices
                .iter()
                .filter(|&&i| self.items[i].season_number.is_some_and(|n| n > 0))
                .count() as u32
        })
    }

    /// The episodes of a season in order, upcoming and missing ones included.
    pub fn episodes(&self, season_id: &str) -> Vec<&Item> {
        let Some(indices) = self.episodes_by_season.get(season_id) else {
            return Vec::new();
        };
        let mut out: Vec<&Item> = indices.iter().map(|&i| &self.items[i]).collect();
        out.sort_by_key(|e| e.episode_number.unwrap_or(u32::MAX));
        out
    }

    /// Every episode of a series in viewing order, specials left out.
    pub fn series_episodes(&self, series_id: &str) -> Vec<&Item> {
        let Some(indices) = self.episodes_by_series.get(series_id) else {
            return Vec::new();
        };
        let mut out: Vec<&Item> = indices
            .iter()
            .map(|&i| &self.items[i])
            .filter(|i| i.season_number.is_some_and(|n| n > 0))
            .collect();
        out.sort_by_key(|e| (e.season_number, e.episode_number));
        out
    }

    /// The available episodes of a season and how many of them are played. Feeds
    /// `format::season_progress`, "8 episodes, 6 watched".
    pub fn season_tally(&self, season_id: &str) -> (u32, u32) {
        let Some(indices) = self.episodes_by_season.get(season_id) else {
            return (0, 0);
        };
        let mut total = 0u32;
        let mut watched = 0u32;
        for &i in indices {
            let e = &self.items[i];
            if e.availability == Availability::Available {
                total += 1;
                if e.is_played() {
                    watched += 1;
                }
            }
        }
        (total, watched)
    }

    /// The episode to play next for a series: the one in progress, else the one after the
    /// last finished, else the first not played. `None` when everything is played.
    pub fn next_up(&self, series_id: &str) -> Option<&Item> {
        let eps = self.series_episodes(series_id);
        let playable = |e: &Item| e.availability == Availability::Available;
        if let Some(current) = eps
            .iter()
            .filter(|e| playable(e) && e.is_in_progress())
            .max_by_key(|e| e.user.progress_updated_at)
        {
            return Some(current);
        }
        let last_done = eps
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_played())
            .max_by_key(|(_, e)| e.user.progress_updated_at)
            .map(|(i, _)| i);
        let from = last_done.map_or(0, |i| i + 1);
        eps[from..]
            .iter()
            .find(|e| playable(e) && !e.is_played())
            .or_else(|| eps.iter().find(|e| playable(e) && !e.is_played()))
            .copied()
    }

    /// What the profile is part way through, latest first: films and books in progress, and
    /// for each series the episode in progress or the next one after a finished episode.
    pub fn continue_watching(&self) -> Vec<&Item> {
        if self.revision > 0 {
            return self
                .sections
                .iter()
                .filter(|s| s.section_type == super::SectionType::ContinueWatching)
                .flat_map(|s| s.item_ids.iter().filter_map(|id| self.item(id)))
                .collect();
        }
        let mut out: Vec<(i64, &Item)> = Vec::new();
        for &pos in &self.top_level {
            let item = &self.items[pos];
            match item.kind {
                Kind::Season | Kind::Episode => {}
                Kind::Series => {
                    let eps = self.series_episodes(&item.id);
                    let started = eps.iter().filter_map(|e| {
                        (e.is_played() || e.is_in_progress())
                            .then_some(e.user.progress_updated_at)
                            .flatten()
                    });
                    let Some(stamp) = started.max() else { continue };
                    let Some(next) = self.next_up(&item.id) else {
                        continue;
                    };
                    // A finished season with nothing after it is not "continuing".
                    if next.is_in_progress() || eps.iter().any(|e| e.is_played()) {
                        out.push((stamp, next));
                    }
                }
                _ => {
                    if item.is_in_progress() {
                        out.push((item.user.progress_updated_at.unwrap_or(0), item));
                    }
                }
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.0));
        out.into_iter().map(|(_, i)| i).collect()
    }

    /// True when the library has at least one top-level item, without sorting.
    pub fn has_library_items(&self, library_id: &str) -> bool {
        self.members(library_id)
            .is_some_and(|items| !items.is_empty())
    }

    /// The top-level items of a library, filtered and sorted. Seasons and episodes never show
    /// in a grid.
    pub fn library_items(&self, library_id: &str, query: &LibraryQuery) -> Vec<&Item> {
        let mut out = self.members(library_id).unwrap_or_default();
        out.retain(|i| query.filter.matches(i));
        let desc = query.order == SortOrder::Descending;
        // Missing values sort last in both directions.
        fn opt<T: PartialOrd>(a: Option<T>, b: Option<T>, desc: bool) -> Ordering {
            match (a, b) {
                (Some(a), Some(b)) => {
                    let o = a.partial_cmp(&b).unwrap_or(Ordering::Equal);
                    if desc { o.reverse() } else { o }
                }
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
        let by_title = |a: &&Item, b: &&Item| {
            a.sort_title_lower
                .cmp(&b.sort_title_lower)
                .then_with(|| a.id.cmp(&b.id))
        };
        match query.sort {
            SortBy::DateAdded => out.sort_unstable_by(|a, b| {
                opt(Some(a.added_at), Some(b.added_at), desc).then_with(|| by_title(a, b))
            }),
            SortBy::Title => out.sort_unstable_by(|a, b| {
                let o = by_title(a, b);
                if desc { o.reverse() } else { o }
            }),
            SortBy::ReleaseDate => out.sort_unstable_by(|a, b| {
                let key = |i: &Item| i.release_date.or(i.year.map(|y| Date::new(y, 1, 1)));
                opt(key(a), key(b), desc).then_with(|| by_title(a, b))
            }),
            SortBy::Rating => out.sort_unstable_by(|a, b| {
                opt(a.rating(), b.rating(), desc).then_with(|| by_title(a, b))
            }),
            SortBy::Runtime => out.sort_unstable_by(|a, b| {
                opt(a.duration_seconds(), b.duration_seconds(), desc).then_with(|| by_title(a, b))
            }),
            SortBy::Random => out.sort_unstable_by_key(|i| shuffle_key(&i.id, query.seed)),
        }
        out
    }

    /// The genres in a library, for the Genre chip, sorted.
    pub fn genres(&self, library_id: &str) -> Vec<&str> {
        self.values(library_id, |i| i.genres.iter())
    }

    /// The age ratings in a library, the lowest age of a system first.
    pub fn content_ratings(&self, library_id: &str) -> Vec<&str> {
        let mut out = self.values(library_id, |i| i.content_rating.iter());
        // "FSK 6" comes before "FSK 12".
        out.sort_by_key(|rating| {
            let digits = rating.find(|c: char| c.is_ascii_digit());
            let (system, age) = rating.split_at(digits.unwrap_or(rating.len()));
            let end = age.find(|c: char| !c.is_ascii_digit());
            let (age, rest) = age.split_at(end.unwrap_or(age.len()));
            (system, age.parse::<u32>().ok(), rest)
        });
        out
    }

    /// The codes of the languages a library's titles were made in.
    pub fn original_languages(&self, library_id: &str) -> Vec<&str> {
        self.values(library_id, |i| i.original_language.iter())
    }

    /// Everything `of` finds in the items of a library, each once.
    fn values<'a, I: Iterator<Item = &'a String>>(
        &'a self,
        library_id: &str,
        of: impl Fn(&'a Item) -> I,
    ) -> Vec<&'a str> {
        let items = self.members(library_id).unwrap_or_default();
        let mut out: Vec<&str> = items.into_iter().flat_map(of).map(String::as_str).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The earliest and latest year in a library, for the Year chip.
    pub fn year_span(&self, library_id: &str) -> Option<(u16, u16)> {
        let (lo, hi) = self
            .members(library_id)?
            .into_iter()
            .filter_map(|i| i.year)
            .fold((u16::MAX, 0), |(lo, hi), y| (lo.min(y), hi.max(y)));
        (hi > 0).then_some((lo, hi))
    }

    /// Top-level items whose title contains the text, case blind, for the search field.
    pub fn search(&self, text: &str) -> Vec<&Item> {
        let needle = text.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<&Item> = self
            .top_level
            .iter()
            .map(|&i| &self.items[i])
            .filter(|i| i.title_lower.contains(&needle))
            .collect();
        out.sort_unstable_by(|a, b| a.sort_title.cmp(&b.sort_title));
        out
    }

    /// The version a page describes under "Your version". For a series or a season, the
    /// version of the episode to play next, else of its first episode.
    pub fn version<'a>(&'a self, item: &'a Item) -> Option<&'a MediaVersion> {
        self.playable(item)?.versions.first()
    }

    /// The technical badges for a page or a tile. A series takes them from the episode it
    /// would play, as Silo's `effective_version_*` fields do.
    pub fn badges(&self, item: &Item) -> Vec<Badge> {
        self.version(item)
            .map(MediaVersion::badges)
            .unwrap_or_else(|| item.summary_badges.clone())
    }

    pub fn play_id(&self, item: &Item) -> Option<Id> {
        if !item.kind.is_video() || item.availability != Availability::Available {
            return None;
        }
        item.play_content_id
            .clone()
            .or_else(|| self.playable(item).map(|p| p.id.clone()))
    }

    /// What pressing play on an item plays: the item itself, or for a series or a season the
    /// next episode, else the first.
    pub fn playable<'a>(&'a self, item: &'a Item) -> Option<&'a Item> {
        if let Some(chosen) = &item.play_content_id
            && let Some(target) = self.item(chosen)
        {
            return Some(target);
        }
        match item.kind {
            Kind::Series => self
                .next_up(&item.id)
                .or_else(|| self.series_episodes(&item.id).into_iter().next()),
            Kind::Season => {
                let eps = self.episodes(&item.id);
                let available = |e: &Item| e.availability == Availability::Available;
                eps.iter()
                    .find(|e| available(e) && !e.is_played())
                    .or_else(|| eps.iter().find(|e| available(e)))
                    .copied()
            }
            _ => Some(item),
        }
    }

    /// Every profile on the account.
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    /// The profile in use.
    pub fn profile(&self) -> Option<&Profile> {
        self.profiles.get(self.active_profile)
    }

    /// Switches to another profile by id. Returns false when no profile has that id.
    pub fn set_profile(&mut self, id: &str) -> bool {
        match self.profiles.iter().position(|p| p.id == id) {
            Some(i) => {
                self.active_profile = i;
                self.bump();
                true
            }
            None => false,
        }
    }
}

/// A stable shuffle position for an id under a seed: FNV-1a over both.
fn shuffle_key(id: &str, seed: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ seed;
    for b in id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
