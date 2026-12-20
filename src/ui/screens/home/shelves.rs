//! The shelves: one per home section the server sends, in its order.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rune::{Cx, El, Tx, memo};

use crate::app::{Route, State};
use crate::model::{Catalog, HomeSection, Item, Kind, SectionType, format};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::tile::{Mark, Shelf, Tile};
use crate::ui::screens::cards;

use super::layout::Metrics;

/// The key of the shelf for a section. Its tiles are keyed `"{key}-{index}"`.
pub fn shelf_key(section_id: &str) -> String {
    format!("home-{section_id}")
}

/// Queues use stills with episode information and a progress line.
fn is_queue(kind: &SectionType) -> bool {
    matches!(kind, SectionType::ContinueWatching | SectionType::NextUp)
}

/// Omit a Featured row that would merely repeat the hero. A queue of
/// playable stills shares the hero's dark backdrop through its lower edge.
pub fn shelves(
    c: &Catalog,
    hero: Option<&str>,
    t: &Theme,
    m: &Metrics,
    theme_rev: u64,
    cx: &Cx<State>,
) -> Vec<El> {
    let mut out = Vec::new();
    for section in c.home() {
        let only_hero = section.section.section_type == SectionType::Featured
            && section.items.iter().all(|i| Some(i.id.as_str()) == hero);
        if section.items.is_empty() || only_hero {
            continue;
        }
        let first = out.is_empty();
        let queue = is_queue(&section.section.section_type);
        let layout = if queue {
            m.for_queue(section.items.len())
        } else {
            *m
        };
        let row = shelf(c, &section, t, &layout, first, theme_rev, cx);
        out.push(if first && queue {
            row.fill(t.ink)
                .pb(if m.short { space::S2 } else { space::S5 })
        } else if first {
            row.linear_gradient(
                std::f32::consts::PI,
                [(0., t.ink), (0.20, t.ink), (0.66, t.bg), (1., t.bg)],
            )
        } else {
            row.mt(m.section_gap)
        });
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
        item.series_title.hash(&mut h);
        item.play_content_id.hash(&mut h);
        item.runtime_seconds.hash(&mut h);
        item.card_quality.hash(&mut h);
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
    cx: &Cx<State>,
) -> El {
    let key = shelf_key(&section.section.id);
    let queue = is_queue(&section.section.section_type);
    let tile_w = if queue { m.still_w } else { m.poster_w };
    let paging = Shelf::directions(cx, &format!("{key}-0"), section.items.len(), tile_w);
    let v = version(section, m, first, theme_rev);
    memo(key.clone(), (v, paging), || {
        // The first shelf's heading sits on the hero's picture.
        let night;
        let head_theme = if first {
            night = Theme {
                fg: t.on_ink,
                fg_2: t.on_ink_2,
                fg_3: t.on_ink_2,
                line: t.on_ink.alpha(0.14),
                line_2: t.on_ink.alpha(0.22),
                surface_2: t.on_ink.alpha(0.14),
                surface_3: t.on_ink.alpha(0.22),
                ..*t
            };
            &night
        } else {
            t
        };
        // The play queue sits entirely over ink. Its hover ring must
        // stay visible even when the library uses a light palette.
        let tile_theme = if queue { head_theme } else { t };
        if first {
            let visible = ((m.width - 2. * m.margin + m.gap) / (tile_w + m.gap)).round() as usize;
            for item in section.items.iter().take(visible) {
                let picture = if queue {
                    item.still.as_ref().unwrap_or(&item.backdrop)
                } else {
                    &item.poster
                };
                if let Some(image) = &picture.remote {
                    image.prioritize();
                }
            }
        }
        let tiles = section
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| tile(c, item, queue, tile_theme, m, &format!("{key}-{i}")));
        let mut shelf = Shelf::new(&key, &section.section.title)
            .compact(m.compact)
            .paging(paging)
            .tiles(tiles);
        if let Some(lib) = section.section.library_id.clone() {
            shelf =
                shelf.see_all(move |s: &mut State, _: &mut Tx| s.go(Route::Library(lib.clone())));
        }
        shelf.build(head_theme)
    })
}

fn tile(c: &Catalog, item: &Item, queue: bool, t: &Theme, m: &Metrics, key: &str) -> El {
    let tile = if queue {
        let picture = item.still.clone().unwrap_or_else(|| item.backdrop.clone());
        let meta = item
            .episode_code()
            .map(|code| format!("{code} · {}", item.title));
        let status = item
            .remaining_seconds()
            .map(format::remaining)
            .or_else(|| (item.kind == Kind::Episode && !item.is_played()).then(|| "Next up".into()))
            .unwrap_or_default();
        Tile::still(picture, item.heading())
            .queue(status)
            .width(m.still_w)
            .meta(meta)
    } else {
        return poster(c, item, t, m.poster_w, key);
    };
    cards::build(
        tile.progress(item.progress()).mark(mark(item)),
        c,
        item,
        key,
        t,
    )
}

pub(in crate::ui::screens) fn poster(
    c: &Catalog,
    item: &Item,
    t: &Theme,
    width: f32,
    key: &str,
) -> El {
    let tile = match item.kind {
        Kind::Audiobook | Kind::Podcast => Tile::square(item.poster.clone(), &item.title),
        _ => Tile::poster(item.poster.clone(), item.heading()),
    };
    let meta = match item.kind {
        Kind::Episode => item
            .episode_code()
            .map(|code| format!("{code}  {}", item.title)),
        _ => item.year.map(|y| y.to_string()),
    };
    cards::build(
        tile.width(width)
            .meta(meta)
            .progress(item.progress())
            .mark(mark(item)),
        c,
        item,
        key,
        t,
    )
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
