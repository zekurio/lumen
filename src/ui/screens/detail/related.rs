//! People and recommendations below the synopsis and episode picker.

use std::collections::{HashMap, HashSet};

use rune::{Cx, El, SurfaceFit, col, el, text};

use crate::app::State;
use crate::backend::Image;
use crate::model::Item;
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::{
    font,
    kit::{self, tile::Shelf},
    screens::home,
    shell,
};

struct Person<'a> {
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

fn portrait(t: &Theme, person: &Person, w: f32, key: String) -> El {
    let h = w * 1.4;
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
    let roles = person.roles.join(", ");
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
    kit::focus_ring(tile, t)
}

fn width(cx: &Cx<State>, desired: f32) -> f32 {
    let w = cx.window_width();
    let gap = if w < size::COMPACT_BELOW {
        space::S3
    } else {
        space::S4
    };
    let span = w - 2. * shell::margin(w) + gap;
    span / (span / (desired + gap)).round().max(1.) - gap
}

pub(super) fn people(item: &Item, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let people = credits(item);
    if people.is_empty() {
        return None;
    }
    let heading = match (item.cast.is_empty(), item.crew.is_empty()) {
        (true, _) => "Crew",
        (_, true) => "Cast",
        _ => "Cast & crew",
    };
    let w = width(cx, 128.);
    let paging = Shelf::directions(cx, "detail-person-0", people.len(), w);
    Some(
        Shelf::new("detail-people", heading)
            .compact(cx.window_width() < size::COMPACT_BELOW)
            .paging(paging)
            .tiles(
                people
                    .iter()
                    .enumerate()
                    .map(|(i, p)| portrait(t, p, w, format!("detail-person-{i}"))),
            )
            .build(t)
            .mt(space::S5),
    )
}

pub(super) fn similar(s: &State, subject: &Item, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let items: Vec<_> = if s.demo {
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
            .get(&subject.id)?
            .iter()
            .filter_map(|id| s.catalog.item(id))
            .collect()
    };
    if items.is_empty() {
        return None;
    }
    let w = width(cx, 176.);
    let paging = Shelf::directions(cx, "detail-similar-0", items.len(), w);
    Some(
        Shelf::new("detail-similar", "More like this")
            .compact(cx.window_width() < size::COMPACT_BELOW)
            .paging(paging)
            .tiles(items.into_iter().enumerate().map(|(i, item)| {
                home::poster(&s.catalog, item, t, w, &format!("detail-similar-{i}"))
            }))
            .build(t)
            .mt(space::S5),
    )
}
