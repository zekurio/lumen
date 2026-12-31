//! A room belongs to the selected profile, independently of the page or decoder.
mod playback;
mod television;
mod view;

pub use playback::{control, sync};
pub use view::{dialog, player_button};

use super::watch;
use crate::app::{Route, Session, State, online};
use crate::backend::{
    Error,
    party::{Access, Action, Capabilities, Connection, Event, Room, Suggestion},
};
use crate::i18n::tr;
use crate::player::Command;
use crate::ui::kit::overlay::Toast;
use rune::{TextEdit, Tx};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Party {
    checked: bool,
    caps: Option<Capabilities>,
    pub open: bool,
    pub active: bool,
    pub room: Option<Box<Room>>,
    code: TextEdit,
    /// On a television the code has a step of its own.
    joining: bool,
    /// The line that has focus when the sheet without a room shows.
    line: &'static str,
    /// It opened by itself as the player closed, so the page under it still waits for focus.
    unbidden: bool,
    create_with_vote: bool,
    /// A specific movie or episode chosen from a menu, independent of the current page.
    selected_item: Option<String>,
    busy: bool,
    access: Option<Access>,
    socket: Option<Connection>,
    connected: bool,
    // Preserve a deliberate Back across socket renewals. A later selection
    // starts automatically even when the same title is selected again.
    opened_revision: Option<u64>,
    retries: u32,
    retry_at: Option<Instant>,
    epoch: u64,
    title: Option<String>,
    suggestions: Vec<Suggestion>,
    refreshing: bool,
    refresh_again: bool,
    playback: playback::Sync,
    countdown: Option<u64>,
}

impl Party {
    /// A server with watch parties, and no party yet.
    #[cfg(test)]
    pub fn offered() -> Self {
        Self {
            checked: true,
            caps: Some(Default::default()),
            ..Default::default()
        }
    }

    pub fn available(&self) -> bool {
        self.caps.is_some()
    }
    pub fn playing(&self) -> Option<&Room> {
        self.room.as_deref().filter(|_| self.active)
    }
    fn connect(&mut self) {
        if let Some(access) = self.access.clone() {
            self.socket = Some(Connection::open(
                access,
                self.caps.as_ref().is_some_and(|c| c.party_upgrades),
            ));
            self.retry_at = None;
        }
    }
}

pub fn open(s: &mut State) {
    s.menus.close();
    s.shell.jump = false;
    let p = &mut s.screens.party;
    p.selected_item = None;
    p.open = true;
    p.unbidden = false;
    p.joining = false;
    p.line = television::CREATE;
}

pub(super) fn for_item(s: &mut State, id: String) {
    open(s);
    s.screens.party.selected_item = Some(id);
}

pub fn back(s: &mut State) {
    let p = &mut s.screens.party;
    p.active = false;
    p.playback = Default::default();
    p.open = true;
    p.unbidden = true;
}

fn exit(s: &mut State, tx: &mut Tx) {
    if s.screens.party.active {
        watch::leave_for_route(s, tx);
        s.back_or_home();
    }
    let p = &mut s.screens.party;
    *p = Party {
        checked: true,
        caps: p.caps.take(),
        epoch: p.epoch.wrapping_add(1),
        unbidden: p.open && p.unbidden,
        ..Default::default()
    };
}

fn enter(s: &mut State, code: Option<String>, vote: bool) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let p = &mut s.screens.party;
    if p.busy || p.room.is_some() {
        return;
    }
    p.busy = true;
    let joining = code.is_some();
    s.jobs.run(
        move || Access::enter(client, code, vote),
        move |s, result, tx| {
            let p = &mut s.screens.party;
            p.busy = false;
            match result {
                Ok((access, room)) => {
                    p.code = TextEdit::default();
                    p.access = Some(access);
                    p.connect();
                    snapshot(s, Box::new(room), false, tx);
                }
                Err(Error::Address | Error::Status(404 | 422, _)) if joining => {
                    s.toasts.push(Toast::error(tr("party.invalid_invite")), tx)
                }
                Err(e) => online::error(s, e, tx),
            }
        },
    );
}

fn change(s: &mut State, action: Action) {
    let p = &mut s.screens.party;
    if p.busy {
        return;
    }
    let Some(mut access) = p.access.clone() else {
        return;
    };
    let close = matches!(action, Action::Close);
    let epoch = p.epoch;
    p.busy = true;
    s.jobs.run(
        move || (access.change(action), access),
        move |s, (result, access), tx| {
            let p = &mut s.screens.party;
            if p.epoch != epoch {
                return;
            }
            p.busy = false;
            match result {
                Ok(_) if close => exit(s, tx),
                Ok(Some(room)) => {
                    p.access = Some(access);
                    snapshot(s, Box::new(room), false, tx);
                }
                Ok(None) => refresh_votes(s),
                Err(e) => online::error(s, e, tx),
            }
        },
    );
}

// The common socket broadcast lacks the current viewer's vote. Read the
// personalized list and coalesce updates while the previous read is in flight.
fn refresh_votes(s: &mut State) {
    let p = &mut s.screens.party;
    let Some(access) = p.access.clone() else {
        return;
    };
    if p.refreshing {
        p.refresh_again = true;
        return;
    }
    p.refreshing = true;
    let epoch = p.epoch;
    s.jobs.run(
        move || access.suggestions(),
        move |s, result, tx| {
            let p = &mut s.screens.party;
            if p.epoch != epoch {
                return;
            }
            p.refreshing = false;
            if std::mem::take(&mut p.refresh_again) {
                refresh_votes(s);
                return;
            }
            match result {
                Ok(rows) => p.suggestions = rows,
                Err(e) => online::error(s, e, tx),
            }
        },
    );
}

fn start_player(s: &mut State) {
    let Some(room) = s.screens.party.room.as_ref() else {
        return;
    };
    let Some(id) = room.selected_content_id.clone() else {
        return;
    };
    if room.phase != "playing" || room.selected_file_id.is_none() {
        return;
    }
    s.screens.party.opened_revision = Some(room.selection_revision);
    watch::retire(s);
    if matches!(s.route, Route::Player(_)) {
        s.route = Route::Player(id);
    } else {
        s.go(Route::Player(id));
    }
    let p = &mut s.screens.party;
    p.active = true;
    p.open = false;
    p.playback = Default::default();
}

fn snapshot(s: &mut State, room: Box<Room>, socket: bool, tx: &mut Tx) {
    let p = &mut s.screens.party;
    let old = p.room.as_deref();
    if old.is_some_and(|o| {
        o.room_id != room.room_id
            || o.generation > room.generation
            || (!socket && o.generation == room.generation)
    }) {
        return;
    }
    // The first snapshot on a renewed socket may hide a prepared
    // episode until the server has received party_features.
    if room.preparation_pending && old.is_some_and(|o| o.up_next.is_some()) {
        return;
    }
    if room.phase == "ended" {
        exit(s, tx);
        return;
    }
    let playing = room.phase == "playing";
    let new_player = playing
        && (p.connected || socket)
        && (p.opened_revision != Some(room.selection_revision)
            || old.is_some_and(|o| {
                o.selected_file_id != room.selected_file_id
                    || o.selected_content_id != room.selected_content_id
            }));
    let votes = room.selection_mode == "vote"
        && old.is_none_or(|o| o.selection_mode != "vote" || !p.connected);
    let staged = room.phase == "lobby"
        && old.is_none_or(|o| {
            o.phase != "lobby" || o.selected_content_id != room.selected_content_id
        });
    if socket {
        p.connected = true;
        p.retries = 0;
    }
    if staged {
        p.opened_revision = None;
        p.title = None;
        if let (Some(id), Some(client)) = (room.selected_content_id.clone(), s.client.clone()) {
            let library = room.selected_library_id.clone().unwrap_or_default();
            let file = room.selected_file_id.clone();
            let epoch = p.epoch;
            s.jobs.run(
                move || {
                    let title = client
                        .watch(&id, &library, file.as_deref())
                        .map(|i| i.title);
                    (id, title)
                },
                move |s, (selected, result), _| {
                    let p = &mut s.screens.party;
                    if epoch == p.epoch
                        && p.room
                            .as_ref()
                            .is_some_and(|r| r.selected_content_id.as_ref() == Some(&selected))
                    {
                        p.title = Some(result.unwrap_or_else(|_| tr("common.unavailable").into()));
                    }
                },
            );
        }
    }
    p.room = Some(room);
    if new_player {
        start_player(s);
    } else if !playing && p.active {
        watch::leave_for_route(s, tx);
        s.back_or_home();
        back(s);
    }
    if votes {
        refresh_votes(s);
    }
}

fn failed(s: &mut State, e: Error, tx: &mut Tx) {
    let p = &mut s.screens.party;
    if !matches!(
        e,
        Error::Connection | Error::Timeout | Error::Status(408 | 429 | 500.., _)
    ) || p.retries >= 7
    {
        exit(s, tx);
        online::error(s, e, tx);
        return;
    }
    if p.active
        && let Some(player) = &s.player
    {
        player.send(Command::Pause(true));
        player.send(Command::Speed(1.));
    }
    p.socket = None;
    p.connected = false;
    p.playback = Default::default();
    p.retry_at = Some(Instant::now() + Duration::from_secs(1 << p.retries.min(4)));
    p.retries += 1;
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    if s.session != Session::SignedIn {
        return false;
    }
    television::close_sheets(s);
    if s.screens.party.unbidden && !s.screens.party.open {
        s.screens.party.unbidden = false;
        crate::ui::tv::enter(s, tx);
    }
    let p = &mut s.screens.party;
    if !p.checked
        && let Some(client) = s.client.clone()
    {
        p.checked = true;
        s.jobs.run(
            move || client.party_capabilities(),
            |s, result, _| s.screens.party.caps = result.ok().flatten(),
        );
    }
    if p.socket.is_none() && p.retry_at.is_none() {
        return false;
    }
    if p.active
        && !matches!(s.route, Route::Player(ref id) if p.room.as_ref().and_then(|r|r.selected_content_id.as_ref())==Some(id))
    {
        p.active = false;
        p.playback = Default::default();
    }
    if p.retry_at.is_some_and(|at| Instant::now() >= at) {
        p.connect();
    }
    tx.wake_after(Duration::from_millis(if p.active { 32 } else { 100 }));
    let countdown = p
        .playing()
        .and_then(|r| r.up_next.as_ref()?.deadline)
        .map(|at| {
            at.saturating_duration_since(Instant::now())
                .as_secs_f64()
                .ceil() as u64
        });
    let mut changed = p.countdown != countdown;
    p.countdown = countdown;
    while let Some(socket) = &s.screens.party.socket {
        let event = match socket.events.try_recv() {
            Ok(event) => event,
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(_) => Event::Failed(Error::Connection),
        };
        changed = true;
        match event {
            Event::Snapshot(room) => snapshot(s, room, true, tx),
            Event::Command(c) => playback::receive(s, c),
            Event::Suggestions => refresh_votes(s),
            Event::Refused => s.toasts.push(Toast::error(tr("party.refused")), tx),
            Event::Closed | Event::Replaced => {
                exit(s, tx);
                let label = if matches!(event, Event::Closed) {
                    tr("party.ended")
                } else {
                    tr("party.replaced")
                };
                s.toasts.push(Toast::new(label), tx);
            }
            Event::Failed(e) => failed(s, e, tx),
        }
    }
    changed
}

#[cfg(test)]
pub(crate) mod tests;
