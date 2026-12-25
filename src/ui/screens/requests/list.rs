//! All the titles of a row, a studio, a network or a genre. More are fetched as the end of the
//! grid comes near.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

use rune::{
    Cx, El, IntersectionEntry, IntersectionSpec, Key, KeyEvent, Tx, VirtualFill, col, el, memo,
    row, spacer, text,
};

use super::{hub, poster, year_and_kind};
use crate::app::requests::{self, List, Media, Pages, Sort};
use crate::app::{Route, State};
use crate::i18n::{later, tr, trf};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::{
    Button,
    controls::Segmented,
    overlay::{Entry, Item, Menu},
    tile::{COL_GAP, Shape, Tile, columns, poster_width, row_gap, settled, step, virtual_grid},
    tv,
};
use crate::ui::shell::{self, Page};
use crate::ui::{font, icons};

const SORT: &str = "request-sort";
pub(super) const RETRY: &str = "request-list-retry";
pub(super) const SORT_BUTTON: &str = "request-sort-button";
/// How many points before the end of the grid the next page is asked for.
const AHEAD: f32 = 900.;

fn sort_name(sort: Sort) -> &'static str {
    tr(match sort {
        Sort::Popularity => later("requests.popular"),
        Sort::Score => later("requests.best_rated"),
        Sort::Newest => later("requests.newest"),
    })
}

fn media_name(media: Media) -> &'static str {
    match media {
        Media::Movie => tr("requests.films"),
        Media::Series => tr("requests.series"),
    }
}

/// How the list is sorted, and on a television also films or series. At a desk that is a
/// switch beside the menu.
fn sort_entries(s: &State, list: &List, pages: &Pages) -> Vec<Entry> {
    let mut entries = Vec::new();
    // The sheet's own label is over the first group.
    let both = s.tv_mode() && s.requests.both_media(list);
    if both {
        entries.extend([Media::Movie, Media::Series].map(|media| {
            Item::new(media.as_str(), media_name(media))
                .checked(pages.media == media)
                .into()
        }));
    }
    if both || !s.tv_mode() {
        entries.push(Entry::heading(tr("library.sort_by")));
    }
    entries.extend(Sort::ALL.map(|sort| {
        Item::new(sort.as_str(), sort_name(sort))
            .checked(pages.sort == sort)
            .into()
    }));
    entries
}

pub(super) fn tile_key(i: usize) -> String {
    format!("request-tile-{i}")
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>, list: &List) -> El {
    let w = shell::content_width(s, cx);
    let m = t.margin(w);
    let mut body = col()
        .key(format!("request-list-{}", list.key()))
        .w_full()
        .pb(space::S7)
        .child(head(s, t, w, list));
    if let Some(pages) = s.requests.list(list) {
        body = if pages.titles.is_empty() && !pages.busy && !pages.more {
            let (heading, help) = (tr("requests.no_titles"), tr("requests.no_titles_help"));
            body.child(hub::nothing(t, heading, help))
        } else {
            body.child(grid(t, s.requests.seq(), list, pages.titles.len(), w))
        };
        body = body.child(end(t, list, pages, m));
    }
    let menu = s.requests.list(list).and_then(|pages| {
        let entries = sort_entries(s, list, pages);
        let of = list.clone();
        Menu::new(SORT, SORT_BUTTON, &entries)
            .label(if s.tv_mode() && s.requests.both_media(list) {
                tr("requests.films_or_series")
            } else {
                tr("library.sort_by")
            })
            .subject(s.requests.list_name(list).unwrap_or_default())
            .build(
                t,
                &s.menus,
                |s: &mut State| &mut s.menus,
                move |s, picked, tx: &mut Tx| {
                    if let Some(sort) = Sort::ALL.into_iter().find(|by| by.as_str() == picked) {
                        requests::set_sort(s, &of, sort);
                    }
                    let both = [Media::Movie, Media::Series];
                    if let Some(media) = both.into_iter().find(|media| media.as_str() == picked) {
                        requests::set_media(s, &of, media);
                    }
                    tx.scroll_to(shell::SCROLL_KEY, 0., 0.);
                },
            )
    });
    shell::page(s, t, cx, Page::new(body).overlays(menu))
}

fn head(s: &State, t: &Theme, w: f32, list: &List) -> El {
    let name = s.requests.list_name(list).unwrap_or_default();
    let name = match list {
        List::Search(_) => trf!("requests.results_for", text = name),
        _ => name.to_owned(),
    };
    let mut head = row()
        .key("request-list-head")
        .w_full()
        .px(t.margin(w))
        .pt(if t.tv { tv::TOP } else { space::S5 })
        .min_h(if t.tv { tv::TOP + tv::HEAD } else { 0. })
        .pb(if t.tv { tv::BELOW } else { space::S4 })
        .gap(if t.tv { space::S5 } else { space::S3 })
        .items_center()
        .child(
            text(name)
                .font(if t.tv { font::PANE } else { font::DISPLAY_S })
                .color(t.fg)
                .truncate()
                .shrink()
                .role("heading"),
        );
    head = head.child(spacer());
    let Some(pages) = s.requests.list(list) else {
        return head;
    };
    let mut tools = row().gap(space::S3).items_center();
    let both_media = s.requests.both_media(list);
    if both_media && !t.tv {
        let both = [Media::Movie, Media::Series].map(media_name);
        let of = list.clone();
        tools = tools.child(
            Segmented::new(
                "request-media",
                tr("requests.films_or_series"),
                &both,
                usize::from(pages.media == Media::Series),
            )
            .on_select(move |s: &mut State, i, _: &mut Tx| {
                let media = [Media::Movie, Media::Series][i.min(1)];
                requests::set_media(s, &of, media);
            })
            .build(t),
        );
    }
    // The server's own rows come in the order it chose.
    if matches!(list, List::Brand(..)) {
        let of = list.clone();
        let label = if both_media && t.tv {
            format!("{} · {}", media_name(pages.media), sort_name(pages.sort))
        } else {
            sort_name(pages.sort).to_owned()
        };
        tools = tools.child(
            Button::new(&label)
                .icon(&icons::SORT)
                .build(t)
                .key(SORT_BUTTON)
                .on_press(move |s: &mut State| {
                    if let Some(pages) = s.requests.list(&of) {
                        let entries = sort_entries(s, &of, pages);
                        s.menus.toggle(SORT, &entries);
                    }
                }),
        );
    }
    if t.tv {
        tools = crate::ui::tv::top(crate::ui::tv::corner(tools, |s, tx| {
            let any = matches!(&s.route, Route::RequestList(list)
                if s.requests.list(list).is_some_and(|pages| !pages.titles.is_empty()));
            if any {
                tx.focus_when_shown(tile_key(0), true);
            }
            any
        }));
    }
    head = head.child(tools);
    head
}

fn grid(t: &Theme, seq: u64, list: &List, count: usize, w: f32) -> El {
    let m = t.margin(w);
    let cols = columns((w - 2. * m).max(1.), poster_width(t, w));
    let (n, tile_w) = (cols.count, cols.tile.floor());
    let t = *t;
    let rev = (t.fingerprint(), seq, tile_w.to_bits());
    let mut version = DefaultHasher::new();
    (rev, n, count).hash(&mut version);
    let of = list.clone();
    let grid = virtual_grid(
        &t,
        Shape::Poster,
        tile_w,
        count,
        |_: &State, i| Cow::Owned(tile_key(i)),
        move |s: &State, i| {
            let titles = s.requests.list(&of).map(|pages| &pages.titles);
            let Some(title) = titles.and_then(|titles| titles.get(i)) else {
                return el();
            };
            memo(tile_key(i), rev, || {
                let progress = requests::progress_of(title);
                let route = requests::open(title);
                let mark = progress.as_ref().and_then(super::mark);
                let meta = match &progress {
                    Some(p) if mark.is_some() => p.short().to_owned(),
                    _ => year_and_kind(title.year, title.media),
                };
                Tile::poster(poster(s, &title.title, &title.poster), &title.title)
                    .width(tile_w)
                    .meta(meta)
                    .mark(mark)
                    .build(&t)
                    .key(tile_key(i))
                    .on_press(move |s: &mut State| s.go(route.clone()))
            })
        },
    )
    .key("request-grid")
    .gaps(row_gap(&t), COL_GAP)
    .virtual_grid_cols(n)
    .virtual_overscan(1.0, 0.5)
    .virtual_fill(VirtualFill::Budgeted)
    .virtual_rows_version(version.finish())
    .on_key(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| arrows(s, ev, count, n, tx));
    col()
        .w_full()
        .px(m)
        .child(grid)
        .child(col().growth(settled()).child(el().h(0.)))
}

fn arrows(s: &mut State, ev: &KeyEvent, count: usize, cols: usize, tx: &mut Tx) -> bool {
    let mods = ev.mods;
    if mods.cmd || mods.alt || mods.ctrl || mods.shift || mods.logo {
        return false;
    }
    let at = tx
        .focused()
        .and_then(|key| key.strip_prefix("request-tile-")?.parse::<usize>().ok());
    let Some(at) = at else {
        return false;
    };
    let sorted = matches!(s.route, Route::RequestList(List::Brand(..)));
    if s.tv_mode() && sorted && ev.key == Key::Up && at < cols {
        tx.focus(SORT_BUTTON, true);
        return true;
    }
    if let Some(to) = step(&ev.key, at, count, cols) {
        let key = tile_key(to);
        if s.tv_mode() {
            tx.scroll_center(key.clone());
        } else {
            tx.scroll_into_view(key.clone());
        }
        tx.focus_when_shown(key, true);
        return true;
    }
    false
}

/// The end of the grid. It asks for more as it comes near, and says when they do not arrive.
fn end(t: &Theme, list: &List, pages: &Pages, m: f32) -> El {
    let spec = IntersectionSpec::new()
        .root(shell::SCROLL_KEY)
        .root_margin([0., 0., AHEAD, 0.]);
    let count = pages.titles.len();
    let of = list.clone();
    // Every page of titles gets an end of its own. Rune tells once when an element comes into
    // view, and this one can still be in view after a short page has arrived.
    let version = (pages.media.as_str(), pages.sort.as_str(), count);
    let mut end = col()
        .key(format!("request-list-end-{version:?}"))
        .w_full()
        .px(m)
        .pt(space::S5)
        .items_center()
        .on_intersection(
            spec,
            move |s: &mut State, e: IntersectionEntry, _: &mut Tx| {
                if e.is_intersecting {
                    requests::want_more(s, &of);
                }
            },
        );
    if pages.failed {
        let of = list.clone();
        end = end
            .gap(space::S3)
            .child(
                text(tr("requests.more_failed"))
                    .font(font::BODY_L)
                    .color(t.fg_2),
            )
            .child(
                Button::new(tr("common.try_again"))
                    .build(t)
                    .key(RETRY)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        requests::retry_more(s, &of);
                        // The button goes away, so the focus waits above the new titles.
                        if let Some(last) = count.checked_sub(1) {
                            tx.focus(tile_key(last), tx.focus_visible());
                        }
                    }),
            );
    } else {
        // Its height stays, so the page does not jump as titles arrive.
        end = end.h(font::BODY_L.line_height + space::S5);
        if pages.busy {
            end = end.child(
                text(if count == 0 {
                    tr("common.loading")
                } else {
                    tr("requests.loading_more")
                })
                .font(font::BODY_L)
                .color(t.fg_3),
            );
        }
    }
    end
}
