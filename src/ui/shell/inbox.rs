//! Notifications belong to the selected profile. A count is enough while the
//! popover is closed. Fetch the full list only when requested.

use super::bar;
use crate::app::{Route, Session, State, online};
use crate::backend::ErrorMessage;
use crate::backend::Inbox;
use crate::i18n::tr;
use crate::model::{PictureRef, format};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{
    font, icons,
    kit::{Button, IconButton},
};
use rune::{El, Tx, col, el, icon, row, text};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// A row's poster.
const POSTER: (f32, f32) = (40., 60.);

#[derive(Default)]
pub struct Notifications {
    pub unread: u32,
    pub(crate) inbox: Inbox,
    pub(crate) error: Option<String>,
    pub(crate) loading: bool,
    next_count: f64,
    counting: bool,
    generation: u64,
    /// What was chosen while another call was on its way.
    waiting: Vec<Change>,
}

/// Something to mark as read.
struct Change {
    /// One notification, or all of them.
    id: Option<String>,
    /// Hides it here as well.
    hide: bool,
    /// What was on screen when it was chosen. Anything newer stays unread.
    through: String,
}

#[cfg(test)]
pub(crate) fn idle(s: &State) -> bool {
    let n = &s.shell.notifications;
    // A write resets next_count to zero. The list can finish before poll starts the count.
    !n.loading && !n.counting && n.next_count > 0.
}

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) {
    if s.session != Session::SignedIn || matches!(s.route, Route::Player(_)) {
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

pub(crate) fn load(s: &mut State) {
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
            if result.is_err() {
                n.waiting.clear();
            }
            match result {
                Ok(inbox) => {
                    n.inbox = inbox;
                    next(s);
                }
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

/// The notifications this device still shows.
pub(crate) fn shown(s: &State) -> Vec<&lumen_silo::Notification> {
    let hidden = scope(s).and_then(|key| s.connection.dismissed.get(&key));
    s.shell
        .notifications
        .inbox
        .items
        .iter()
        .filter(|e| !hidden.is_some_and(|ids| ids.contains(&e.id)))
        .collect()
}

pub(crate) fn dismiss(s: &mut State, ids: impl IntoIterator<Item = String>) {
    let Some(scope) = scope(s) else {
        return;
    };
    let hidden = s.connection.dismissed.entry(scope).or_default();
    let ids: Vec<_> = ids.into_iter().filter(|id| !hidden.contains(id)).collect();
    hidden.splice(..0, ids);
    hidden.truncate(100);
    s.connection.save();
}

/// Goes on with what waited. False when nothing did.
fn next(s: &mut State) -> bool {
    let waiting = &mut s.shell.notifications.waiting;
    if waiting.is_empty() {
        return false;
    }
    let change = waiting.remove(0);
    send(s, change);
    true
}

pub(crate) fn mark(s: &mut State, id: Option<String>, hide: bool) {
    let n = &mut s.shell.notifications;
    let through = n.inbox.read_cutoff.clone();
    let change = Change { id, hide, through };
    if n.loading {
        n.waiting.push(change);
    } else {
        send(s, change);
    }
}

fn send(s: &mut State, change: Change) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let Change { id, hide, through } = change;
    let n = &mut s.shell.notifications;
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
            if result.is_err() {
                // One message covers what waited behind it.
                n.waiting.clear();
            }
            match result {
                Ok(()) if next(s) => {}
                Ok(()) if s.menus.is(bar::BELL_MENU) || s.route == Route::Inbox => load(s),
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
    let entries = shown(s);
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
    // Lines up with the heading and with what the rows hold.
    let message = || col().w_full().px(space::S2).gap(space::S3);
    if let Some(error) = &n.error {
        return body.child(
            message().child(note(error)).child(
                Button::new(tr("common.try_again"))
                    .build(t)
                    .key("inbox-retry")
                    .on_press(load),
            ),
        );
    }
    if entries.is_empty() {
        return body.child(message().child(note(if n.loading {
            tr("inbox.checking")
        } else {
            tr("inbox.empty")
        })));
    }
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let mut list = col()
        .w_full()
        .max_h((h - 160.).clamp(110., 420.))
        .scroll(rune::ScrollSpec::default());
    for entry in entries {
        let id = entry.id.clone();
        let unread = entry.read_at.is_none();
        let words = col()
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
            .child(note(&entry.detail(now)));
        let mut content = row()
            .grow(1.)
            .shrink()
            .min_w(0.)
            .gap(space::S3)
            .items_center()
            .child(picture(s, t, entry, POSTER))
            .child(words);
        if let Some(route) = target(s, entry) {
            let read = id.clone();
            content = content
                .role("link")
                .focusable(true)
                .label(entry.label())
                .on_press(move |s: &mut State| {
                    if unread {
                        mark(s, Some(read.clone()), false);
                    }
                    bar::go(s, route.clone());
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
            .child(content);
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

/// The page a notice leads to. A title that is not in the library has only its request page,
/// which goes away with the server's requests.
pub(crate) fn target(s: &State, entry: &lumen_silo::Notification) -> Option<Route> {
    if let Some(id) = entry.series_id.clone().filter(|id| !id.is_empty()) {
        return Some(Route::Detail(id));
    }
    let (media, id) = entry.requested()?;
    s.requests.available().then_some(Route::Request(media, id))
}

/// The poster of the title a notification is about, or a bell when it is about none.
pub(crate) fn picture(
    s: &State,
    t: &Theme,
    entry: &lumen_silo::Notification,
    (w, h): (f32, f32),
) -> El {
    let frame = el().size(w, h).clip_rounded(radius::R1).a11y_hidden();
    let Some(title) = entry.title() else {
        return frame
            .fill(t.line_2)
            .items_center()
            .justify_center()
            .child(icon(&icons::BELL, 20.).color(t.fg_3));
    };
    let mut source = PictureRef::new(title);
    source.remote = entry.poster();
    frame.child(s.poster(&source).el(t, w, h))
}

pub(crate) trait NotificationText {
    fn event(&self) -> String;
    fn title(&self) -> Option<&str>;
    fn label(&self) -> String;
    fn detail(&self, now: OffsetDateTime) -> String;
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

    fn title(&self) -> Option<&str> {
        self.series_title
            .as_deref()
            .filter(|v| !v.is_empty())
            .or_else(|| self.flag("title"))
    }

    fn label(&self) -> String {
        self.title().map_or_else(|| self.event(), str::to_owned)
    }

    fn detail(&self, now: OffsetDateTime) -> String {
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
        if let Ok(at) = OffsetDateTime::parse(&self.created_at, &Rfc3339) {
            words.push(format::ago(at, now));
        }
        words.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::requests::{Media, Requests};
    use rune::{Env, Runtime};

    fn open(inbox: serde_json::Value) -> Runtime<State> {
        let mut s = State {
            session: Session::SignedIn,
            route: Route::Home,
            ..State::default()
        };
        s.shell.notifications.inbox = serde_json::from_value(inbox).unwrap();
        s.menus.toggle(bar::BELL_MENU, &[]);
        let mut rt = Runtime::new(s, crate::ui::view, (1000., 700.), Env::default());
        rt.frame(0.);
        rt.frame(1.);
        rt
    }

    fn left(rt: &Runtime<State>, words: &str) -> f32 {
        rt.elements()
            .into_iter()
            .find(|e| e.text.as_deref() == Some(words))
            .unwrap_or_else(|| panic!("no {words:?}"))
            .rect[0]
    }

    #[test]
    fn an_empty_inbox_lines_up_with_its_heading() {
        let rt = open(serde_json::json!({ "items": [], "read_cutoff": "" }));
        assert_eq!(
            left(&rt, "Notifications"),
            left(&rt, "No notifications to show.")
        );
    }

    #[test]
    fn a_notice_about_a_request_opens_its_title() {
        let notice = |kind: &str, series: &str| -> lumen_silo::Notification {
            serde_json::from_value(serde_json::json!({
                "id": "1", "type": kind, "series_id": series, "created_at": "",
                "reason_flags": {"request_id": "7", "tmdb_id": 949, "media_type": "movie",
                    "title": "Heat", "poster_path": "/heat.jpg"},
            }))
            .unwrap()
        };
        let mut s = State::default();
        let declined = notice("request.declined", "");
        assert_eq!(target(&s, &declined), None);
        s.requests = Requests::sample();
        let request = Route::Request(Media::Movie, 949);
        assert_eq!(target(&s, &declined), Some(request.clone()));
        assert_eq!(target(&s, &notice("request.approved", "")), Some(request));
        assert_eq!(
            target(&s, &notice("request.fulfilled", "heat")),
            Some(Route::Detail("heat".into()))
        );
        assert_eq!(target(&s, &notice("issue.resolved", "")), None);
    }

    #[test]
    fn the_poster_opens_the_title_too() {
        let mut rt = open(serde_json::json!({ "read_cutoff": "", "items": [{
            "id": "1", "type": "request.fulfilled", "series_id": "dune", "series_title": "Dune",
            "poster_url": "/api/v2/artwork/dune", "created_at": "2025-12-01T12:00:00.000Z",
            "read_at": "2025-12-02T12:00:00.000Z"
        }]}));
        let edge = left(&rt, "Notifications");
        assert_eq!(
            left(&rt, "Now available · 1 Dec 2025"),
            edge + POSTER.0 + space::S3
        );
        assert_eq!(
            rt.state.shell.notifications.inbox.items[0]
                .poster()
                .unwrap()
                .address(),
            "/api/v2/artwork/dune"
        );
        let row = rt.presented("notification-1").unwrap().0;
        let (x, y) = (edge + POSTER.0 / 2., row[1] + row[3] / 2.);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.1);
        assert_eq!(rt.state.route, Route::Detail("dune".into()));
    }
}
