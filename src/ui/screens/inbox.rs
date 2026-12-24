//! What happened to the viewer's titles and requests, as a page for a television. The data and
//! the popover at a desk are in the shell.

use rune::{Cx, El, Key, KeyEvent, Tx, col, row, text};
use time::OffsetDateTime;

use crate::app::State;
use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::kit::{
    self, Button, brand,
    controls::kbd::is_context_menu_shortcut,
    overlay::{Entry, Item, Menu},
    tv::{ink, lit},
};
use crate::ui::shell::{
    self, Page,
    inbox::{NotificationText, dismiss, load, mark, picture, shown, target},
};
use crate::ui::{font, icons, tv};

const ACTIONS: &str = "inbox-actions";
/// Stands in for the lines while there are none, also while they load, so that the remote has
/// a place on the page.
const AGAIN: &str = "inbox-again";
const POSTER: (f32, f32) = (48., 72.);

#[derive(Default)]
pub struct Screen {
    /// The line under the remote. The one that takes its place gets the remote when it goes.
    at: usize,
    /// The notification whose actions are open.
    picked: Option<String>,
    /// The remote has found its place on the page since it opened.
    settled: bool,
}

fn line_key(id: &str) -> String {
    format!("inbox-line-{id}")
}

/// The notifications, newest first.
fn entries(s: &State) -> Vec<&lumen_silo::Notification> {
    let mut entries = shown(s);
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    entries
}

/// Reads a notification and goes to what it is about.
fn open(s: &mut State, id: &str) {
    let Some(entry) = entries(s).into_iter().find(|e| e.id == id) else {
        return;
    };
    let (unread, target) = (entry.read_at.is_none(), target(s, entry));
    if unread {
        mark(s, Some(id.to_owned()), false);
    }
    if let Some(route) = target {
        s.go(route);
    }
}

fn actions(unread: bool) -> Vec<Entry> {
    let mut entries = Vec::new();
    if unread {
        entries.push(
            Item::new("read", tr("inbox.mark_read"))
                .icon(&icons::CHECK)
                .into(),
        );
    }
    entries.push(
        Item::new("dismiss", tr("inbox.dismiss"))
            .icon(&icons::X)
            .into(),
    );
    entries
}

fn act(s: &mut State, action: &str) {
    let Some(id) = s.screens.inbox.picked.take() else {
        return;
    };
    let unread = entries(s).iter().any(|e| e.id == id && e.read_at.is_none());
    match action {
        "read" => mark(s, Some(id), false),
        _ if unread => mark(s, Some(id), true),
        _ => dismiss(s, [id]),
    }
}

/// Lines come and go while the page is open. The remote always has one of them, or the button
/// that is there in their place.
pub fn poll(s: &mut State, tx: &mut Tx) {
    if !s.tv_mode() || s.menus.menu.is_some() {
        return;
    }
    let entries = entries(s);
    let page = &s.screens.inbox;
    let focused = tx.focused();
    let on = entries
        .iter()
        .position(|e| focused == Some(line_key(&e.id).as_str()));
    // The account sheet leads here and gives the focus back to the avatar.
    let arrives = !page.settled && focused == Some(shell::AVATAR);
    let gone = on.is_none() && focused.is_some_and(|key| key.starts_with("inbox-line-"));
    let at = on.unwrap_or(page.at);
    if focused.is_none() || arrives || gone || focused == Some(AGAIN) && !entries.is_empty() {
        let line = entries.get(at).or(entries.last());
        tx.focus(line.map_or(AGAIN.into(), |e| line_key(&e.id)), true);
    }
    s.screens.inbox.at = at;
    s.screens.inbox.settled = true;
}

fn line(s: &State, t: &Theme, entry: &lumen_silo::Notification, now: OffsetDateTime) -> El {
    let id = entry.id.clone();
    let unread = entry.read_at.is_none();
    let (title, detail) = (entry.label(), entry.detail(now));
    let words = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(space::S1)
        .child(
            ink(text(title.clone()), t, if unread { t.fg } else { t.fg_2 })
                .font(font::HEAD_M)
                .truncate(),
        )
        .child(
            ink(text(detail.clone()), t, t.fg_3)
                .font(font::BODY_L)
                .wrap()
                .max_lines(2),
        )
        .a11y_hidden();
    let new = unread.then(|| {
        ink(text(tr("inbox.new")), t, t.accent_text)
            .font(font::SETTING)
            .a11y_hidden()
    });
    let spoken = if unread {
        format!("{}, {title}, {detail}", tr("inbox.new"))
    } else {
        format!("{title}, {detail}")
    };
    let pick = id.clone();
    lit(
        row()
            .w_full()
            .px(space::S4)
            .py(space::S3)
            .gap(space::S4)
            .items_center()
            .role(if target(s, entry).is_some() {
                "link"
            } else {
                "button"
            })
            .label(spoken)
            .child(picture(s, t, entry, POSTER))
            .child(words)
            .children(new),
        t,
    )
    .key(line_key(&id))
    .on_key(move |s: &mut State, ev: &KeyEvent, _: &mut Tx| {
        let menu = ev.key == Key::ContextMenu || is_context_menu_shortcut(ev);
        if menu {
            s.screens.inbox.picked = Some(pick.clone());
            s.menus.show(ACTIONS, &actions(unread));
        }
        menu
    })
    .on_press(move |s: &mut State| open(s, &id))
}

/// The page while it has nothing to list.
fn message(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::SETTING)
        .color(t.fg_2)
        .wrap()
        .role("status")
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let n = &s.shell.notifications;
    let entries = entries(s);
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let unread = n.unread > 0 || entries.iter().any(|e| e.read_at.is_none());
    let mut head = row()
        .w_full()
        .min_h(kit::tv::HEAD)
        .gap(space::S4)
        .items_center()
        .child(kit::tv::page_title(t, tr("common.notifications")).grow(1.));
    if n.loading && !entries.is_empty() {
        head = head.child(brand::loader(t, cx, 20.).a11y_hidden());
    }
    if unread && !n.inbox.read_cutoff.is_empty() {
        head = head.child(
            Button::new(tr("inbox.mark_all_read"))
                .build(t)
                .key("inbox-read-all")
                .on_press(|s: &mut State| mark(s, None, false)),
        );
    }
    let mut body = col()
        .w_full()
        .px(size::MARGIN_TV)
        .pt(kit::tv::TOP)
        .pb(space::S7)
        .gap(kit::tv::BELOW)
        .child(tv::top(head))
        .on_mount(|s: &mut State, _: &mut Tx| load(s));
    if let Some(error) = &n.error {
        body = body.child(message(t, error).role("alert"));
    }
    if !entries.is_empty() {
        let lines = entries.iter().enumerate().map(|(i, entry)| {
            let line = line(s, t, entry, now);
            if i == 0 {
                return tv::top(line);
            }
            let key = line_key(&entry.id);
            line.on_focus_within_change(move |s: &mut State, on: bool, tx: &mut Tx| {
                if on && s.tv_mode() && tx.focus_visible() {
                    tx.scroll_center(key.clone());
                }
            })
        });
        // Lines hold their words further in, so they start before the title does.
        body = body.child(col().gap(kit::tv::LINES).mx(-space::S4).children(lines));
    } else {
        let words = if n.loading {
            tr("inbox.checking")
        } else if n.error.is_some() {
            tr("common.try_again")
        } else {
            body = body.child(message(t, tr("inbox.empty")));
            tr("inbox.again")
        };
        body = body.child(
            row()
                .key("inbox-none")
                .gap(space::S4)
                .items_center()
                .child(Button::new(words).build(t).key(AGAIN).on_press(load))
                .children(n.loading.then(|| brand::loader(t, cx, 24.).a11y_hidden())),
        );
    }
    let mut page = Page::new(body);
    if let Some(entry) = entries
        .iter()
        .find(|e| s.screens.inbox.picked.as_ref() == Some(&e.id))
    {
        let items = actions(entry.read_at.is_none());
        page = page.overlays(
            Menu::new(ACTIONS, &line_key(&entry.id), &items)
                .label(&entry.detail(now))
                .subject(&entry.label())
                .build(
                    t,
                    &s.menus,
                    |s: &mut State| &mut s.menus,
                    |s, action, _| act(s, action),
                ),
        );
    }
    shell::page(s, t, cx, page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Route, Session};
    use crate::ui::tv::testing::Remote;
    use lumen_silo::test_server::Server;
    use serde_json::json;
    use std::{
        collections::HashSet,
        sync::{Arc, Mutex},
    };

    /// What a test has changed at the server.
    #[derive(Default)]
    struct Silo {
        down: bool,
        empty: bool,
        read: HashSet<usize>,
    }

    /// Three notifications, the oldest first and already read.
    fn silo(state: Arc<Mutex<Silo>>) -> Server {
        Server::new(move |path, _, _| {
            let mut silo = state.lock().unwrap();
            if !path.starts_with("/api/v2/notifications") || silo.down {
                return (500, Vec::new());
            }
            let read = |n| n == 0 || silo.read.contains(&n);
            if path.ends_with("unread-count") {
                let count = (0..3).filter(|n| !read(*n)).count();
                return (200, json!({ "count": count }).to_string().into_bytes());
            }
            if path.ends_with("read-all") {
                silo.read.extend([1, 2]);
                return (204, Vec::new());
            }
            if let Some(n) = path
                .strip_prefix("/api/v2/notifications/n")
                .and_then(|rest| rest.strip_suffix("/read"))
            {
                silo.read.insert(n.parse().unwrap());
                return (204, Vec::new());
            }
            let shown = if silo.empty { 0 } else { 3 };
            let items: Vec<_> = (0..shown)
                .map(|n| {
                    json!({"id": format!("n{n}"), "type": "request.fulfilled",
                           "series_id": format!("film-{n}"), "series_title": format!("Film {n}"),
                           "created_at": format!("2025-12-0{}T12:00:00.000Z", n + 1),
                           "read_at": read(n).then_some("2025-12-09T12:00:00.000Z")})
                })
                .collect();
            let inbox = json!({"items": items, "read_cutoff": if silo.empty { "" } else { "x" }});
            (200, inbox.to_string().into_bytes())
        })
    }

    fn window(silo: &Server) -> Remote {
        let mut s = State {
            route: Route::Inbox,
            session: Session::SignedIn,
            client: Some(crate::backend::client(&silo.url(), String::new()).unwrap()),
            server: Some(crate::app::Server {
                url: silo.url(),
                name: "Silo".into(),
                login_subtitle: String::new(),
                accent: None,
            }),
            ..State::default()
        };
        let profile = crate::model::Profile {
            id: "ada".into(),
            name: "Ada".into(),
            avatar: None,
            hue: 0.,
            is_primary: true,
            is_child: false,
            has_pin: false,
        };
        s.catalog = crate::model::Catalog::new(vec![], vec![], vec![], vec![profile]);
        s.history.push(Route::Home);
        let mut remote = Remote::new(s);
        remote.wait(idle);
        remote
    }

    fn idle(s: &State) -> bool {
        !s.shell.notifications.loading
    }

    fn unread(remote: &Remote) -> usize {
        remote
            .words()
            .lines()
            .filter(|w| *w == tr("inbox.new"))
            .count()
    }

    #[test]
    fn enter_opens_and_reads_a_notification() {
        let server = silo(Arc::default());
        let mut remote = window(&server);
        // The newest is on top.
        assert_eq!(remote.focus(), "inbox-line-n2");
        assert_eq!(unread(&remote), 2);
        remote.press(Key::Down);
        assert_eq!(remote.focus(), "inbox-line-n1");
        remote.press(Key::Enter);
        assert_eq!(remote.rt.state.route, Route::Detail("film-1".into()));
        remote.wait(idle);
        remote.press(Key::Escape);
        assert_eq!(remote.rt.state.route, Route::Inbox);
        remote.wait(idle);
        assert_eq!(remote.focus(), "inbox-line-n1");
        assert_eq!(unread(&remote), 1);
        remote.walk([Key::Down, Key::Down]);
        assert_eq!(remote.focus(), "inbox-line-n0");
    }

    #[test]
    fn the_account_sheet_leads_here() {
        let server = silo(Arc::default());
        let mut remote = window(&server);
        remote.press(Key::Escape);
        assert_eq!(remote.rt.state.route, Route::Home);
        // This server has no Home, and a page takes the remote when it says so.
        remote.wait(|s| matches!(crate::app::online::page_state(s), Some(Err(_))));
        remote.press(Key::Function(2));
        remote.walk(vec![Key::Up; 3]);
        assert_eq!(remote.focus(), shell::AVATAR);
        remote.press(Key::Enter);
        while !remote.focus().ends_with("-inbox") {
            let before = remote.focus();
            remote.press(Key::Down);
            assert_ne!(remote.focus(), before);
        }
        remote.press(Key::Enter);
        assert_eq!(remote.rt.state.route, Route::Inbox);
        remote.wait(idle);
        assert_eq!(remote.focus(), "inbox-line-n2");
        assert!(!remote.rt.state.tv.rail);
    }

    #[test]
    fn a_sheet_marks_and_dismisses() {
        let server = silo(Arc::default());
        let mut remote = window(&server);
        remote.press(Key::ContextMenu);
        assert_eq!(remote.focus(), "inbox-actions-item-read");
        remote.press(Key::Enter);
        remote.wait(idle);
        assert_eq!(remote.focus(), "inbox-line-n2");
        assert_eq!(unread(&remote), 1);
        // One that is read can only go.
        remote.press(Key::ContextMenu);
        assert_eq!(remote.focus(), "inbox-actions-item-dismiss");
        remote.press(Key::Enter);
        remote.wait(idle);
        assert!(!remote.shows("inbox-line-n2"));
        assert_eq!(remote.focus(), "inbox-line-n1");
        // Dismissing an unread one reads it as well.
        remote.walk([Key::ContextMenu, Key::Down, Key::Enter]);
        remote.wait(idle);
        assert!(!remote.shows("inbox-line-n1"));
        assert_eq!(remote.focus(), "inbox-line-n0");
        assert!(!remote.shows("inbox-read-all"));
        remote.walk([Key::ContextMenu, Key::Enter]);
        assert_eq!(remote.focus(), AGAIN);
    }

    #[test]
    fn one_button_marks_all_as_read() {
        let server = silo(Arc::default());
        let mut remote = window(&server);
        remote.press(Key::Up);
        assert_eq!(remote.focus(), "inbox-read-all");
        remote.press(Key::Enter);
        remote.wait(idle);
        assert_eq!(unread(&remote), 0);
        assert!(!remote.shows("inbox-read-all"));
        assert_eq!(remote.focus(), "inbox-line-n2");
    }

    #[test]
    fn an_empty_or_failed_page_says_so() {
        let state = Arc::new(Mutex::new(Silo {
            down: true,
            ..Silo::default()
        }));
        let server = silo(state.clone());
        let mut remote = window(&server);
        assert_eq!(remote.focus(), AGAIN);
        assert!(remote.rt.state.shell.notifications.error.is_some());
        assert!(!remote.words().contains(tr("inbox.empty")));
        *state.lock().unwrap() = Silo {
            empty: true,
            ..Silo::default()
        };
        remote.press(Key::Enter);
        remote.wait(idle);
        assert!(remote.words().contains(tr("inbox.empty")));
        assert_eq!(remote.focus(), AGAIN);
        state.lock().unwrap().empty = false;
        remote.press(Key::Enter);
        remote.wait(idle);
        assert_eq!(remote.focus(), "inbox-line-n2");
    }

    /// The next line can be dismissed while the first is still on its way.
    #[test]
    fn two_dismissals_in_a_row() {
        let state: Arc<Mutex<Silo>> = Arc::default();
        let server = silo(state.clone());
        let mut remote = window(&server);
        assert_eq!(remote.focus(), "inbox-line-n2");
        // The server cannot answer while this is held.
        let held = state.lock().unwrap();
        remote.walk([Key::ContextMenu, Key::Down, Key::Enter]);
        assert!(!idle(&remote.rt.state));
        remote.walk([Key::Down, Key::ContextMenu, Key::Down]);
        assert_eq!(remote.focus(), "inbox-actions-item-dismiss");
        remote.press(Key::Enter);
        drop(held);
        remote.wait(|s| idle(s) && shown(s).len() == 1);
        assert!(!remote.shows("inbox-line-n2") && !remote.shows("inbox-line-n1"));
    }

    /// What was chosen while a call was on its way goes with it when that one fails.
    #[test]
    fn a_failed_change_takes_the_waiting_ones_along() {
        let state: Arc<Mutex<Silo>> = Arc::default();
        let server = silo(state.clone());
        let mut remote = window(&server);
        let mut held = state.lock().unwrap();
        remote.walk([Key::ContextMenu, Key::Down, Key::Enter]);
        remote.rt.update(|s, _| mark(s, None, false));
        held.down = true;
        drop(held);
        remote.wait(idle);
        state.lock().unwrap().down = false;
        remote.rt.update(|s, _| load(s));
        remote.wait(idle);
        assert!(state.lock().unwrap().read.is_empty());
        assert_eq!(unread(&remote), 2);
    }
}
