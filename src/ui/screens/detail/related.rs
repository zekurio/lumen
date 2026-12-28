//! People and recommendations below the synopsis and episode picker.

use std::collections::HashMap;

use rune::{Cx, El, SurfaceFit, col, el, memo, text};

use crate::app::{Route, State};
use crate::i18n::{job, tr, trf};
use crate::model::{ImageRef, Item, Kind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{
    font,
    kit::{
        self,
        tile::{Lane, Shape, Shelf, on_remote, poster_width},
    },
    screens::cards,
    shell,
};

/// The width a portrait aims for.
pub(in crate::ui) const PORTRAIT_W: f32 = 128.;

pub(in crate::ui) struct Person<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub roles: Vec<&'a str>,
    pub photo: Option<&'a ImageRef>,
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

pub(in crate::ui) fn portrait(
    s: &State,
    t: &Theme,
    person: &Person,
    (w, h): (f32, f32),
    key: String,
) -> El {
    let (name, small, lines) = if t.tv {
        (font::STRONG.lh(20.), font::BODY, 2)
    } else {
        (font::STRONG, font::SMALL, 1)
    };
    let pixels = person.photo.and_then(|photo| s.image(photo)?.pixels());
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
    if t.tv {
        image = on_remote(image, t);
    }
    let words = text(person.name.to_owned())
        .mt(if t.tv { space::S4 } else { space::S2 })
        .w_full()
        .font(name)
        .color(t.fg);
    let words = if lines > 1 {
        words.wrap().max_lines(lines)
    } else {
        words.truncate()
    };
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
        .child(words.help_when_truncated(person.name.to_owned()));
    if !roles.is_empty() {
        tile = tile.child(
            text(roles.clone())
                .w_full()
                .font(small)
                .color(t.fg_3)
                .wrap()
                .max_lines(2)
                .help_when_truncated(roles),
        );
    }
    if t.tv {
        tile = tile
            .hover_group()
            .hover_motion(motion::SETTLE, motion::SETTLE);
    }
    if person.id.is_empty() {
        // The remote walks past everyone in the row, also past those without a page.
        return tile.focusable(t.tv);
    }
    let id = person.id.to_owned();
    let name = person.name.to_owned();
    let tile = tile.role("link");
    let tile = if t.tv {
        tile
    } else {
        kit::focus_ring(tile.hover_fill(t.surface_1), t)
    };
    tile.on_press(move |s: &mut State| open(s, &id, &name))
}

/// A shelf of tiles about `target` points wide.
pub(super) fn lane(t: &Theme, win_w: f32, target: f32) -> Lane {
    let gap = if win_w < size::COMPACT_BELOW {
        space::S3
    } else {
        space::S4
    };
    Lane::fill(win_w - 2. * t.margin(win_w), target, gap)
}

pub(super) fn has_people(item: &Item) -> bool {
    item.cast.iter().any(|p| !p.name.trim().is_empty())
        || item.crew.iter().any(|p| !p.name.trim().is_empty())
}

pub(super) fn people_paging(s: &State, t: &Theme, item: &Item, cx: &Cx<State>) -> (bool, bool) {
    if s.tv_mode() {
        return (false, false);
    }
    // Several credits can share one portrait.
    let count = credits(item).len();
    let tile_w = lane(t, shell::content_width(s, cx), PORTRAIT_W).tile;
    Shelf::directions(s, cx, "detail-person-0", count, tile_w)
}

pub(super) fn has_similar(s: &State, subject: &Item) -> bool {
    similar_items(s, subject).next().is_some()
}

fn similar_items<'a>(s: &'a State, subject: &Item) -> impl Iterator<Item = &'a Item> {
    s.online
        .similar
        .get(&subject.id)
        .into_iter()
        .flatten()
        .filter_map(|id| s.catalog.item(id))
}

pub(super) fn similar_paging(s: &State, t: &Theme, subject: &Item, cx: &Cx<State>) -> (bool, bool) {
    if s.tv_mode() {
        return (false, false);
    }
    let count = similar_items(s, subject).count();
    let win_w = shell::content_width(s, cx);
    let tile_w = lane(t, win_w, poster_width(t, win_w)).tile;
    Shelf::directions(s, cx, "detail-similar-0", count, tile_w)
}

/// The virtual list names its rows itself, so a shelf that is to keep its key is not one.
fn section(t: &Theme, shelf: El) -> El {
    col()
        .w_full()
        .mt(if t.tv { space::S6 } else { space::S5 })
        .child(shelf)
}

/// A shelf of the page. From the `first` of them, Up leads back to Play on a television.
fn shelf(key: &str, title: &str, first: bool) -> Shelf {
    let shelf = Shelf::new(key, title);
    if first {
        shelf.above(|_, tx| tx.focus(super::tv::ACTIONS, true))
    } else {
        shelf
    }
}

pub(super) fn people(
    s: &State,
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
        let lane = lane(t, win_w, PORTRAIT_W);
        let h = (lane.tile * 1.4).round();
        let shelf =
            shelf("detail-people", heading, item.kind != Kind::Series)
                .compact(win_w < size::COMPACT_BELOW)
                .paging(paging)
                .size(lane.tile, h)
                .tiles(people.iter().enumerate().map(|(i, p)| {
                    portrait(s, t, p, (lane.width(i), h), format!("detail-person-{i}"))
                }));
        section(t, shelf.build(t))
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
    let similar_len = s.online.similar.get(&subject.id)?.len();
    let version = (
        theme_fp,
        catalog_seq,
        subject.id.as_str(),
        similar_len,
        win_w.to_bits(),
        paging,
    );
    Some(memo("detail-similar", version, || {
        let items: Vec<_> = similar_items(s, subject).collect();
        if items.is_empty() {
            return el();
        }
        let lane = lane(t, win_w, poster_width(t, win_w));
        let first = subject.kind != Kind::Series && !has_people(subject);
        let shelf = shelf("detail-similar", tr("detail.similar"), first)
            .compact(win_w < size::COMPACT_BELOW)
            .paging(paging)
            .size(lane.tile, Shape::Poster.height(lane.tile))
            .tiles(items.into_iter().enumerate().map(|(i, item)| {
                cards::poster(s, item, t, (lane, i), &format!("detail-similar-{i}"))
            }));
        section(t, shelf.build(t))
    }))
}

#[test]
fn paging_counts_visible_portraits_and_titles() {
    use crate::app::Session;
    use crate::model::{CastCredit, Catalog};
    use rune::{Env, Runtime};

    let mut film = Item::new("film", Kind::Movie, "lib", "Film");
    film.cast = (0..20)
        .map(|order| CastCredit {
            person_id: "actor".into(),
            name: "Actor".into(),
            character: format!("Role {order}"),
            photo: None,
            order,
        })
        .collect();
    let other = Item::new("0", Kind::Movie, "lib", "Other");
    let mut s = State {
        session: Session::SignedIn,
        route: Route::Detail("film".into()),
        catalog: Catalog::new(vec![], vec![film, other], vec![], vec![]),
        ..State::default()
    };
    s.online
        .similar
        .insert("film".into(), (0..20).map(|i| i.to_string()).collect());
    let mut rt = Runtime::new(s, crate::ui::view, (1280., 1600.), Env::default());
    rt.frame(0.);
    assert!(rt.find("detail-person-0").is_some());
    assert!(rt.find("detail-similar-0").is_some());
    for key in ["detail-people", "detail-similar"] {
        assert!(rt.find(&format!("{key}-prev")).is_none());
        assert!(rt.find(&format!("{key}-next")).is_none());
    }
}

pub(super) fn open(s: &mut State, id: &str, _name: &str) {
    s.go(Route::Person(id.to_owned()));
}

/// When and where someone was born, and when they died.
pub(super) fn life(p: &crate::model::Person) -> String {
    [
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
    .collect::<Vec<_>>()
    .join(" · ")
}

pub fn person(s: &State, t: &Theme, cx: &mut Cx<State>, id: &str) -> El {
    let win = shell::content_width(s, cx);
    if t.tv {
        let body = super::tv::person(s, t, win, id);
        let bio = super::tv::biography(s, t, id);
        return shell::page(s, t, cx, shell::Page::new(body).overlays(bio));
    }
    let mut body = col()
        .key("person")
        .w_full()
        .padding(t.margin(win))
        .gap(space::S5);
    if let Some(p) = s.online.people.get(id) {
        let mut bio = col()
            .grow(1.)
            .shrink()
            .min_w(0.)
            .max_w(856.)
            .gap(space::S3)
            .child(
                text(p.name.clone())
                    .key("person-name")
                    .font(font::DISPLAY_S)
                    .color(t.fg)
                    .wrap()
                    .role("heading"),
            );
        let facts = life(p);
        if !facts.is_empty() {
            bio = bio.child(text(facts).font(font::BODY).color(t.fg_3).wrap());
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
        if let Some(photo) = p.photo.as_ref().and_then(|photo| s.image(photo)?.pixels()) {
            let w = (win * 0.22).min(220.);
            top = top.child(
                el().size(w, w * 1.4)
                    .clip_rounded(radius::R3)
                    .pixels_fit(&photo, SurfaceFit::Fill)
                    .a11y_hidden(),
            );
        }
        body = body.child(top.child(bio));
        let lane = lane(t, win, poster_width(t, win));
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
                        cards::poster(s, item, t, (lane, i), &format!("person-title-{i}"))
                    }),
                ));
        }
    }
    shell::page(s, t, cx, shell::Page::new(body))
}
