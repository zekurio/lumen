//! Silo's aggregate Home can discard an entire recommendation row after
//! comparing it with the tail of a long library row. Read the ordered layout
//! and each row's own cards, as Silo's web client does.
use std::collections::{HashMap, HashSet, VecDeque};

use serde::Deserialize;

use super::{Artwork, Card, Client, Error, Result, Rows};
use crate::model::{Id, Item, Library, LibraryKind, Section, SectionType};

const WIDTHS: &[(&str, &str)] = &[("poster_width", "320"), ("backdrop_width", "1280")];
// Silo's standard two pages of posters. Cards further back remain scrollable
// but do not displace recommendations on another row's first two pages.
const FIRST_CARDS: usize = 20;

#[derive(Deserialize)]
struct LibraryRow {
    id: String,
    name: String,
    r#type: String,
    sort_order: i32,
}

#[derive(Deserialize)]
struct Sections {
    sections: Vec<Shelf>,
}

#[derive(Deserialize)]
struct Shelf {
    id: Id,
    section_type: String,
    featured: bool,
    title: String,
    /// Absent once someone renames the row, and from servers before it.
    title_key: Option<String>,
    #[serde(default)]
    title_args: HashMap<String, String>,
    library_id: Option<Id>,
    items: Vec<Card>,
    total_count: u32,
    has_more: Option<bool>,
}

#[derive(Deserialize)]
struct Capabilities {
    include_items_max: Option<usize>,
}

#[derive(Deserialize)]
struct Layout {
    sections: Vec<Slot>,
    #[serde(default)]
    included_sections: Vec<Shelf>,
}

#[derive(Deserialize)]
struct Slot {
    id: Id,
}

#[derive(Deserialize)]
struct Recipes {
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    recipes: Vec<Recipe>,
}

#[derive(Deserialize)]
struct Recipe {
    r#type: String,
    avoid_duplicates: bool,
}

#[derive(Default)]
pub struct Home {
    pub libraries: Vec<Library>,
    pub sections: Vec<Section>,
    pub items: Vec<Item>,
    pub remaining: Option<Remaining>,
}

/// Everything needed to finish Home off the window thread, in layout order.
pub struct Remaining {
    client: Client,
    art: Artwork,
    slots: VecDeque<Slot>,
    included: HashMap<Id, Shelf>,
    avoid: HashSet<String>,
    // Retain just the original row order and IDs across the two reads. The
    // window already has the first batch of artwork and catalogue items.
    prefix: Vec<Section>,
    distinct: HashSet<Id>,
}

impl Home {
    /// As in Silo, each row gets its first two pages before the extra cards
    /// on any row. Only recipes marked avoid_duplicates drop a repeat.
    fn apply_recipes(&mut self, distinct: &HashSet<Id>) {
        if distinct.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        let mut tails = Vec::new();
        for row in &mut self.sections {
            let cards = &mut row.item_ids;
            let head = if row.section_type == SectionType::Featured {
                cards.len()
            } else {
                FIRST_CARDS.min(cards.len())
            };
            if !distinct.contains(&row.id) {
                // A library row can contain the entire catalogue. Only its
                // opening cards compete with the visible recommendations.
                seen.extend(cards[..head].iter().cloned());
                continue;
            }
            let tail = cards.split_off(head);
            cards.retain(|id| seen.insert(id.clone()));
            if !tail.is_empty() {
                tails.push((cards, tail));
            }
        }
        // Silo fills a row whose opening cards were all repeats before
        // extending any row the viewer can already browse.
        tails.sort_by_key(|(cards, _)| !cards.is_empty());
        for (cards, tail) in tails {
            cards.extend(tail.into_iter().filter(|id| seen.insert(id.clone())));
        }
        self.sections.retain(|row| !row.item_ids.is_empty());
    }

    fn push(&mut self, row: Shelf, art: &Artwork) {
        let count = row.items.len();
        let section_type = match row.section_type.as_str() {
            _ if row.featured => SectionType::Featured,
            "continue_watching" => SectionType::ContinueWatching,
            "next_up" => SectionType::NextUp,
            "recently_added" => SectionType::RecentlyAdded,
            _ => SectionType::Other(row.section_type),
        };
        let mut ids = Vec::new();
        for card in row.items {
            if let Some(item) = card.build(row.library_id.as_deref().unwrap_or_default(), art, None)
            {
                ids.push(item.id.clone());
                self.items.push(item);
            }
        }
        if ids.is_empty() {
            return;
        }
        self.sections.push(Section {
            id: row.id,
            section_type,
            title: row.title,
            title_key: row.title_key.map(|key| (key, row.title_args)),
            library_id: row.library_id,
            has_more: row.has_more.unwrap_or(row.total_count as usize > count),
            item_ids: ids,
        });
    }
}

impl Remaining {
    /// Return the prefetched rows immediately. Once any gap is reached,
    /// hand the rest to a second job without holding up the first paint.
    fn read(mut self, mut home: Home, initial: bool) -> Result<Home> {
        let mut failure = None;
        if initial {
            while let Some(slot) = self.slots.pop_front() {
                if !home.sections.is_empty() && !self.included.contains_key(&slot.id) {
                    self.slots.push_front(slot);
                    break;
                }
                let id = slot.id;
                let row = match self.included.remove(&id) {
                    Some(row) => row,
                    None => match self
                        .client
                        .get::<Shelf>(&["home", "sections", &id, "items"], WIDTHS)
                    {
                        Ok(row) if row.id == id => row,
                        Err(error @ (Error::Expired | Error::Locked)) => return Err(error),
                        result => {
                            failure = Some(result.err().unwrap_or(Error::Response));
                            continue;
                        }
                    },
                };
                if self.avoid.contains(&row.section_type) {
                    self.distinct.insert(id);
                }
                home.push(row, &self.art);
            }
        } else {
            // Fetch all remaining non-included shelves concurrently while preserving layout order.
            let slots: Vec<Slot> = self.slots.drain(..).collect();
            let mut fetched: HashMap<Id, Result<Shelf>> = HashMap::new();
            let to_fetch: Vec<Id> = slots
                .iter()
                .filter(|s| !self.included.contains_key(&s.id))
                .map(|s| s.id.clone())
                .collect();
            if to_fetch.len() <= 1 {
                for id in to_fetch {
                    let res = self
                        .client
                        .get::<Shelf>(&["home", "sections", &id, "items"], WIDTHS);
                    fetched.insert(id, res);
                }
            } else {
                let workers = to_fetch.len().min(6);
                let queue = std::sync::Mutex::new(VecDeque::from(to_fetch));
                let results = std::sync::Mutex::new(HashMap::new());
                std::thread::scope(|scope| {
                    for _ in 0..workers {
                        let client = &self.client;
                        let queue = &queue;
                        let results = &results;
                        scope.spawn(move || {
                            loop {
                                let next = queue.lock().unwrap().pop_front();
                                let Some(id) = next else { break };
                                let res = client
                                    .get::<Shelf>(&["home", "sections", &id, "items"], WIDTHS);
                                results.lock().unwrap().insert(id, res);
                            }
                        });
                    }
                });
                fetched = results.into_inner().unwrap();
            }
            for slot in slots {
                let id = slot.id;
                let row = match self.included.remove(&id) {
                    Some(row) => row,
                    None => match fetched.remove(&id).unwrap_or(Err(Error::Response)) {
                        Ok(row) if row.id == id => row,
                        Err(error @ (Error::Expired | Error::Locked)) => return Err(error),
                        result => {
                            failure = Some(result.err().unwrap_or(Error::Response));
                            continue;
                        }
                    },
                };
                if self.avoid.contains(&row.section_type) {
                    self.distinct.insert(id);
                }
                home.push(row, &self.art);
            }
        }
        if home.sections.is_empty()
            && let Some(error) = failure
        {
            return Err(error);
        }
        if self.slots.is_empty() {
            self.prefix.append(&mut home.sections);
            home.sections = self.prefix;
            home.apply_recipes(&self.distinct);
        } else {
            // The final pass needs the original IDs, before any filtering.
            self.prefix = home.sections.clone();
            home.apply_recipes(&self.distinct);
            home.remaining = Some(self);
        }
        Ok(home)
    }

    pub fn load(self) -> Result<Home> {
        self.read(Home::default(), false)
    }
}

impl Client {
    fn include_max(&self) -> Result<Option<usize>> {
        if let Some(&cached) = self.home_include_max().get() {
            return Ok(Some(cached));
        }
        match self.get::<Capabilities>(&["home", "capabilities"], &[]) {
            Ok(caps) => {
                let n = caps.include_items_max.unwrap_or_default().min(4);
                let _ = self.home_include_max().set(n);
                Ok(Some(n))
            }
            Err(error @ (Error::Expired | Error::Locked)) => Err(error),
            Err(Error::Status(404, _)) => Ok(None),
            Err(_) => Ok(Some(0)),
        }
    }

    fn layout_with_include(&self, include: usize) -> Result<Layout> {
        if include > 0 {
            let count = include.to_string();
            let mut query = WIDTHS.to_vec();
            query.push(("include_items", &count));
            match self.get(&["home", "layout"], &query) {
                Err(Error::Status(422, _)) => (),
                result => return result,
            }
        }
        self.get(&["home", "layout"], &[])
    }

    fn avoid_duplicates(&self) -> Result<HashSet<String>> {
        if let Some(cached) = self.avoid_duplicates_cache().get() {
            return Ok(cached.clone());
        }
        match self.get::<Recipes>(&["sections", "recipes"], &[]) {
            Ok(recipes) => {
                let set: HashSet<String> = recipes
                    .categories
                    .into_iter()
                    .flat_map(|group| group.recipes)
                    .filter(|r| r.avoid_duplicates)
                    .map(|r| r.r#type)
                    .collect();
                let _ = self.avoid_duplicates_cache().set(set.clone());
                Ok(set)
            }
            Err(error @ (Error::Expired | Error::Locked)) => Err(error),
            Err(Error::Status(404, _)) => {
                let _ = self.avoid_duplicates_cache().set(HashSet::new());
                Ok(HashSet::new())
            }
            // The recipe catalogue is optional. Showing the unfiltered
            // rows is preferable to treating an unknown recipe as empty.
            Err(_) => Ok(HashSet::new()),
        }
    }

    pub fn home(&self, art: &Artwork) -> Result<Home> {
        // Warm path: capabilities and recipes are cached, so fetch libraries and layout
        // concurrently in a single RTT.
        let (rows, layout, avoid) = if let (Some(&include), Some(avoid)) = (
            self.home_include_max().get(),
            self.avoid_duplicates_cache().get(),
        ) {
            let (rows, layout) = std::thread::scope(|scope| {
                let libs =
                    scope.spawn(|| self.get::<Rows<LibraryRow>>(&["user", "libraries"], &[]));
                let layout = scope.spawn(|| self.layout_with_include(include));
                (libs.join().unwrap(), layout.join().unwrap())
            });
            (rows, layout, Ok(avoid.clone()))
        } else {
            // Cold path: overlap libraries with capabilities first, then overlap layout
            // and recipes only on servers that support the layout API.
            let (rows, caps) = std::thread::scope(|scope| {
                let libs =
                    scope.spawn(|| self.get::<Rows<LibraryRow>>(&["user", "libraries"], &[]));
                let caps = scope.spawn(|| self.include_max());
                (libs.join().unwrap(), caps.join().unwrap())
            });
            match caps? {
                Some(include) => {
                    let (layout, avoid) = std::thread::scope(|scope| {
                        let layout = scope.spawn(|| self.layout_with_include(include));
                        let recipes = scope.spawn(|| self.avoid_duplicates());
                        (layout.join().unwrap(), recipes.join().unwrap())
                    });
                    (rows, layout, avoid)
                }
                None => {
                    let layout = self.layout_with_include(0);
                    let avoid = if layout.is_ok() {
                        self.avoid_duplicates()
                    } else {
                        Ok(HashSet::new())
                    };
                    (rows, layout, avoid)
                }
            }
        };
        let rows = rows?;
        let libraries = rows
            .items
            .into_iter()
            .map(|row| Library {
                id: row.id,
                name: row.name,
                kind: LibraryKind::parse(&row.r#type),
                sort_order: row.sort_order.max(0) as u32,
                total_count: 0,
            })
            .collect();
        let mut home = Home {
            libraries,
            ..Home::default()
        };
        let layout = match layout {
            Ok(layout) => layout,
            Err(Error::Status(404, _)) => {
                let rows: Sections = self.get(&["home", "sections"], WIDTHS)?;
                for row in rows.sections {
                    home.push(row, art);
                }
                return Ok(home);
            }
            Err(error) => return Err(error),
        };
        let queue = Remaining {
            client: self.clone(),
            art: art.clone(),
            slots: layout.sections.into(),
            included: layout
                .included_sections
                .into_iter()
                .map(|row| (row.id.clone(), row))
                .collect(),
            avoid: avoid?,
            prefix: Vec::new(),
            distinct: HashSet::new(),
        };
        queue.read(home, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silo::test_server::Server;
    use serde_json::{Value, json};

    fn shelf(id: &str, kind: &str, movies: &[usize]) -> Value {
        let items: Vec<_> = movies
            .iter()
            .map(|n| {
                json!({
                    "content_id": format!("film-{n}"), "type": "movie", "title": format!("Film {n}")
                })
            })
            .collect();
        json!({"id":id, "section_type":kind, "featured":false, "title":id,
                "items":items, "total_count":movies.len()})
    }

    fn home(server: &Server) -> Result<Home> {
        let client = Client::new(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        client.home(&Artwork::new(&client))
    }

    #[test]
    fn layout_orders_prefetched_and_individual_rows_and_keeps_recommendations() {
        let server = Server::new(|target, headers, _| {
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("x-profile-id: viewer")
            );
            let path = target.split('?').next().unwrap();
            let body = match path {
                "/api/v2/user/libraries" => json!({"items":[]}),
                "/api/v2/home/capabilities" => json!({"include_items_max": 3}),
                "/api/v2/home/layout" => {
                    assert!(target.contains("include_items=3"));
                    json!({"sections":[{"id":"recent"},{"id":"failed"},{"id":"trending"},
                       {"id":"empty"},{"id":"top"},{"id":"gems"}],
                       "included_sections":[shelf("trending","trending_discover",&[0,25]),
                           shelf("recent","recently_added",&(0..=23).collect::<Vec<_>>())]})
                }
                "/api/v2/sections/recipes" => json!({"categories":[{"recipes":[
                    {"type":"critically_acclaimed","avoid_duplicates":true},
                    {"type":"hidden_gems","avoid_duplicates":true}]}]}),
                "/api/v2/home/sections/failed/items" => return (503, vec![]),
                "/api/v2/home/sections/empty/items" => shelf("empty", "seasonal_themed", &[]),
                "/api/v2/home/sections/top/items" => {
                    shelf("top", "critically_acclaimed", &[0, 25, 23])
                }
                "/api/v2/home/sections/gems/items" => shelf("gems", "hidden_gems", &[23, 26]),
                _ => panic!("unexpected fetch of {path}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let page = home(&server).unwrap();
        assert_eq!(page.sections.len(), 1);
        assert_eq!(page.sections[0].id, "recent");
        assert_eq!(page.sections[0].item_ids.len(), 24);
        let rest = page.remaining.unwrap().load().unwrap();
        let rows: Vec<_> = rest.sections.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(rows, ["recent", "trending", "top", "gems"]);
        assert_eq!(rest.sections[0].item_ids, page.sections[0].item_ids);
        assert_eq!(rest.sections[1].item_ids, ["film-0", "film-25"]);
        assert_eq!(rest.sections[2].item_ids, ["film-23"]);
        assert_eq!(rest.sections[3].item_ids, ["film-26"]);
        assert!(!rest.sections[2].has_more);
    }

    #[test]
    fn a_row_with_a_title_key_reads_in_the_windows_language() {
        let client = Client::new("https://media.example.org", "device".into()).unwrap();
        let mut home = Home::default();
        let mut named = shelf("Recently added in Kino", "recently_added", &[1]);
        named["title_key"] = json!("home.section.recentlyAddedIn");
        named["title_args"] = json!({"library":"Kino"});
        for row in [named, shelf("Movie night", "picks", &[2])] {
            home.push(serde_json::from_value(row).unwrap(), &Artwork::new(&client));
        }
        let headings = || {
            home.sections
                .iter()
                .map(Section::heading)
                .collect::<Vec<_>>()
        };
        assert_eq!(headings(), ["Recently added in Kino", "Movie night"]);
        crate::i18n::set("de");
        assert_eq!(headings(), ["Neu in Kino", "Movie night"]);
    }

    #[test]
    fn first_cards_of_later_rows_take_priority_over_an_earlier_recommendation_tail() {
        let server = Server::new(|path, _, _| {
            let body = match path.split('?').next().unwrap() {
                "/api/v2/user/libraries" => json!({"items":[]}),
                "/api/v2/home/capabilities" => json!({"include_items_max":1}),
                "/api/v2/home/layout" => json!({
                    "sections":[{"id":"picks"},{"id":"top"},{"id":"gems"}],
                    "included_sections":[shelf("picks","picks",&(0..=23).collect::<Vec<_>>())]
                }),
                "/api/v2/sections/recipes" => json!({"categories":[{"recipes":[
                    {"type":"picks","avoid_duplicates":true}]}]}),
                "/api/v2/home/sections/top/items" => shelf("top", "picks", &[1, 20, 22]),
                "/api/v2/home/sections/gems/items" => {
                    let mut cards = (0..20).collect::<Vec<_>>();
                    cards.extend([21, 22, 24]);
                    shelf("gems", "picks", &cards)
                }
                other => panic!("unexpected fetch of {other}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let page = home(&server).unwrap();
        assert_eq!(page.sections[0].item_ids.len(), 24);
        let full = page.remaining.unwrap().load().unwrap();
        assert_eq!(full.sections.len(), 3);
        assert_eq!(full.sections[0].item_ids.len(), 21);
        assert_eq!(&full.sections[0].item_ids[20..], ["film-23"]);
        assert_eq!(full.sections[1].item_ids, ["film-20", "film-22"]);
        assert_eq!(full.sections[2].item_ids, ["film-21", "film-24"]);
        assert_eq!(
            full.items.len(),
            26,
            "only new cards accompany the complete order"
        );
    }

    #[test]
    fn hidden_gems_can_draw_from_deep_in_recently_added() {
        let server = Server::new(|path, _, _| {
            let body = match path.split('?').next().unwrap() {
                "/api/v2/user/libraries" => json!({"items":[]}),
                "/api/v2/home/capabilities" => json!({"include_items_max":2}),
                "/api/v2/home/layout" => json!({
                    "sections":[{"id":"recent"},{"id":"gems"}],
                    "included_sections":[
                        shelf("recent","recently_added",&(0..67).collect::<Vec<_>>()),
                        shelf("gems","hidden_gems",&(0..20).chain(45..56).collect::<Vec<_>>())
                    ]
                }),
                "/api/v2/sections/recipes" => json!({"categories":[{"recipes":[
                    {"type":"hidden_gems","avoid_duplicates":true}]}]}),
                other => panic!("unexpected fetch of {other}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let page = home(&server).unwrap();
        assert_eq!(page.sections.len(), 2);
        let recent = &page.sections[0].item_ids;
        assert_eq!(recent.len(), 67);
        assert_eq!(page.sections[1].item_ids, recent[45..56]);
    }

    #[test]
    fn servers_without_layout_keep_their_aggregate() {
        let server = Server::new(|path, _, _| {
            let body = match path.split('?').next().unwrap() {
                "/api/v2/user/libraries" => json!({"items":[]}),
                "/api/v2/home/capabilities" | "/api/v2/home/layout" => return (404, vec![]),
                "/api/v2/home/sections" => {
                    json!({"sections":[shelf("recent","recently_added",&[1])]})
                }
                other => panic!("unexpected call to {other}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        let page = home(&server).unwrap();
        assert!(page.remaining.is_none());
        assert_eq!(page.sections[0].item_ids, ["film-1"]);
    }

    #[test]
    fn a_rejected_prefetch_retries_the_plain_layout_and_propagates_a_locked_profile() {
        let server = Server::new(|path, _, _| {
            let body = match path {
                "/api/v2/user/libraries" => json!({"items":[]}),
                "/api/v2/home/capabilities" => json!({"include_items_max":4}),
                "/api/v2/home/layout" => json!({"sections":[{"id":"one"}]}),
                "/api/v2/sections/recipes" => return (404, vec![]),
                query if query.starts_with("/api/v2/home/layout?") => return (422, vec![]),
                query if query.starts_with("/api/v2/home/sections/one/items?") => {
                    return (403, br#"{"code":"profile_verification_required"}"#.to_vec());
                }
                other => panic!("unexpected call to {other}"),
            };
            (200, serde_json::to_vec(&body).unwrap())
        });
        assert!(matches!(home(&server), Err(Error::Locked)));
    }
}
