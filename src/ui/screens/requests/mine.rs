//! Everything the account asked for: what needs the viewer first, then what is on its way, then
//! what has arrived.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use rune::{Cx, El, Tx, VirtualFill, col, el, icon, memo, row, text};
use time::OffsetDateTime;

use super::{Undo, ask, group_name, hub, kind, route, seasons, status_words, tone, with_actions};
use crate::app::requests::{self, Group, MediaRequest, Standing};
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::model::format;
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::kit::{self, Button, request, tile, tv};
use crate::ui::shell::{self, Page};
use crate::ui::{font, icons};

const POSTER: (f32, f32) = (48., 72.);
const ROW: f32 = 88.;
const TRACK: f32 = 168.;
pub(super) const DISCOVER: &str = "requests-discover";

#[derive(Clone)]
enum Entry {
    Heading(Group, usize),
    /// A request, by its place among the account's.
    Request(String),
}

impl Entry {
    fn key(&self) -> String {
        match self {
            Entry::Heading(group, _) => format!("requests-group-{}", *group as u8),
            Entry::Request(id) => row_key(id),
        }
    }
}

/// Whether what was keyed `key` is still on the page. A request that is taken back leaves it.
pub fn holds(s: &State, key: &str) -> bool {
    let row = key.strip_suffix("-undo").unwrap_or(key);
    !row.starts_with(&row_key("")) || super::hub::own(s).iter().any(|r| row_key(&r.id) == row)
}

pub(super) fn row_key(id: &str) -> String {
    format!("request-{id}")
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let w = shell::content_width(s, cx);
    let m = shell::margin(w);
    let entries: Vec<Entry> = requests::groups(s)
        .into_iter()
        .filter(|(_, requests)| !requests.is_empty())
        .flat_map(|(group, requests)| {
            std::iter::once(Entry::Heading(group, requests.len()))
                .chain(requests.into_iter().map(|r| Entry::Request(r.id.clone())))
        })
        .collect();
    let mut body = col()
        .key("my-requests")
        .w_full()
        .pb(space::S7)
        .child(hub::head(s, t, w, hub::Tab::Mine));
    body = if entries.is_empty() {
        body.child(hub::nothing(
            t,
            tr("requests.none"),
            tr("requests.none_help"),
        ))
        .child(
            row().w_full().justify_center().child(
                Button::new(tr("requests.discover"))
                    .primary()
                    .build(t)
                    .key(DISCOVER)
                    .on_press(|s: &mut State| {
                        // At a desk this page is a tab, which stands in the place of the other.
                        if s.history.last() == Some(&Route::Requests) {
                            s.back();
                        } else {
                            s.route = Route::Requests;
                        }
                    }),
            ),
        )
    } else {
        body.child(col().w_full().px((m - space::S3).max(0.)).child(rows(
            s,
            t,
            entries,
            w - 2. * m,
        )))
    };
    let overlays = super::overlays(s, t, cx.window_height());
    shell::page(s, t, cx, Page::new(body).overlays(overlays))
}

fn rows(s: &State, t: &Theme, entries: Vec<Entry>, width: f32) -> El {
    let today = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let rev = (
        t.fingerprint(),
        s.requests.seq(),
        width.to_bits(),
        today.date().to_julian_day(),
    );
    let mut version = DefaultHasher::new();
    rev.hash(&mut version);
    let entries = Rc::new(entries);
    let (keys, built) = (Rc::clone(&entries), Rc::clone(&entries));
    let t = *t;
    col()
        .key("requests-list")
        .role("list")
        .label(tr("requests.mine"))
        .w_full()
        .max_w(1080.)
        .growth(tile::settled())
        .virtual_rows(
            entries.len(),
            ROW,
            move |_: &State, i| Cow::Owned(keys.get(i).map_or_else(String::new, Entry::key)),
            move |s: &State, i| match built.get(i) {
                Some(Entry::Heading(group, count)) => heading(&t, *group, *count, i == 0),
                Some(Entry::Request(id)) => memo(row_key(id), rev, || {
                    let request = s.requests.mine().iter().find(|r| r.id == *id);
                    request.map_or_else(el, |r| line(s, &t, r, width, today))
                }),
                None => el(),
            },
        )
        .virtual_overscan(1., 0.5)
        .virtual_fill(VirtualFill::Budgeted)
        .virtual_rows_version(version.finish())
}

fn heading(t: &Theme, group: Group, count: usize, first: bool) -> El {
    row()
        .px(space::S3)
        .pt(if first { 0. } else { space::S6 })
        .pb(space::S2)
        .gap(space::S2)
        .items_baseline()
        .child(
            text(group_name(group))
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
        )
        .child(
            text(count.to_string())
                .font(font::num(font::BODY))
                .color(t.fg_3)
                .a11y_hidden(),
        )
}

/// What was asked for and when: "Series · Seasons 1–3 · Requested 24 Sep 2026".
fn facts(request: &MediaRequest) -> String {
    let mut facts = vec![kind(request.media).to_owned()];
    if !request.seasons.is_empty() {
        facts.push(seasons::names(&request.seasons));
    }
    if let Some(at) = request.created_at {
        facts.push(trf!("requests.asked_on", date = date(at)));
    }
    facts.join(" · ")
}

pub(super) fn date(at: OffsetDateTime) -> String {
    let at = match time::UtcOffset::local_offset_at(at) {
        Ok(here) => at.to_offset(here),
        Err(_) => at,
    };
    format::date(crate::model::Date::new(
        u16::try_from(at.year()).unwrap_or_default(),
        at.month().into(),
        at.day(),
    ))
}

fn line(s: &State, t: &Theme, request: &MediaRequest, width: f32, now: OffsetDateTime) -> El {
    let key = row_key(&request.id);
    let progress = requests::progress_of_request(request);
    let tone = tone(progress.standing);
    let share = request
        .download
        .as_ref()
        .and_then(|d| d.percent)
        .map(|p| f32::from(p) / 100.);
    let status = status_words(request, &progress);
    let facts = facts(request);
    let picture = super::poster(s, &request.title, &request.poster)
        .el(t, POSTER.0, POSTER.1)
        .clip_rounded(radius::R2)
        .a11y_hidden();
    let ink = |el: El, rest: rune::Color| {
        if t.tv {
            tv::ink(el, t, rest)
        } else {
            el.color(rest)
        }
    };
    let mut words = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(2.)
        .child(
            ink(text(request.title.clone()), t.fg)
                .font(font::SETTING)
                .truncate(),
        )
        .child(ink(text(facts.clone()), t.fg_3).font(font::BODY).truncate());
    if let Some(note) = note(request, now) {
        words = words.child(ink(text(note), t.fg_3).font(font::BODY).truncate());
    }
    // On a lit line the colours of the state would be too pale for the light ground.
    let state = col()
        .w(TRACK)
        .gap(space::S2)
        .child(
            ink(text(status.clone()), t.fg_2)
                .font(font::STRONG)
                .truncate(),
        )
        .child(request::track(
            t,
            tone,
            progress.done,
            progress.current,
            share,
            TRACK,
        ));
    let route = route(request);
    let mut line = row()
        .key(key.clone())
        .w_full()
        .h(ROW)
        .px(space::S3)
        .gap(space::S4)
        .items_center()
        .role("listitem")
        .label(format!("{}, {status}, {facts}", request.title))
        .child(picture)
        .child(words.a11y_hidden());
    if width >= 520. {
        line = line.child(state.a11y_hidden());
    }
    if t.tv {
        line = tv::lit(line, t);
    } else {
        line = kit::focus_ring(
            line.child(quick(s, t, request, &key))
                .radius(radius::R3)
                .focusable(true)
                .hover_fill(t.surface_1)
                .hover_motion(motion::SNAP, motion::SNAP),
            t,
        );
    }
    with_actions(
        line.on_press(move |s: &mut State, _: &mut Tx| s.go(route.clone())),
        &request.id,
        &key,
    )
}

/// The administrator's words for a request that was turned down, or when a download should be
/// done.
fn note(request: &MediaRequest, now: OffsetDateTime) -> Option<String> {
    if let Some(reason) = &request.reason {
        return Some(reason.clone());
    }
    let done = request.download.as_ref()?.expected(now)?;
    Some(trf!(
        "requests.ready_in",
        time = format::runtime((done - now).whole_seconds().try_into().ok()?)
    ))
}

/// The one thing to do about a request at a desk, next to it. The menu has the rest.
fn quick(s: &State, t: &Theme, request: &MediaRequest, key: &str) -> El {
    let slot = row().w(148.).justify_end();
    let button = if requests::progress_of_request(request).standing == Standing::InLibrary {
        let Some(id) = request.library_id.clone() else {
            return slot;
        };
        Button::new(tr("requests.open"))
            .build(t)
            .on_press(move |s: &mut State| s.go(Route::Detail(id.clone())))
    } else {
        let (undo, label) = if requests::can_cancel(request) {
            (Undo::Cancel, tr("requests.cancel"))
        } else if requests::can_remove(s, request) {
            (Undo::Remove, tr("requests.remove"))
        } else {
            return slot.child(icon(&icons::CHEVRON_RIGHT, 20.).color(t.fg_4).a11y_hidden());
        };
        let (id, from) = (request.id.clone(), format!("{key}-undo"));
        Button::new(label)
            .quiet()
            .build(t)
            .on_press(move |s: &mut State| ask(s, undo, &id, &from))
    };
    slot.child(button.key(format!("{key}-undo")))
}
