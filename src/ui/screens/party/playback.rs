//! Apply Silo's clock to the decoder. Only actual decoder samples go back
//! to the room, never a speculative local seek or a button's desired state.
use super::{Party, State, Toast, tr};
use crate::backend::party::{Message, Transport};
use crate::player::Command;
use crate::ui::kit::player::{Action, Playback};
use rune::Tx;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Sync {
    session: String,
    attach: Option<Instant>,
    pending: Option<Transport>,
    applied: Option<Transport>,
    settled: Option<Instant>,
    ready: Option<Instant>,
    report: Option<Instant>,
    stalled: Option<Instant>,
    buffering: bool,
    started: bool,
    speed: Option<f32>,
    measured: Option<Instant>,
    seek: Option<(f64, Instant)>,
}

impl Party {
    pub fn seek_origin(&self, local: f64) -> f64 {
        self.playback
            .seek
            .filter(|(_, t)| t.elapsed().as_secs() < 5)
            .map_or(local, |(at, _)| at)
    }
}

pub fn control(s: &mut State, action: &Action, target: &Playback, tx: &mut Tx) -> bool {
    let p = &mut s.screens.party;
    if !p.active {
        return false;
    }
    let Some(room) = p.room.as_ref() else {
        return false;
    };
    let (action, allowed) = match action {
        Action::TogglePlay => (
            if target.paused { "pause" } else { "play" },
            room.self_can_control_transport,
        ),
        Action::SeekTo(_) | Action::SeekBy(_) | Action::PickChapter(_) | Action::SkipMarker(_) => (
            "seek",
            room.self_can_seek.unwrap_or(room.self_can_manage_room),
        ),
        _ => return false,
    };
    if room.up_next.is_some() {
        s.toasts.push(Toast::new(tr("party.waiting")), tx);
    } else if !allowed {
        s.toasts.push(Toast::new(tr("party.restricted")), tx);
    } else if let Some(socket) = &p.socket
        && p.connected
        && room.attached_session_id.as_ref() == Some(&p.playback.session)
        && p.playback.applied.is_some()
        && s.player.as_ref().is_some_and(|player| !player.loading)
    {
        if action == "seek" {
            p.playback.seek = Some((target.position, Instant::now()));
        }
        socket.send(Message::Request {
            action,
            position: target.position,
            paused: s.screens.watch.paused,
        });
    } else {
        s.toasts.push(Toast::new(tr("party.waiting")), tx);
    }
    true
}

pub(super) fn receive(s: &mut State, c: Transport) {
    let p = &mut s.screens.party;
    let Some(room) = p.playing() else { return };
    if c.selection_revision != room.selection_revision
        || c.command_id.is_empty()
        || c.position < 0.
        || c.session_id
            .as_ref()
            .is_some_and(|id| id != &p.playback.session)
    {
        return;
    }
    let sync = &mut p.playback;
    if sync
        .pending
        .iter()
        .chain(&sync.applied)
        .any(|old| old.command_id == c.command_id || old.issued_at > c.issued_at)
    {
        return;
    }
    sync.pending = Some(c);
}

fn due(last: &mut Option<Instant>, ms: u64) -> bool {
    if last.is_some_and(|at| at.elapsed() < Duration::from_millis(ms)) {
        return false;
    }
    *last = Some(Instant::now());
    true
}

fn rate(drift: f64, correcting: bool) -> f32 {
    if drift.abs() <= if correcting { 0.1 } else { 0.4 } || drift.abs() > 5. {
        return 1.;
    }
    let amount = ((drift.abs() / 25.).clamp(0.01, 0.04) * 200.).round() / 200.;
    (1. + drift.signum() * amount) as f32
}

fn position(c: &Transport) -> f64 {
    c.position
        + if c.playing {
            c.execute_at.elapsed().as_secs_f64()
        } else {
            0.
        }
}

pub fn sync(s: &mut State) {
    let p = &mut s.screens.party;
    let (Some(room), Some(socket), Some(player)) = (&p.room, &p.socket, &mut s.player) else {
        return;
    };
    if !p.active || !p.connected || player.error.is_some() {
        return;
    }
    let Some(info) = &player.info else { return };
    let w = &s.screens.watch;
    let sync = &mut p.playback;
    if sync.session != info.session_id {
        *sync = Sync {
            session: info.session_id.clone(),
            ..Default::default()
        };
    }
    let session = &sync.session;
    if sync.attach.is_none() || room.attached_session_id.as_ref() != Some(session) {
        if due(&mut sync.attach, 1500) {
            socket.send(Message::Attach(session.clone()));
        }
        return;
    }
    if player.loading {
        if sync.speed.take().is_some() {
            player.send(Command::Speed(1.));
        }
        if room.up_next.is_some()
            && !sync.buffering
            && room.members.iter().any(|m| m.is_self && m.is_ready)
        {
            socket.send(Message::Report {
                kind: "buffering",
                session: session.clone(),
                command: String::new(),
                position: w.position,
                paused: true,
            });
            sync.buffering = true;
        }
        if room.playback_state == "playing"
            && !sync.buffering
            && let Some(c) = &sync.applied
            && sync.pending.is_none()
            && sync.stalled.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2)
        {
            socket.send(Message::Report {
                kind: "buffering",
                session: session.clone(),
                command: c.command_id.clone(),
                position: w.position,
                paused: w.paused,
            });
            sync.buffering = true;
        }
        return;
    }
    sync.stalled = None;
    sync.buffering = false;
    if let Some(c) = &sync.pending {
        if c.execute_at > Instant::now() {
            return;
        }
        let target = position(c);
        let drift = (w.position - target).abs();
        if sync.speed.take().is_some() {
            player.send(Command::Speed(1.));
        }
        if !c.playing && !w.paused {
            player.send(Command::Pause(true));
        }
        if (c.seek && drift > 0.1)
            || drift > 5.
            || (drift > 1.
                && (!c.playing || w.paused)
                && info.timeline.local_seek(target).is_some())
        {
            player.send(Command::Seek(target));
            player.loading = true;
        }
        if c.playing && w.paused {
            player.send(Command::Pause(false));
        }
        if sync.seek.is_some_and(|(at, _)| (at - target).abs() < 1.) {
            sync.seek = None;
        }
        sync.applied = sync.pending.take();
        sync.settled = Some(Instant::now());
        sync.measured = None;
        sync.report = None;
        sync.ready = None;
        return;
    }
    let Some(c) = &sync.applied else { return };
    if sync
        .settled
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
        || w.paused == c.playing
    {
        return;
    }
    let drift = position(c) - w.position;
    if c.playing {
        if !sync.started
            && info.prepared_episode
            && room.up_next.is_none()
            && w.position > c.position
        {
            socket.send(Message::Started(session.clone()));
            sync.started = true;
        }
        if due(&mut sync.measured, 500) {
            let speed = rate(drift, sync.speed.is_some());
            if speed != sync.speed.unwrap_or(1.) {
                player.send(Command::Speed(speed));
                sync.speed = (speed != 1.).then_some(speed);
            }
        }
    }
    if let Some(next) = &room.up_next
        && (!w.paused
            || (player.buffered - w.position < 3.
                && next.deadline.is_some_and(|t| {
                    t.saturating_duration_since(Instant::now()) > Duration::from_secs(2)
                })))
    {
        return;
    }
    let waiting = room.playback_state == "waiting";
    if waiting && c.seek && drift.abs() > if room.self_can_manage_room { 15. } else { 5. } {
        return;
    }
    let me = room.members.iter().find(|m| m.is_self);
    let send = |kind| {
        socket.send(Message::Report {
            kind,
            session: session.clone(),
            command: c.command_id.clone(),
            position: w.position,
            paused: w.paused,
        })
    };
    if (waiting || room.self_ignore_wait || me.is_some_and(|m| m.is_buffering))
        && !me.is_some_and(|m| m.is_ready)
        && due(&mut sync.ready, 500)
    {
        send("ready");
    }
    if due(&mut sync.report, 1500) {
        send("state_report");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn correction_has_a_dead_band_and_returns_to_normal_speed() {
        assert_eq!(rate(0.4, false), 1.);
        assert_eq!(rate(0.2, true), 1.01);
        assert_eq!(rate(-5., false), 0.96);
        assert_eq!(rate(0.09, true), 1.);
        assert_eq!(rate(6., false), 1.);
    }
}
