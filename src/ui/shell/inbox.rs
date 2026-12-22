//! Notifications belong to the selected profile. A count is enough while the
//! popover is closed. Fetch the full list only when requested.

use super::bar;
use crate::app::{Route, Session, State, online};
use crate::backend::ErrorMessage;
use crate::backend::Inbox;
use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{
    font, icons,
    kit::{Button, IconButton},
};
use rune::{El, Tx, col, row, text};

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

#[cfg(any(debug_assertions, test))]
pub(super) fn sample(s: &mut State) {
    let n = &mut s.shell.notifications;
    n.unread = 1;
    n.inbox=serde_json::from_value(serde_json::json!({"read_cutoff":"snapshot","items":[
        {"id":"a","type":"episode.available","series_title":"Tidewater","season_number":2,"episode_number":7,"episode_title":"The Breakwater","created_at":"2026-12-20"},
        {"id":"b","type":"request.approved","reason_flags":{"title":"The Long Harvest"},"created_at":"2026-12-19","read_at":"2026-12-19"}
    ]})).unwrap();
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) {
    if s.is_demo() || s.session != Session::SignedIn || matches!(s.route, Route::Player(_)) {
        return;
    }
    let n = &mut s.shell.notifications;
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
            let n = &mut s.shell.notifications;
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
    let n = &mut s.shell.notifications;
    if n.loading {
        return;
    }
    n.loading = true;
    n.error = None;
    s.jobs.run(
        move || client.inbox(),
        |s, result, tx| {
            let n = &mut s.shell.notifications;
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

// Silo has no delete operation. Keep only opaque ids, bounded per server and profile.
fn scope(s: &State) -> Option<String> {
    Some(format!(
        "{}#{}",
        s.server.as_ref()?.url,
        s.catalog.profile()?.id
    ))
}

fn dismiss(s: &mut State, ids: impl IntoIterator<Item = String>) {
    let Some(scope) = scope(s) else {
        return;
    };
    let hidden = s.connection.dismissed.entry(scope).or_default();
    let ids: Vec<_> = ids.into_iter().filter(|id| !hidden.contains(id)).collect();
    hidden.splice(..0, ids);
    hidden.truncate(100);
    s.connection.save();
}

fn mark(s: &mut State, id: Option<String>, hide: bool) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let n = &mut s.shell.notifications;
    if n.loading {
        return;
    }
    let through = n.inbox.read_cutoff.clone();
    let dismissed = if hide { id.clone() } else { None };
    n.loading = true;
    n.generation += 1;
    s.jobs.run(
        move || client.read_notifications(id.as_deref(), &through),
        move |s, result, tx| {
            if result.is_ok()
                && let Some(id) = dismissed
            {
                dismiss(s, [id]);
            }
            let n = &mut s.shell.notifications;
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
    let n = &s.shell.notifications;
    let mut header = row()
        .gap(space::S2)
        .items_center()
        .w_full()
        .px(space::S2)
        .child(
            text(tr("common.notifications"))
                .font(font::HEAD_S)
                .color(t.fg)
                .role("heading")
                .grow(1.),
        );
    let hidden = scope(s).and_then(|key| s.connection.dismissed.get(&key));
    let entries: Vec<_> = n
        .inbox
        .items
        .iter()
        .filter(|e| !hidden.is_some_and(|ids| ids.contains(&e.id)))
        .collect();
    if !n.inbox.read_cutoff.is_empty()
        && (n.unread > 0 || entries.iter().any(|e| e.read_at.is_none()))
    {
        header = header.child(
            Button::new(tr("inbox.mark_all_read"))
                .quiet()
                .disabled(n.loading)
                .build(t)
                .key("inbox-read-all")
                .on_press(|s: &mut State| mark(s, None, false)),
        );
    } else if entries.iter().any(|entry| entry.read_at.is_some()) {
        header = header.child(
            Button::new(tr("inbox.dismiss_read"))
                .quiet()
                .disabled(n.loading)
                .build(t)
                .help(tr("inbox.dismiss_read_help"))
                .key("inbox-dismiss-read")
                .on_press(|s: &mut State| {
                    let ids = s
                        .shell
                        .notifications
                        .inbox
                        .items
                        .iter()
                        .filter(|e| e.read_at.is_some())
                        .map(|e| e.id.clone())
                        .collect::<Vec<_>>();
                    dismiss(s, ids);
                }),
        );
    }
    let body = col()
        .w(400.)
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
            Button::new(tr("common.try_again"))
                .build(t)
                .key("inbox-retry")
                .on_press(load),
        );
    }
    if entries.is_empty() {
        return body.child(note(if n.loading {
            tr("inbox.checking")
        } else {
            tr("inbox.empty")
        }));
    }
    let mut list = col()
        .w_full()
        .max_h((h - 160.).clamp(110., 420.))
        .scroll(rune::ScrollSpec::default());
    for entry in entries {
        let id = entry.id.clone();
        let unread = entry.read_at.is_none();
        let series = entry.series_id.clone().filter(|id| !id.is_empty());
        let mut words = col()
            .grow(1.)
            .shrink()
            .min_w(0.)
            .gap(space::S1)
            .child(
                text(entry.label())
                    .font(font::STRONG)
                    .color(if unread { t.fg } else { t.fg_2 })
                    .wrap()
                    .w_full(),
            )
            .child(note(&entry.detail()));
        if let Some(series) = series {
            let read = id.clone();
            words = words
                .role("link")
                .focusable(true)
                .label(entry.label())
                .on_press(move |s: &mut State| {
                    if unread {
                        mark(s, Some(read.clone()), false);
                    }
                    bar::go(s, Route::Detail(series.clone()));
                });
        }
        let mut item = row()
            .w_full()
            .gap(space::S2)
            .items_center()
            .padding(space::S2)
            .radius(radius::R2)
            .key(format!("notification-{id}"))
            .hover_fill(t.line_2)
            .child(words);
        if unread {
            let read = id.clone();
            item = item.child(
                IconButton::new(&icons::CHECK, tr("inbox.mark_read"))
                    .sm()
                    .tonal(true)
                    .disabled(n.loading)
                    .build(t)
                    .key(format!("inbox-read-{id}"))
                    .on_press(move |s: &mut State| mark(s, Some(read.clone()), false)),
            );
        }
        list = list.child(
            item.child(
                IconButton::new(
                    &icons::X,
                    if unread {
                        tr("inbox.mark_read_dismiss")
                    } else {
                        tr("inbox.dismiss")
                    },
                )
                .sm()
                .disabled(n.loading)
                .build(t)
                .key(format!("inbox-dismiss-{id}"))
                .on_press(move |s: &mut State| {
                    if unread {
                        mark(s, Some(id.clone()), true);
                    } else {
                        dismiss(s, [id.clone()]);
                    }
                }),
            ),
        );
    }
    body.child(list)
}

trait NotificationText {
    fn event(&self) -> String;
    fn label(&self) -> String;
    fn detail(&self) -> String;
}
impl NotificationText for lumen_silo::Notification {
    fn event(&self) -> String {
        match self.kind.as_str() {
            "episode.available" => tr("inbox.new_episode"),
            "watchlist.available" => tr("inbox.from_watchlist"),
            "request.fulfilled" => tr("inbox.now_available"),
            "request.approved" => tr("inbox.request_approved"),
            "request.declined" => tr("inbox.request_declined"),
            "issue.resolved" => tr("inbox.issue_resolved"),
            "issue.dismissed" => tr("inbox.issue_dismissed"),
            "issue.reply" => tr("inbox.new_reply"),
            "webhook.auto_disabled" => tr("inbox.webhook_disabled"),
            "plugin_destination.auto_disabled" => tr("inbox.destination_disabled"),
            _ => return self.kind.replace(['_', '.'], " "),
        }
        .to_owned()
    }

    fn label(&self) -> String {
        self.series_title
            .clone()
            .filter(|v| !v.is_empty())
            .or_else(|| self.flag("title").map(str::to_owned))
            .unwrap_or_else(|| self.event())
    }

    fn detail(&self) -> String {
        let mut words = Vec::new();
        let event = self.event();
        if self.label() != event {
            words.push(event);
        }
        if self.kind == "request.declined"
            && let Some(reason) = self.flag("reason")
        {
            words.push(reason.to_owned());
        }
        if let (Some(season), Some(episode)) = (self.season_number, self.episode_number) {
            words.push(format!("S{season} E{episode}"));
        }
        if let Some(title) = &self.episode_title
            && !title.is_empty()
        {
            words.push(title.clone());
        }
        if let Some(date) = self.created_at.get(..10) {
            words.push(date.to_owned());
        }
        words.join(" · ")
    }
}
