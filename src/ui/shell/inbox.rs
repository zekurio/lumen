//! Notifications belong to the selected profile. A count is enough while the
//! popover is closed. Fetch the full list only when requested.

use super::bar;
use crate::app::{Route, Session, State, online};
use crate::backend::Inbox;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{font, icons, kit::Button};
use rune::{El, Tx, col, el, icon, row, text};

#[derive(Default)]
pub struct Notifications {
    pub unread: u32,
    inbox: Inbox,
    error: Option<String>,
    loading: bool,
    next_count: f64,
    counting: bool,
    generation: u64,
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) {
    if s.is_demo() || s.session != Session::SignedIn || matches!(s.route, Route::Player(_)) {
        return;
    }
    let n = &mut s.online.notifications;
    if n.counting {
        return;
    }
    if now < n.next_count {
        tx.wake_at(n.next_count);
        return;
    }
    let Some(client) = s.client.clone() else {
        return;
    };
    n.counting = true;
    let generation = n.generation;
    s.jobs.run(
        move || client.unread(),
        move |s, result, tx| {
            let n = &mut s.online.notifications;
            n.counting = false;
            if generation == n.generation {
                n.next_count = tx.clock() + 120.;
                match result {
                    Ok(count) => n.unread = count,
                    Err(
                        reason @ (crate::backend::Error::Expired | crate::backend::Error::Locked),
                    ) => online::error(s, reason, tx),
                    Err(_) => {}
                }
            }
        },
    );
}

pub fn toggle(s: &mut State) {
    s.menus.toggle(bar::BELL_MENU, &[]);
    if s.menus.is(bar::BELL_MENU) {
        load(s);
    }
}

fn load(s: &mut State) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let n = &mut s.online.notifications;
    if n.loading {
        return;
    }
    n.loading = true;
    n.error = None;
    s.jobs.run(
        move || client.inbox(),
        |s, result, tx| {
            let n = &mut s.online.notifications;
            n.loading = false;
            match result {
                Ok(inbox) => n.inbox = inbox,
                Err(error @ (crate::backend::Error::Expired | crate::backend::Error::Locked)) => {
                    online::error(s, error, tx)
                }
                Err(error) => n.error = Some(error.message()),
            }
        },
    );
}

fn mark(s: &mut State, id: Option<String>) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let n = &mut s.online.notifications;
    if n.loading {
        return;
    }
    let through = n.inbox.read_cutoff.clone();
    n.loading = true;
    n.generation += 1;
    s.jobs.run(
        move || client.read_notifications(id.as_deref(), &through),
        |s, result, tx| {
            let n = &mut s.online.notifications;
            n.loading = false;
            n.next_count = 0.;
            match result {
                Ok(()) if s.menus.is(bar::BELL_MENU) => load(s),
                Ok(()) => {}
                Err(reason) => online::error(s, reason, tx),
            }
        },
    );
}

pub fn view(s: &State, t: &Theme, h: f32) -> El {
    let n = &s.online.notifications;
    let mut header = row()
        .gap(space::S2)
        .items_center()
        .child(icon(&icons::BELL, 16.).color(t.fg_3).a11y_hidden())
        .child(
            text("Notifications")
                .font(font::HEAD_S)
                .color(t.fg)
                .role("heading")
                .grow(1.),
        );
    if !n.inbox.read_cutoff.is_empty() && n.inbox.items.iter().any(|e| e.read_at.is_none()) {
        header = header.child(
            Button::new("Mark all read")
                .quiet()
                .disabled(n.loading)
                .build(t)
                .key("inbox-read-all")
                .on_press(|s: &mut State| mark(s, None)),
        );
    }
    let body = col()
        .w(310.)
        .padding(space::S1)
        .gap(space::S2)
        .child(header);
    let note = |words: &str| {
        text(words.to_owned())
            .font(font::SMALL)
            .color(t.fg_3)
            .wrap()
            .w_full()
    };
    if let Some(message) = &n.error {
        return body.child(note(message)).child(
            Button::new("Try again")
                .build(t)
                .key("inbox-retry")
                .on_press(load),
        );
    }
    if n.inbox.items.is_empty() {
        return body.child(note(if n.loading {
            "Checking for updates…"
        } else {
            "No notifications yet."
        }));
    }
    let mut list = col()
        .w_full()
        .max_h((h - 160.).clamp(110., 420.))
        .scroll(rune::ScrollSpec::default());
    for entry in &n.inbox.items {
        let id = entry.id.clone();
        let unread = entry.read_at.is_none();
        let series = entry.series_id.clone().filter(|id| !id.is_empty());
        let dot = el()
            .size(6., 6.)
            .radius(radius::FULL)
            .fill(if unread { t.accent } else { t.surface_3 })
            .a11y_hidden();
        let item = row()
            .w_full()
            .gap(space::S2)
            .items_center()
            .padding(space::S2)
            .radius(radius::R2)
            .key(format!("notification-{id}"))
            .hover_fill(t.line_2)
            .child(dot)
            .child(
                col()
                    .grow(1.)
                    .shrink()
                    .gap(space::S1)
                    .child(
                        text(entry.label())
                            .font(font::STRONG)
                            .color(if unread { t.fg } else { t.fg_2 })
                            .wrap(),
                    )
                    .child(note(&entry.detail())),
            );
        list = list.child(if unread || series.is_some() {
            item.focusable(true)
                .label(entry.label())
                .on_press(move |s: &mut State| {
                    if unread {
                        mark(s, Some(id.clone()));
                    }
                    if let Some(series) = &series {
                        bar::go(s, Route::Detail(series.clone()));
                    }
                })
        } else {
            item
        });
    }
    body.child(list)
}
