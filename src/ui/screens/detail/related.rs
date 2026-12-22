//! People and recommendations below the synopsis and episode picker.

use std::collections::{HashMap, HashSet};

use rune::{Cx, El, SurfaceFit, col, el, memo, text};

use crate::app::{Route, State};
use crate::backend::Image;
use crate::i18n::{job, tr, trf};
use crate::model::Item;
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::{
    font,
    kit::{
        self,
        tile::{Lane, Shelf, poster_target},
    },
    screens::home,
    shell,
};

/// The width a portrait aims for.
const PORTRAIT_W: f32 = 128.;

struct Person<'a> {
    id: &'a str,
    name: &'a str,
    roles: Vec<&'a str>,
    photo: Option<&'a Image>,
}

/// Directors and creators lead, then cast in billing order. Someone
/// credited in several roles gets a single portrait with all their roles.
fn credits(item: &Item) -> Vec<Person<'_>> {
    let mut cast: Vec<_> = item.cast.iter().collect();
    cast.sort_by_key(|actor| actor.order);
    let crew = |lead| {
        item.crew
            .iter()
            .filter(move |p| matches!(p.job.as_str(), "Director" | "Creator") == lead)
            .map(|p| (&p.person_id, &p.name, &p.job, p.photo.as_ref()))
    };
    let actors = cast
        .into_iter()
        .map(|p| (&p.person_id, &p.name, &p.character, p.photo.as_ref()));
    let mut people = Vec::new();
    let mut index = HashMap::new();
    for (id, name, role, photo) in crew(true).chain(actors).chain(crew(false)) {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let key = if id.is_empty() {
            (false, name)
        } else {
            (true, id.as_str())
        };
        let i = index.entry(key).or_insert_with(|| {
            people.push(Person {
                id,
                name,
                roles: Vec::new(),
                photo,
            });
            people.len() - 1
        });
        let person = &mut people[*i];
        person.photo = person.photo.or(photo);
        let role = role.trim();
        if !role.is_empty() && !person.roles.contains(&role) {
            person.roles.push(role);
        }
    }
    people
}

fn portrait(t: &Theme, person: &Person, (w, h): (f32, f32), key: String) -> El {
    let pixels = person.photo.and_then(Image::pixels);
    let mut image = el()
        .size(w, h)
        .center()
        .fill(t.surface_2)
        .radius(radius::R3)
        .clip_rounded(radius::R3)
        .a11y_hidden();
    if pixels.as_ref().is_none_or(|p| p.size().0 == 0) {
        let initials: String = person
            .name
            .split_whitespace()
            .filter_map(|s| s.chars().next())
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        image = image.child(text(initials).font(font::DISPLAY_S).color(t.fg_3));
    }
    if let Some(pixels) = pixels {
        image = image.child(
            el().absolute(0., 0.)
                .size(w, h)
                .pixels_fit(&pixels, SurfaceFit::Fill),
        );
    }
    let roles: Vec<_> = person.roles.iter().copied().map(job).collect();
    let roles = roles.join(", ");
    let mut tile = col()
        .key(key)
        .w(w)
        .radius(radius::R3)
        .focusable(true)
        .role("group")
        .label(if roles.is_empty() {
            person.name.to_owned()
        } else {
            format!("{}, {roles}", person.name)
        })
        .child(image)
        .child(
            text(person.name.to_owned())
                .mt(space::S2)
                .w_full()
                .font(font::STRONG)
                .color(t.fg)
                .truncate()
                .help_when_truncated(person.name.to_owned()),
        );
    if !roles.is_empty() {
        tile = tile.child(
            text(roles.clone())
                .w_full()
                .font(font::SMALL)
                .color(t.fg_3)
                .wrap()
                .max_lines(2)
                .help_when_truncated(roles),
        );
    }
    if person.id.is_empty() {
        return tile.focusable(false);
    }
    let id = person.id.to_owned();
    let name = person.name.to_owned();
    kit::focus_ring(tile.role("link").hover_fill(t.surface_1), t)
        .on_press(move |s: &mut State| open(s, &id, &name))
}

/// A shelf of tiles about `target` points wide.
fn lane(win_w: f32, target: f32) -> Lane {
    let gap = if win_w < size::COMPACT_BELOW {
        space::S3
    } else {
        space::S4
    };
    Lane::fill(win_w - 2. * shell::margin(win_w), target, gap)
}

pub(super) fn has_people(item: &Item) -> bool {
    item.cast.iter().any(|p| !p.name.trim().is_empty())
        || item.crew.iter().any(|p| !p.name.trim().is_empty())
}

pub(super) fn people_paging(item: &Item, cx: &Cx<State>) -> (bool, bool) {
    if !has_people(item) {
        return (false, false);
    }
    let count = item.cast.len() + item.crew.len();
    let tile_w = lane(cx.window_width(), PORTRAIT_W).tile;
    Shelf::directions(cx, "detail-person-0", count, tile_w)
}

pub(super) fn has_similar(s: &State, subject: &Item) -> bool {
    if s.is_demo() {
        s.catalog
            .home()
            .into_iter()
            .flat_map(|row| row.items)
            .any(|item| {
                item.id != subject.id
                    && item.kind == subject.kind
                    && item.genres.iter().any(|g| subject.genres.contains(g))
            })
    } else {
        s.online
            .similar
            .get(&subject.id)
            .is_some_and(|ids| ids.iter().any(|id| s.catalog.item(id).is_some()))
    }
}

pub(super) fn similar_paging(s: &State, subject: &Item, cx: &Cx<State>) -> (bool, bool) {
    let count = if s.is_demo() {
        if has_similar(s, subject) { 12 } else { 0 }
    } else {
        s.online.similar.get(&subject.id).map_or(0, Vec::len)
    };
    if count == 0 {
        return (false, false);
    }
    let win_w = cx.window_width();
    let tile_w = lane(win_w, poster_target(win_w)).tile;
    Shelf::directions(cx, "detail-similar-0", count, tile_w)
}

pub(super) fn people(
    item: &Item,
    t: &Theme,
    win_w: f32,
    paging: (bool, bool),
    theme_fp: u64,
    catalog_seq: u64,
) -> Option<El> {
    if item.cast.is_empty() && item.crew.is_empty() {
        return None;
    }
    let version = (
        theme_fp,
        catalog_seq,
        item.id.as_str(),
        win_w.to_bits(),
        paging,
    );
    Some(memo("detail-people", version, || {
        let people = credits(item);
        if people.is_empty() {
            return el();
        }
        let heading = match (item.cast.is_empty(), item.crew.is_empty()) {
            (true, _) => tr("detail.crew"),
            (_, true) => tr("detail.cast"),
            _ => tr("detail.cast_crew"),
        };
        let lane = lane(win_w, PORTRAIT_W);
        let h = (lane.tile * 1.4).round();
        Shelf::new("detail-people", heading)
            .compact(win_w < size::COMPACT_BELOW)
            .paging(paging)
            .tiles(
                people
                    .iter()
                    .enumerate()
                    .map(|(i, p)| portrait(t, p, (lane.width(i), h), format!("detail-person-{i}"))),
            )
            .build(t)
            .mt(space::S5)
    }))
}

pub(super) fn similar(
    s: &State,
    subject: &Item,
    t: &Theme,
    win_w: f32,
    paging: (bool, bool),
    theme_fp: u64,
    catalog_seq: u64,
) -> Option<El> {
    let similar_len = if s.is_demo() {
        0
    } else {
        s.online.similar.get(&subject.id)?.len()
    };
    let version = (
        theme_fp,
        catalog_seq,
        subject.id.as_str(),
        similar_len,
        win_w.to_bits(),
        paging,
    );
    Some(memo("detail-similar", version, || {
        let items: Vec<_> = if s.is_demo() {
            let mut seen = HashSet::new();
            s.catalog
                .home()
                .into_iter()
                .flat_map(|row| row.items)
                .filter(|item| {
                    item.id != subject.id
                        && item.kind == subject.kind
                        && item.genres.iter().any(|g| subject.genres.contains(g))
                        && seen.insert(&item.id)
                })
                .take(12)
                .collect()
        } else {
            s.online
                .similar
                .get(&subject.id)
                .map(|ids| ids.iter().filter_map(|id| s.catalog.item(id)).collect())
                .unwrap_or_default()
        };
        if items.is_empty() {
            return el();
        }
        let lane = lane(win_w, poster_target(win_w));
        Shelf::new("detail-similar", tr("detail.similar"))
            .compact(win_w < size::COMPACT_BELOW)
            .paging(paging)
            .tiles(items.into_iter().enumerate().map(|(i, item)| {
                home::poster(
                    &s.catalog,
                    item,
                    t,
                    (lane, i),
                    &format!("detail-similar-{i}"),
                )
            }))
            .build(t)
            .mt(space::S5)
    }))
}

pub(super) fn open(s: &mut State, id: &str, _name: &str) {
    #[cfg(any(debug_assertions, test))]
    if s.is_demo() {
        let titles = s
            .catalog
            .items()
            .iter()
            .filter(|item| {
                item.cast.iter().any(|c| c.person_id == id)
                    || item.crew.iter().any(|c| c.person_id == id)
            })
            .map(|i| i.id.clone())
            .collect();
        s.online.people.insert(
            id.into(),
            crate::model::Person {
                name: _name.to_owned(),
                titles,
                ..Default::default()
            },
        );
    }
    s.go(Route::Person(id.to_owned()));
}

pub fn person(s: &State, t: &Theme, cx: &mut Cx<State>, id: &str) -> El {
    let win = cx.window_width();
    let mut body = col()
        .key("person")
        .w_full()
        .padding(shell::margin(win))
        .gap(space::S5);
    if let Some(p) = s.online.people.get(id) {
        let mut bio = col()
            .grow(1.)
            .shrink()
            .min_w(0.)
            .max_w(720.)
            .gap(space::S3)
            .child(
                text(p.name.clone())
                    .key("person-name")
                    .font(font::DISPLAY_S)
                    .color(t.fg)
                    .wrap()
                    .role("heading"),
            );
        let facts = [
            p.birth_date
                .as_ref()
                .filter(|v| !v.is_empty())
                .map(|v| trf!("detail.born", date = v)),
            p.birthplace.clone(),
            p.death_date
                .as_ref()
                .filter(|v| !v.is_empty())
                .map(|v| trf!("detail.died", date = v)),
        ]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>();
        if !facts.is_empty() {
            bio = bio.child(
                text(facts.join(" · "))
                    .font(font::BODY)
                    .color(t.fg_3)
                    .wrap(),
            );
        }
        if let Some(words) = p.bio.as_ref().filter(|v| !v.trim().is_empty()) {
            bio = bio.child(
                text(words.clone())
                    .font(font::BODY_L)
                    .color(t.fg_2)
                    .wrap()
                    .w_full(),
            );
        }
        let mut top = rune::row().items_start().w_full().gap(space::S5);
        if let Some(photo) = p.photo.as_ref().and_then(Image::pixels) {
            let w = (win * 0.22).min(220.);
            top = top.child(
                el().size(w, w * 1.4)
                    .clip_rounded(radius::R3)
                    .pixels_fit(&photo, SurfaceFit::Fill)
                    .a11y_hidden(),
            );
        }
        body = body.child(top.child(bio));
        let lane = lane(win, poster_target(win));
        let titles = p.titles.iter().filter_map(|id| s.catalog.item(id));
        if !p.titles.is_empty() {
            body = body
                .child(
                    text(tr("detail.in_library"))
                        .font(font::HEAD_M)
                        .role("heading")
                        .color(t.fg),
                )
                .child(rune::row().w_full().flex_wrap().gap(lane.gap).children(
                    titles.enumerate().map(|(i, item)| {
                        home::poster(&s.catalog, item, t, (lane, i), &format!("person-title-{i}"))
                    }),
                ));
        }
    }
    shell::page(s, t, cx, shell::Page::new(body))
}
