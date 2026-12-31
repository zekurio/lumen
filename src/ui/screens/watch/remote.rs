//! The player under a remote. The picture is alone until a key asks for more. Back takes away
//! whatever lies on it, the topmost thing first, and leaves once nothing does.

use rune::{Align, Cursor, Cx, El, Key, KeyEvent, Tx, col, el, row, text};

use super::{
    Action, Chrome, MarkerKind, Panel, Playback, Screen, interval, leave, routed, session,
};
use crate::app::State;
use crate::i18n::tr;
use crate::model::{Id, Item, ItemText};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::{self, Button};
use crate::ui::{font, icons};

mod bars;
mod sheets;
#[cfg(test)]
mod tests;

use sheets::Sheet;
pub(super) use sheets::{Lines, subtitle_format};

/// Seconds the controls stay after the last key.
const HIDE_AFTER: f64 = 5.;
/// Seconds a moved marker waits for Enter. Then it goes back and the controls go with it.
const SCRUB_FOR: f64 = 20.;
/// Seconds the seek bar shows by itself after a skip.
const GLANCE: f64 = 2.5;
/// Skips in a row reach the decoder as one seek, this many seconds after the last of them. A
/// transcoded stream starts again for each seek.
const SETTLED: f64 = 0.4;
/// Arrows closer together than this many seconds come from one that is held. A pad repeats
/// every 105 ms, and each of its repeats is a press like the first.
const HELD: f64 = 0.16;
/// Seconds between two skips of a held arrow, whatever repeats it.
const REPEAT: f64 = 0.1;
/// How many seconds before the end the next episode is offered when nothing marks the credits.
const LAST: f64 = 30.;
/// Credits that end this many seconds before the end have a scene after them.
const AFTER_CREDITS: f64 = 15.;

/// The buttons under the seek bar, in their order.
const BUTTONS: [&str; 8] = [
    "play",
    "back10",
    "fwd10",
    "next",
    "subtitles",
    "audio",
    "quality",
    "more",
];

/// Something to press that the player brings up by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Offer {
    Skip(MarkerKind),
    Next,
}

impl Offer {
    /// The element that takes focus.
    fn key(self) -> &'static str {
        match self {
            Offer::Skip(_) => "skip",
            Offer::Next => "up-next-play",
        }
    }
}

/// A seek the player has not caught up with. The seek bar shows where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Jump {
    to: f64,
    /// When the decoder hears about it. `None` once it has.
    due: Option<f64>,
    until: f64,
}

/// The arrow that is moving the marker.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    forward: bool,
    since: f64,
    last: f64,
}

/// What the page keeps for the remote, on top of what the controls keep in [`Chrome`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    /// The sheets that lead to the one in view, which is the last.
    sheets: Vec<Sheet>,
    /// The sheet Back closed last. The line that opened it has focus again.
    closed: Option<Sheet>,
    /// A sheet or the watch party was open, so its last key has to restart the clock.
    covered: bool,
    /// The button that had focus last.
    button: Option<&'static str>,
    /// The marker of the seek bar has focus.
    on_bar: bool,
    /// The seek bar shows without the controls until then.
    glance: Option<f64>,
    jump: Option<Jump>,
    hold: Option<Hold>,
    /// When the last skip was.
    skipped: f64,
    /// What Back or a button put away, until the picture has passed it.
    declined: Option<Offer>,
}

impl Remote {
    /// Closes every sheet.
    pub(super) fn close(&mut self) {
        self.sheets.clear();
        self.closed = None;
    }

    fn sheet(&self) -> Option<Sheet> {
        self.sheets.last().copied()
    }

    /// Where playback is: at `at`, or where a seek under way will put it.
    pub(super) fn position(&self, at: f64) -> f64 {
        match self.jump {
            // The decoder is there and playing on.
            Some(jump) if jump.due.is_none() && (-1.5..4.).contains(&(at - jump.to)) => at,
            Some(jump) => jump.to,
            None => at,
        }
    }

    /// The sheet in view has a line for the subtitle search.
    pub(super) fn leads_to_search(&self) -> bool {
        matches!(self.sheet(), Some(Sheet::Subtitles | Sheet::More))
    }

    /// The viewer wants to stay with this episode when it ends.
    pub(super) fn stays(&self) -> bool {
        self.declined == Some(Offer::Next)
    }
}

/// The item on screen with how it plays. `None` until the player knows it.
fn current(s: &State) -> Option<(&Item, &Screen)> {
    let w = &s.screens.watch;
    let item = s.catalog.item(w.id.as_deref()?)?;
    (routed(s) == Some(&item.id)).then_some((item, w))
}

fn next_episode(s: &State, item: &Item) -> Option<Id> {
    (!s.screens.party.active)
        .then(|| session::neighbours(&s.catalog, item).1)
        .flatten()
}

/// What this moment of the picture has to offer.
fn moment(s: &State) -> Option<Offer> {
    let (item, w) = current(s)?;
    let at = w.position;
    let length = super::length(s, item);
    let markers = session::markers(session::version(item));
    let marker = |kind| {
        markers
            .iter()
            .find(|m| m.kind == kind && m.start <= at && at < m.end)
    };
    if marker(MarkerKind::Intro).is_some() {
        // The player is about to skip it by itself.
        let skips = s.connection.playback.skip_intro && !w.skipped_intro && !s.screens.party.active;
        return (!skips).then_some(Offer::Skip(MarkerKind::Intro));
    }
    let credits = marker(MarkerKind::Credits);
    let last = credits.map_or(at >= length - LAST, |m| m.end >= length - AFTER_CREDITS);
    if length > 2. * LAST && last && next_episode(s, item).is_some() {
        return Some(Offer::Next);
    }
    credits.map(|m| Offer::Skip(m.kind))
}

/// What the picture offers and the viewer has not put away. It waits while the marker moves.
fn offer(s: &State) -> Option<Offer> {
    let w = &s.screens.watch;
    if w.chrome.scrub.is_some() || s.player.as_ref().is_some_and(|p| p.error.is_some()) {
        return None;
    }
    moment(s).filter(|offer| w.remote.declined != Some(*offer))
}

/// A key came: the controls stay for a while longer.
pub(super) fn touch(s: &mut State, tx: &mut Tx) {
    let now = tx.clock();
    s.screens.watch.last_activity = now;
    tx.wake_at(now + HIDE_AFTER);
}

/// Shows the controls with the remote on `button`.
fn show(s: &mut State, button: &'static str, tx: &mut Tx) {
    let w = &mut s.screens.watch;
    w.chrome.visible = true;
    w.remote.glance = None;
    w.remote.button = Some(button);
    touch(s, tx);
    tx.focus(button, true);
}

fn hide(s: &mut State, tx: &mut Tx) {
    cancel(s);
    let w = &mut s.screens.watch;
    w.chrome.visible = false;
    w.remote.on_bar = false;
    match offer(s) {
        Some(offer) => tx.focus(offer.key(), true),
        None => tx.blur(),
    }
}

/// Opens a sheet over the controls, or over the sheet that leads to it.
fn open(s: &mut State, sheet: Sheet) {
    cancel(s);
    let w = &mut s.screens.watch;
    if w.remote.sheets.is_empty() {
        w.remote.button = Some(sheet.button());
    }
    w.chrome.visible = true;
    w.remote.glance = None;
    w.remote.closed = None;
    w.remote.sheets.push(sheet);
}

/// Opens what a subtitle search found, over the languages it was started from.
pub(super) fn show_found(s: &mut State) {
    open(s, Sheet::Found);
}

/// A subtitle from the search is saved. The viewer may have moved on to another sheet by now,
/// which stays.
pub(super) fn found_one(s: &mut State) {
    let remote = &mut s.screens.watch.remote;
    if remote.sheet() == Some(Sheet::Found) {
        remote.close();
    }
}

/// Closes the sheet in view. The one that led to it is back, or the controls are.
pub(super) fn close_sheet(s: &mut State) {
    let remote = &mut s.screens.watch.remote;
    remote.closed = remote.sheets.pop();
    if remote.closed == Some(Sheet::Found) {
        super::subtitles::dismiss(s);
    }
}

/// Back, for as long as no sheet is open: a sheet takes the key itself. A held key is one press.
fn back(s: &mut State, tx: &mut Tx) {
    if tx.key_repeat() || cancel(s) {
        return;
    }
    let w = &mut s.screens.watch;
    if w.chrome.visible {
        hide(s, tx);
    } else if w.remote.glance.take().is_none() {
        match offer(s) {
            Some(offer) => decline(s, offer, tx),
            None => leave(s, tx),
        }
    }
}

fn decline(s: &mut State, offer: Offer, tx: &mut Tx) {
    s.screens.watch.remote.declined = Some(offer);
    if !s.screens.watch.chrome.visible {
        tx.blur();
    }
}

/// Puts the marker back to where the video is. True when it was somewhere else.
fn cancel(s: &mut State) -> bool {
    let w = &mut s.screens.watch;
    w.remote.hold = None;
    w.chrome.scrub.take().is_some()
}

/// Skips by `by` seconds. The first skip goes to the decoder at once and the ones that follow
/// it closely go together.
fn skip(s: &mut State, by: f64, tx: &mut Tx) {
    let Some((item, w)) = current(s) else {
        return;
    };
    let now = tx.clock();
    let since = now - w.remote.skipped;
    if tx.key_repeat() && since < REPEAT {
        return;
    }
    let held = tx.key_repeat() || since < HELD;
    let length = super::length(s, item);
    let from = w.remote.position(w.position);
    // Letting go must not end the video.
    let last = if held {
        (length - LAST).max(from)
    } else {
        length
    };
    let to = (from + by).clamp(0., last);
    s.screens.watch.remote.skipped = now;
    let w = &s.screens.watch;
    if w.remote.jump.is_none() {
        super::act(s, Action::SeekTo(to), tx);
        return;
    }
    let w = &mut s.screens.watch;
    w.remote.jump = Some(Jump {
        to,
        due: Some(now + SETTLED),
        until: now + GLANCE,
    });
    if !w.chrome.visible {
        w.remote.glance = Some(now + GLANCE);
    }
    tx.wake_at(now + SETTLED);
}

/// How far the marker moves in a second under a held arrow. It doubles every 1.2 seconds, up to
/// a tenth of the video.
fn speed(held: f64, step: f64, length: f64) -> f64 {
    (8. * step * 2f64.powf(held / 1.2)).min(length / 10.)
}

/// Moves the marker without moving the video.
fn scrub(s: &mut State, forward: bool, tx: &mut Tx) {
    let Some((item, w)) = current(s) else {
        return;
    };
    let length = super::length(s, item);
    let step = interval(s, forward).abs();
    let now = tx.clock();
    let held = w
        .remote
        .hold
        .filter(|hold| hold.forward == forward && (tx.key_repeat() || now - hold.last < HELD));
    let (since, by) = match held {
        // By the clock, so that a pad and a keyboard move it equally fast.
        Some(hold) => (
            hold.since,
            speed(now - hold.since, step, length) * (now - hold.last).min(HELD),
        ),
        None => (now, step),
    };
    let from = w.chrome.scrub.unwrap_or(w.remote.position(w.position));
    let to = if forward { from + by } else { from - by };
    let w = &mut s.screens.watch;
    w.remote.hold = Some(Hold {
        forward,
        since,
        last: now,
    });
    w.chrome.scrub = Some(to.clamp(0., length));
    touch(s, tx);
}

/// Enter on the seek bar: the video goes to the marker and plays on. Without a moved marker it
/// pauses or plays.
fn commit(s: &mut State, tx: &mut Tx) {
    let Some(to) = s.screens.watch.chrome.scrub else {
        super::act(s, Action::TogglePlay, tx);
        return;
    };
    cancel(s);
    super::act(s, Action::SeekTo(to), tx);
    if s.screens.watch.paused && !s.screens.party.active {
        super::act(s, Action::TogglePlay, tx);
    }
}

/// What an action does here before the player carries it out. True when that is all.
pub(super) fn act(s: &mut State, action: Action, tx: &mut Tx) -> bool {
    touch(s, tx);
    let now = tx.clock();
    let party = s.screens.party.active;
    let w = &mut s.screens.watch;
    match action {
        Action::Open(Some(panel)) => {
            w.remote.close();
            open(s, panel.into());
            return true;
        }
        Action::Open(None) => {
            w.remote.close();
            return true;
        }
        // The room answers with where everybody goes.
        Action::SeekBy(by) if !party => {
            skip(s, by, tx);
            return true;
        }
        Action::SeekBy(_) if tx.key_repeat() => return true,
        Action::TogglePlay if !w.chrome.visible => show(s, "play", tx),
        Action::PickSubtitle(_)
        | Action::PickAudio(_)
        | Action::PickQuality(_)
        | Action::SetSpeed(_) => w.remote.close(),
        Action::SeekTo(_) | Action::SeekBy(_) | Action::PickChapter(_) | Action::SkipMarker(_) => {
            if matches!(action, Action::PickChapter(_)) {
                w.remote.close();
            }
            w.remote.jump = match action {
                Action::SeekTo(to) if !party => Some(Jump {
                    to,
                    due: None,
                    until: now + GLANCE,
                }),
                _ => None,
            };
            if !w.chrome.visible {
                w.remote.glance = Some(now + GLANCE);
            }
            tx.wake_at(now + GLANCE);
        }
        _ => {}
    }
    false
}

/// Keys no focused control took, and every key while the picture is alone. False leaves the key
/// to what a keyboard does in the player.
pub(super) fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let visible = s.screens.watch.chrome.visible;
    match key.key {
        Key::Escape | Key::BrowserBack => back(s, tx),
        Key::ContextMenu => super::act(s, Action::Open(Some(Panel::More)), tx),
        // The end of the row holds the arrows.
        Key::Left | Key::Right | Key::Up | Key::Down | Key::Enter if visible => touch(s, tx),
        // A held Enter is one press.
        Key::Enter if tx.key_repeat() => {}
        Key::Enter => super::act(s, Action::TogglePlay, tx),
        Key::Left => super::act(s, Action::SeekBy(interval(s, false)), tx),
        Key::Right => super::act(s, Action::SeekBy(interval(s, true)), tx),
        Key::Up | Key::Down => show(s, "play", tx),
        _ => return false,
    }
    true
}

/// Every key while a control has focus, before the control.
fn preview(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    touch(s, tx);
    if let Some(button) = BUTTONS.into_iter().find(|b| tx.focused() == Some(b)) {
        s.screens.watch.remote.button = Some(button);
    }
    let backs = matches!(key.key, Key::Escape | Key::BrowserBack);
    if backs {
        back(s, tx);
    }
    backs
}

/// The remote's turn between frames: late seeks, everything that goes by itself, and where focus
/// belongs.
pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(jump) = s.screens.watch.remote.jump {
        if let Some(due) = jump.due {
            if now >= due {
                super::act(s, Action::SeekTo(jump.to), tx);
                changed = true;
            } else {
                tx.wake_at(due);
            }
        } else if now >= jump.until && !loading(s) {
            s.screens.watch.remote.jump = None;
            changed = true;
        }
    }
    let covered = s.screens.party.open || s.screens.watch.remote.sheet().is_some();
    let w = &mut s.screens.watch;
    if covered || std::mem::replace(&mut w.remote.covered, covered) {
        w.remote.covered = covered;
        w.last_activity = now;
    }
    if let Some(until) = w.remote.glance {
        if now < until {
            tx.wake_at(until);
        } else if !s.player.as_ref().is_some_and(|p| p.loading) {
            w.remote.glance = None;
            changed = true;
        }
    }
    let failed = s.player.as_ref().is_some_and(|p| p.error.is_some());
    if w.chrome.visible && !w.paused && !covered && !failed {
        let stays = if w.chrome.scrub.is_some() {
            SCRUB_FOR
        } else {
            HIDE_AFTER
        };
        if now >= w.last_activity + stays {
            hide(s, tx);
            changed = true;
        } else {
            tx.wake_at(w.last_activity + stays);
        }
    }
    if s.screens.watch.remote.declined.is_some()
        && s.screens.watch.remote.declined != moment(s)
        && !loading(s)
    {
        s.screens.watch.remote.declined = None;
    }
    settle(s, tx);
    changed
}

fn loading(s: &State) -> bool {
    s.player.as_ref().is_some_and(|p| p.loading)
}

/// Puts focus where it belongs when nothing else did: on the controls while they show, on what
/// the bare picture offers, and nowhere otherwise.
fn settle(s: &mut State, tx: &mut Tx) {
    let failed = s.player.as_ref().is_some_and(|p| p.error.is_some());
    if failed {
        // The sheet went with the picture under it.
        s.screens.watch.remote.close();
    }
    let w = &s.screens.watch;
    if s.screens.party.open || w.remote.sheet().is_some() {
        return;
    }
    let focused = tx.focused();
    if failed {
        if focused.is_none() {
            tx.focus("watch-retry", true);
        }
    } else if w.id.is_none() {
        // Nothing the player can play, or a video that is still opening.
        let known = routed(s).is_some_and(|id| s.catalog.item(id).is_some());
        if focused.is_none() && s.client.is_none() && !known {
            tx.focus("watch-leave", true);
        }
    } else if w.chrome.visible {
        if focused.is_none() {
            // Asked for once. The next time it is gone, and Play never is.
            let button = s.screens.watch.remote.button.take().unwrap_or("play");
            tx.focus(button, true);
        }
    } else if let Some(offer) = offer(s) {
        if !focused.is_some_and(|key| key == offer.key() || key == "up-next-stay") {
            tx.focus(offer.key(), true);
        }
    } else if focused.is_some() {
        tx.blur();
    }
}

/// The share of the picture's height the controls cover, which subtitles keep clear of.
pub(super) fn covered(w: &Screen) -> f32 {
    let rows = if w.chrome.visible {
        bars::CONTROLS_H
    } else if w.remote.glance.is_some() {
        bars::GLANCE_H
    } else {
        return 0.;
    };
    rows / w.picture_height.max(1.)
}

pub(super) fn view(
    s: &State,
    t: &Theme,
    cx: &mut Cx<State>,
    item: &Item,
    p: &Playback,
    w: f32,
    h: f32,
) -> El {
    // What goes away while it has focus must not hand it to something nobody sees.
    cx.no_focus_rescue();
    let picture = match &s.player {
        Some(player) => super::live::picture(player, w, h),
        None => super::picture(s, t, item, w, h),
    };
    let mut root = el()
        .key("watch")
        .size(w, h)
        .fill(crate::theme::VIDEO_BLACK)
        .on_layout(|s: &mut State, rect| s.screens.watch.picture_height = rect[3])
        .on_key_preview(preview)
        .directional_focus()
        .child(picture);
    if let Some(player) = &s.player
        && player.loading
    {
        // Keep the episode in place while the surface draws its first frame.
        root = root.child(if player.started {
            super::live::buffering(t, w, h)
        } else {
            opening(t, Some(item), w, h).absolute(0., 0.)
        });
    }
    let Some((_, screen)) = current(s) else {
        return root.cursor(Cursor::Hidden);
    };
    let c: &Chrome = &screen.chrome;
    if c.visible {
        root = root.child(bars::controls(s, t, p, screen, w, h));
    } else {
        root = root.cursor(Cursor::Hidden);
        if screen.remote.glance.is_some() {
            root = root.child(bars::glance(t, p, c, w, h));
        }
    }
    root.children(offer(s).and_then(|offer| bars::offer(s, t, item, p, offer, c.visible, w, h)))
        .children(sheets::view(s, t, item, p, screen))
}

/// A page of its own for something that went wrong: what it was in large type, and what to do
/// about it. The first button has focus.
pub(super) fn notice(
    t: &Theme,
    title: &str,
    reason: &str,
    buttons: impl IntoIterator<Item = El>,
) -> El {
    col()
        .fill(crate::theme::VIDEO_BLACK)
        .center()
        .gap(space::S4)
        .px(space::S8)
        .directional_focus()
        .child(
            text(title.to_owned())
                .font(font::DISPLAY_S)
                .color(t.on_ink)
                .role("heading"),
        )
        .child(
            text(reason.to_owned())
                .font(font::SETTING)
                .color(t.on_ink_2)
                .wrap()
                .align(Align::Center)
                .max_w(640.),
        )
        .child(row().mt(space::S4).gap(space::S4).children(buttons))
}

pub(super) fn go_back(t: &Theme) -> El {
    Button::new(tr("common.go_back"))
        .lg()
        .icon(&icons::ARROW_LEFT)
        .on_art(true)
        .build(t)
        .key("watch-leave")
        .on_press(leave)
}

/// The page while a video opens, or after it failed.
pub(super) fn pending(s: &State, t: &Theme, error: Option<&str>, w: f32, h: f32) -> El {
    if let Some(reason) = error {
        let retry = Button::new(tr("common.try_again"))
            .lg()
            .primary()
            .icon(&icons::REFRESH)
            .on_art(true)
            .build(t)
            .key("watch-retry")
            .on_press(super::retire);
        return notice(t, tr("watch.stopped"), reason, [retry, go_back(t)])
            .key("watch-error")
            .role("alert")
            .size(w, h);
    }
    let item = routed(s).and_then(|id| s.catalog.item(id));
    opening(t, item, w, h)
        .fill(crate::theme::VIDEO_BLACK)
        .cursor(Cursor::Hidden)
}

fn opening(t: &Theme, item: Option<&Item>, w: f32, h: f32) -> El {
    let mut body = col()
        .key("watch-loading")
        .role("status")
        .label(tr("watch.opening"))
        .size(w, h)
        .center()
        .gap(space::S5)
        .child(kit::loader(t, 56.));
    if let Some(item) = item {
        body = body.child(
            text(item.heading().to_owned())
                .font(font::PANE)
                .color(t.on_ink),
        );
        if let Some(episode) = item.player_subtitle() {
            body = body.child(text(episode).font(font::HEAD_M).color(t.on_ink_2));
        }
    }
    body
}
