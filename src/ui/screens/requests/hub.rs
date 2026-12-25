//! Discover: the account's own requests first, then the rows the server puts together.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use rune::{Cx, El, Tx, VirtualFill, col, el, memo, row, spacer, text};

use super::{all_of, card, own_card};
use crate::app::requests::{self, Brand, Content, List, MediaRequest, Shelf as Brands};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::kit::{
    self, Button,
    controls::Segmented,
    tile::{self, Lane, Shape, Shelf, poster_width},
};
use crate::ui::shell::{self, Page};
use crate::ui::{font, icons};

/// The most requests of the account the first row shows. The rest are on their own page.
const OWN_MAX: usize = 20;
pub(super) const FIND: &str = "requests-find";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Discover,
    Mine,
}

/// The name of the page. At a desk the two pages are tabs of one another, on a television the
/// account's requests lead to theirs from the end of their row.
pub(super) fn head(s: &State, t: &Theme, w: f32, tab: Tab) -> El {
    let count = own(s).len();
    let mut head = row()
        .key("requests-head")
        .w_full()
        .px(t.margin(w))
        .pt(if t.tv { kit::tv::TOP } else { space::S5 })
        .min_h(if t.tv {
            kit::tv::TOP + kit::tv::HEAD
        } else {
            0.
        })
        .pb(if t.tv {
            kit::tv::BELOW
        } else if tab == Tab::Mine {
            space::S5
        } else {
            space::S4
        })
        .gap(space::S4)
        .items_center()
        .child(
            text(if t.tv && tab == Tab::Mine {
                tr("requests.mine")
            } else {
                tr("requests.title")
            })
            .font(if t.tv { font::PANE } else { font::DISPLAY_S })
            .color(t.fg)
            .role("heading"),
        );
    if !t.tv {
        let mine = match count {
            0 => tr("requests.mine").to_owned(),
            n => trf!("requests.mine_count", count = n),
        };
        let tabs = [tr("requests.discover"), mine.as_str()];
        head = head.child(
            Segmented::new(
                "requests-tabs",
                tr("requests.title"),
                &tabs,
                usize::from(tab == Tab::Mine),
            )
            .on_select(|s: &mut State, i, _: &mut Tx| {
                let route = if i == 0 {
                    Route::Requests
                } else {
                    Route::MyRequests
                };
                // Switching between tabs is not a step to go back over.
                if s.route != route {
                    s.menus.close();
                    s.route = route;
                }
            })
            .build(t),
        );
    }
    if t.tv && tab == Tab::Mine {
        return head;
    }
    let find = Button::new(tr("requests.find"))
        .icon(&icons::SEARCH)
        .build(t)
        .key(FIND)
        .on_press(shell::focus_search);
    let find = crate::ui::tv::corner(find, |s, tx| {
        let tile = first_tile(s);
        let any = tile.is_some();
        if let Some(tile) = tile {
            tx.focus(tile, true);
        }
        any
    });
    head.child(spacer())
        .child(crate::ui::tv::top(row().child(find)))
}

/// The first tile of the page.
fn first_tile(s: &State) -> Option<String> {
    if !own(s).is_empty() {
        return Some("requests-own-0".to_owned());
    }
    let mut keys = s
        .requests
        .rows()
        .iter()
        .map(|row| format!("requests-row:{}", row.key));
    keys.find(|key| tiles(s, key) > 0)
        .map(|key| format!("{key}-0"))
}

/// How many tiles the shelf keyed `key` has.
pub fn tiles(s: &State, key: &str) -> usize {
    if key == "requests-own" {
        return own(s).len().min(OWN_MAX);
    }
    let of = |row: &&requests::Row| key.strip_prefix("requests-row:") == Some(&row.key);
    match s.requests.rows().iter().find(of).map(|row| &row.content) {
        Some(Content::Titles { titles, .. }) => titles.len(),
        Some(Content::Brands { brands, .. }) => brands.len(),
        None => 0,
    }
}

/// What the account asked for, in the order of its own page.
pub(super) fn own(s: &State) -> Vec<&MediaRequest> {
    requests::groups(s)
        .into_iter()
        .flat_map(|(_, requests)| requests)
        .collect()
}

#[derive(Clone, Copy)]
struct Sizes {
    width: f32,
    compact: bool,
    posters: Lane,
    brands: Lane,
}

impl Sizes {
    fn new(t: &Theme, width: f32) -> Self {
        let compact = width < size::COMPACT_BELOW;
        let gap = if compact { space::S3 } else { space::S4 };
        let inner = width - 2. * t.margin(width);
        Sizes {
            width,
            compact,
            posters: Lane::fill(inner, poster_width(t, width), gap),
            brands: Lane::fill(inner, if t.tv { 176. } else { 184. }, gap),
        }
    }
}

/// One row of the page: the account's own requests, or a row of the server.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Slot {
    key: String,
    row: Option<String>,
    paging: (bool, bool),
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let w = shell::content_width(s, cx);
    let sizes = Sizes::new(t, w);
    let slots = slots(s, sizes, cx);
    let empty = slots.is_empty();
    let mut body = col()
        .key("requests")
        .w_full()
        .pb(space::S7)
        .child(head(s, t, w, Tab::Discover));
    body = if empty {
        body.child(nothing(
            t,
            tr("requests.no_rows"),
            tr("requests.no_rows_help"),
        ))
    } else {
        body.child(shelves(s, t, sizes, slots))
    };
    let overlays = super::overlays(s, t, cx.window_height());
    shell::page(s, t, cx, Page::new(body).overlays(overlays))
}

/// A message where a page has nothing to show.
pub(super) fn nothing(t: &Theme, heading: &str, help: &str) -> El {
    col()
        .w_full()
        .items_center()
        .gap(space::S2)
        .py(space::S8)
        .px(space::S5)
        .child(
            text(heading.to_owned())
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
        )
        .child(
            text(help.to_owned())
                .font(font::BODY_L)
                .color(t.fg_3)
                .wrap()
                .max_w(520.)
                .align(rune::Align::Center),
        )
}

fn slots(s: &State, sizes: Sizes, cx: &Cx<State>) -> Vec<Slot> {
    let paging = |key: &str, count: usize, lane: Lane| {
        Shelf::directions(s, cx, &format!("{key}-0"), count, lane.tile)
    };
    let mut out = Vec::new();
    let own = own(s).len().min(OWN_MAX);
    if own > 0 {
        let key = "requests-own".to_owned();
        let paging = paging(&key, own, sizes.posters);
        out.push(Slot {
            key,
            row: None,
            paging,
        });
    }
    for row in s.requests.rows() {
        let (count, lane) = match &row.content {
            Content::Titles { titles, .. } => (titles.len(), sizes.posters),
            Content::Brands { brands, .. } => (brands.len(), sizes.brands),
        };
        if count == 0 {
            continue;
        }
        let key = format!("requests-row:{}", row.key);
        let paging = paging(&key, count, lane);
        out.push(Slot {
            key,
            row: Some(row.key.clone()),
            paging,
        });
    }
    out
}

/// Only the rows near the viewport are built, as on Home.
fn shelves(s: &State, t: &Theme, sizes: Sizes, slots: Vec<Slot>) -> El {
    let mut version = DefaultHasher::new();
    let rev = (t.fingerprint(), s.requests.seq(), sizes.width.to_bits());
    // A logo that did not arrive makes way for the name.
    let turns = s.screens.requests.turns;
    (rev, turns).hash(&mut version);
    slots.hash(&mut version);
    let slots = Rc::new(slots);
    let (keys, built) = (Rc::clone(&slots), Rc::clone(&slots));
    let t = *t;
    let gap = space::S6;
    let height = Shape::Poster.height(sizes.posters.tile) + 140. + gap;
    col()
        .key("requests-shelves")
        .w_full()
        .growth(tile::settled())
        .virtual_rows(
            slots.len(),
            height,
            move |_: &State, i| {
                Cow::Owned(
                    keys.get(i)
                        .map_or_else(String::new, |slot| slot.key.clone()),
                )
            },
            move |s: &State, i| {
                let Some(slot) = built.get(i) else {
                    return el();
                };
                memo(slot.key.clone(), (rev, slot.paging, turns, i == 0), || {
                    shelf(s, &t, sizes, slot, i == 0).unwrap_or_else(el)
                })
                .mt(if i == 0 { 0. } else { gap })
            },
        )
        .virtual_overscan(0.75, 0.35)
        .virtual_fill(VirtualFill::Budgeted)
        .virtual_rows_version(version.finish())
}

fn shelf(s: &State, t: &Theme, sizes: Sizes, slot: &Slot, first: bool) -> Option<El> {
    let key = slot.key.as_str();
    let shelf = |title: &str, lane: Lane, height: f32| {
        let shelf = Shelf::new(key, title)
            .compact(sizes.compact)
            .paging(slot.paging)
            .size(lane.tile, height);
        if first {
            shelf.above(|_, tx| tx.focus(FIND, true))
        } else {
            shelf
        }
    };
    let posters = sizes.posters;
    let Some(row) = &slot.row else {
        let own = own(s);
        let tiles = own
            .iter()
            .take(OWN_MAX)
            .enumerate()
            .map(|(i, r)| own_card(s, r, t, (posters, i), &format!("{key}-{i}")));
        return Some(
            shelf(
                tr("requests.yours"),
                posters,
                Shape::Poster.height(posters.tile),
            )
            .tiles(tiles)
            .see_all(|s: &mut State, _: &mut Tx| s.go(Route::MyRequests))
            .build(t),
        );
    };
    let row = s.requests.rows().iter().find(|r| r.key == *row)?;
    Some(match &row.content {
        Content::Titles { titles, more } => {
            let tiles = titles
                .iter()
                .enumerate()
                .map(|(i, title)| card(s, title, t, (posters, i), &format!("{key}-{i}")));
            let mut shelf =
                shelf(&row.title, posters, Shape::Poster.height(posters.tile)).tiles(tiles);
            if *more {
                shelf = shelf.see_all(all_of(List::Row(row.key.clone())));
            }
            shelf.build(t)
        }
        Content::Brands { shelf: of, brands } => {
            let lane = sizes.brands;
            let height = (lane.tile * 0.5).round();
            let tiles = brands.iter().enumerate().map(|(i, b)| {
                brand(s, t, *of, b, (lane.width(i), height)).key(format!("{key}-{i}"))
            });
            shelf(&row.title, lane, height).tiles(tiles).build(t)
        }
    })
}

/// A studio, network or genre: its logo, or its name on the colours the server gives it.
fn brand(s: &State, t: &Theme, of: Brands, brand: &Brand, (w, h): (f32, f32)) -> El {
    let ground = brand.gradient.as_ref();
    let ground = ground.map(|(from, to)| (rune::hex(from), rune::hex(to)));
    let mut tile = row()
        .size(w, h)
        .center()
        .radius(radius::R3)
        .fill(t.ink)
        .border(1., t.line_2)
        .role("link")
        .label(brand.name.clone())
        .focusable(true)
        .hover_group()
        .hover_scale(if t.tv { 1.05 } else { 1.02 })
        .hover_motion(motion::SETTLE, motion::SETTLE)
        .press_scale(0.98);
    if let Some((Some(from), Some(to))) = ground {
        tile = tile.linear_gradient(2.2, [(0., from), (1., to)]);
    }
    let (lw, lh) = ((w * 0.7).round(), (h * 0.5).round());
    let logo = super::picture(&brand.name, &brand.logo);
    tile = tile.child(match s.still(&logo).logo(t, lw, lh) {
        Some(logo) => logo.a11y_hidden(),
        None => text(brand.name.clone())
            .font(font::HEAD_M)
            .color(t.on_ink)
            .max_w(w - 2. * space::S3)
            .align(rune::Align::Center)
            .wrap()
            .max_lines(2)
            .a11y_hidden(),
    });
    let route = Route::RequestList(List::Brand(of, brand.slug.clone()));
    kit::focus_ring(tile, t).on_press(move |s: &mut State| s.go(route.clone()))
}
