//! The shelves: one per home section the server sends, in its order.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rune::{Color, El, Tx, memo};

use crate::app::{Route, State};
use crate::model::{Catalog, HomeSection, Item, Kind, SectionType};
use crate::theme::Theme;
use crate::ui::kit::tile::{Mark, Shelf, Tile};

use super::layout::Metrics;

/// The key of the shelf for a section. Its tiles are keyed `"{key}-{index}"`.
pub fn shelf_key(section_id: &str) -> String {
    format!("home-{section_id}")
}

/// Whether a section's tiles play when pressed, rather than open a page.
fn plays(kind: &SectionType) -> bool {
    matches!(kind, SectionType::ContinueWatching | SectionType::NextUp)
}

/// The shelves under the hero. The section that fed the hero alone is left out. `first_on_art`
/// gives the first shelf's heading the night colours, as it starts on the hero's picture.
pub fn shelves(c: &Catalog, hero: Option<&str>, t: &Theme, m: &Metrics, theme_rev: u64) -> Vec<El> {
    let mut out = Vec::new();
    for section in c.home() {
        let only_hero = section.section.section_type == SectionType::Featured
            && section.items.iter().all(|i| Some(i.id.as_str()) == hero);
        if section.items.is_empty() || only_hero {
            continue;
        }
        let first = out.is_empty();
        out.push(shelf(c, &section, t, m, first, theme_rev).mt(m.section_gap));
    }
    out
}

/// A hash of what a shelf draws, so an unchanged shelf is not built again.
fn version(section: &HomeSection<'_>, m: &Metrics, first: bool, theme_rev: u64) -> u64 {
    let mut h = DefaultHasher::new();
    theme_rev.hash(&mut h);
    first.hash(&mut h);
    m.width.to_bits().hash(&mut h);
    m.still_w.to_bits().hash(&mut h);
    m.poster_w.to_bits().hash(&mut h);
    m.compact.hash(&mut h);
    section.section.title.hash(&mut h);
    section.section.library_id.hash(&mut h);
    for item in &section.items {
        item.id.hash(&mut h);
        item.title.hash(&mut h);
        item.user.played.hash(&mut h);
        item.user.position_seconds.hash(&mut h);
        item.user.unplayed_count.hash(&mut h);
    }
    h.finish()
}

fn shelf(
    c: &Catalog,
    section: &HomeSection<'_>,
    t: &Theme,
    m: &Metrics,
    first: bool,
    theme_rev: u64,
) -> El {
    let key = shelf_key(&section.section.id);
    let v = version(section, m, first, theme_rev);
    memo(key.clone(), v, || {
        let playing = plays(&section.section.section_type);
        let tiles = section
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| tile(c, item, playing, t, m).key(format!("{key}-{i}")));
        // The first shelf's heading sits on the hero's picture.
        let night;
        let head_theme = if first {
            night = Theme {
                fg: t.on_ink,
                fg_2: t.on_ink_2,
                fg_3: t.on_ink_2,
                line: Color::WHITE.alpha(0.14),
                line_2: Color::WHITE.alpha(0.22),
                ..*t
            };
            &night
        } else {
            t
        };
        let mut shelf = Shelf::new(&key, &section.section.title)
            .compact(m.compact)
            .tiles(tiles);
        if let Some(lib) = section.section.library_id.clone() {
            shelf =
                shelf.see_all(move |s: &mut State, _: &mut Tx| s.go(Route::Library(lib.clone())));
        }
        shelf.build(head_theme)
    })
}

/// One tile: a still with progress for what plays, a poster for films and series, a square for
/// what is heard or read.
fn tile(c: &Catalog, item: &Item, playing: bool, t: &Theme, m: &Metrics) -> El {
    let (target, plays_it) = if playing {
        (c.play_id(item).unwrap_or_else(|| item.id.clone()), true)
    } else {
        match item.kind {
            Kind::Episode | Kind::Season => (
                item.series_id.clone().unwrap_or_else(|| item.id.clone()),
                false,
            ),
            _ => (item.id.clone(), false),
        }
    };
    let built = if playing || item.kind == Kind::Episode {
        let picture = item.still.clone().unwrap_or_else(|| item.backdrop.clone());
        let progress = item.progress();
        let next_up = progress.is_none() && item.kind == Kind::Episode && !item.is_played();
        let meta = if playing {
            item.continue_line()
        } else {
            item.episode_code().unwrap_or_default()
        };
        Tile::still(picture, item.heading())
            .width(m.still_w)
            .meta((!meta.is_empty()).then_some(meta))
            .progress(progress)
            .mark(if next_up && playing {
                Some(Mark::label("Next up"))
            } else {
                mark(item)
            })
            .build(t)
    } else {
        let tile = match item.kind {
            Kind::Audiobook | Kind::Podcast => Tile::square(item.poster.clone(), &item.title),
            _ => Tile::poster(item.poster.clone(), &item.title),
        };
        tile.width(m.poster_w)
            .meta(item.year.map(|y| y.to_string()))
            .progress(item.progress())
            .mark(mark(item))
            .build(t)
    };
    built.on_press(move |s: &mut State| {
        s.go(if plays_it {
            Route::Player(target.clone())
        } else {
            Route::Detail(target.clone())
        })
    })
}

/// The grain when watched, the unplayed count on a series that has started.
fn mark(item: &Item) -> Option<Mark> {
    if item.is_played() {
        return Some(Mark::Watched);
    }
    match (item.kind, item.user.unplayed_count) {
        (Kind::Series | Kind::Season, Some(n)) if n > 0 => Some(Mark::Unplayed(n)),
        _ => None,
    }
}
