//! The shelves: one per home section the server sends, in its order.

use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{Cx, El, Tx, VirtualFill, col, el, memo};

use crate::app::{Route, State};
use crate::i18n::tr;
use crate::model::{Catalog, HomeSection, Item, Kind, SectionType, format};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::tile::{self, Mark, Shape, Shelf, Tile};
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
/// Keeps the opening shelf mounted under the hero and virtualises the rest so
/// long Home layouts only lay out the shelves near the viewport.
pub fn shelves(
    c: &Catalog,
    hero: Option<&str>,
    t: &Theme,
    m: &Metrics,
    theme_rev: u64,
    cx: &Cx<State>,
) -> Vec<El> {
    let sections: Vec<HomeSection<'_>> = c
        .home()
        .into_iter()
        .filter(|section| {
            let only_hero = section.section.section_type == SectionType::Featured
                && section.items.iter().all(|i| Some(i.id.as_str()) == hero);
            !section.items.is_empty() && !only_hero
        })
        .collect();
    if sections.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(3);

    // Shelf 0 blends directly into the hero's ink backdrop and stays mounted.
    let first = &sections[0];
    let first_queue = is_queue(&first.section.section_type);
    let first_layout = if first_queue {
        m.for_queue(first.items.len())
    } else {
        *m
    };
    let first_key = shelf_key(&first.section.id);
    let first_w = if first_queue {
        first_layout.still_w
    } else {
        first_layout.poster_w
    };
    let first_paging = Shelf::directions(cx, &format!("{first_key}-0"), first.items.len(), first_w);
    let first_row = shelf(c, first, t, &first_layout, true, theme_rev, first_paging);
    if first_queue {
        out.push(
            first_row
                .fill(t.ink)
                .pb(if m.short { space::S2 } else { space::S5 }),
        );
        // The captions sit on ink too, so the page's colour fades in below them, across the
        // gap to the next shelf. Ending the ink there instead draws a line across the page.
        out.push(
            el().w_full()
                .h(m.section_gap)
                .linear_gradient(std::f32::consts::PI, [(0., t.ink), (1., t.bg)])
                .a11y_hidden(),
        );
    } else {
        out.push(first_row.linear_gradient(
            std::f32::consts::PI,
            [(0., t.ink), (0.20, t.ink), (0.66, t.bg), (1., t.bg)],
        ));
    }

    if sections.len() == 1 {
        return out;
    }

    struct Meta {
        section_id: String,
        key: String,
        paging: (bool, bool),
    }
    let tail: Rc<Vec<Meta>> = Rc::new(
        sections[1..]
            .iter()
            .map(|section| {
                let key = shelf_key(&section.section.id);
                let queue = is_queue(&section.section.section_type);
                let layout = if queue {
                    m.for_queue(section.items.len())
                } else {
                    *m
                };
                let tile_w = if queue {
                    layout.still_w
                } else {
                    layout.poster_w
                };
                let paging =
                    Shelf::directions(cx, &format!("{key}-0"), section.items.len(), tile_w);
                Meta {
                    section_id: section.section.id.clone(),
                    key,
                    paging,
                }
            })
            .collect(),
    );

    let mut list_ver = DefaultHasher::new();
    theme_rev.hash(&mut list_ver);
    m.width.to_bits().hash(&mut list_ver);
    m.poster_w.to_bits().hash(&mut list_ver);
    m.still_w.to_bits().hash(&mut list_ver);
    first_queue.hash(&mut list_ver);
    for meta in tail.iter() {
        meta.section_id.hash(&mut list_ver);
        meta.paging.hash(&mut list_ver);
    }
    let list_version = list_ver.finish();

    let t = *t;
    let metrics = *m;
    let est_h = (m.poster_w * 1.5 + 140.0 + m.section_gap).max(240.0);
    let keys = Rc::clone(&tail);
    let built = Rc::clone(&tail);
    let virtual_tail = col()
        .key("home-shelves-tail")
        .w_full()
        .growth(tile::settled())
        .virtual_rows(
            tail.len(),
            est_h,
            move |_: &State, i| Cow::Owned(keys.get(i).map_or_else(String::new, |m| m.key.clone())),
            move |s: &State, i| {
                let Some(meta) = built.get(i) else {
                    return el();
                };
                let home = s.catalog.home();
                let Some(section) = home.iter().find(|sec| sec.section.id == meta.section_id)
                else {
                    return el();
                };
                let queue = is_queue(&section.section.section_type);
                let layout = if queue {
                    metrics.for_queue(section.items.len())
                } else {
                    metrics
                };
                shelf(
                    &s.catalog,
                    section,
                    &t,
                    &layout,
                    false,
                    theme_rev,
                    meta.paging,
                )
                .mt(if i == 0 && first_queue {
                    0.0
                } else {
                    metrics.section_gap
                })
            },
        )
        .virtual_overscan(0.75, 0.35)
        .virtual_fill(VirtualFill::Budgeted)
        .virtual_rows_version(list_version);

    out.push(virtual_tail);
    out
}

/// A hash of what a shelf draws, so an unchanged shelf is not built again.
/// `theme_rev` already folds in `Catalog::change_seq`, so item mutations invalidate in O(1).
fn version(section: &HomeSection<'_>, m: &Metrics, first: bool, theme_rev: u64) -> u64 {
    let mut h = DefaultHasher::new();
    theme_rev.hash(&mut h);
    first.hash(&mut h);
    m.width.to_bits().hash(&mut h);
    m.still_w.to_bits().hash(&mut h);
    m.poster_w.to_bits().hash(&mut h);
    m.compact.hash(&mut h);
    section.section.id.hash(&mut h);
    section.items.len().hash(&mut h);
    h.finish()
}

fn shelf(
    c: &Catalog,
    section: &HomeSection<'_>,
    t: &Theme,
    m: &Metrics,
    first: bool,
    theme_rev: u64,
    paging: (bool, bool),
) -> El {
    let key = shelf_key(&section.section.id);
    let queue = is_queue(&section.section.section_type);
    let tile_w = if queue { m.still_w } else { m.poster_w };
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
                fg_4: t.on_ink.alpha(0.36),
                surface_1: t.on_ink.alpha(0.07),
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
                let (picture, shape) = if queue {
                    (item.still.as_ref().unwrap_or(&item.backdrop), Shape::Still)
                } else {
                    (&item.poster, Shape::Poster)
                };
                picture.prioritize(t, tile_w, shape.height(tile_w));
            }
        }
        let tiles = section
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| tile(c, item, queue, tile_theme, m, &format!("{key}-{i}")));
        let mut shelf = Shelf::new(&key, &section.section.heading())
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
            .or_else(|| {
                (item.kind == Kind::Episode && !item.is_played())
                    .then(|| tr("common.next_up").into())
            })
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
