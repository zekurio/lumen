//! The player page: the picture with the controls over it.
//!
//! Live routes display libmpv frames and time samples. Only the sample
//! catalogue uses the stand-in clock and still artwork.

use crate::model::ItemText;
use std::borrow::Cow;
use std::cell::Cell;
#[cfg(any(debug_assertions, test))]
use std::time::Duration;

use rune::{Align, Cursor, Cx, El, Key, KeyEvent, PointerEvent, Tx, col, el, row, text};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::{Route, SettingsPane, State};
use crate::i18n::{tr, trf};
use crate::model::Item;
use crate::theme::{
    Theme,
    tok::{motion, space},
};
use crate::ui::kit::overlay::Toast;
use crate::ui::kit::player::{
    self, Action, BAR_H, Chrome, HIDE_AFTER, MarkerKind, NARROW_BELOW, Panel, Playback, SPEEDS,
    on_action,
};
use crate::ui::kit::{Badge, Button};
use crate::ui::{font, icons, shell};

mod live;
pub(super) use live::{retire, retire_finished};
mod session;
#[cfg(any(debug_assertions, test))]
mod standin;
mod subtitles;
pub(crate) use subtitles::Finder;
#[cfg(test)]
mod tests;

#[cfg(any(debug_assertions, test))]
pub use standin::StandIn;

/// The band at the top of the window that moves the window, as tall as the top bar's row of
/// controls.
const TOP_BAND: f32 = 72.0;
/// The control bar's inset from the window's edges, as the kit draws it.
const BAR_INSET: f32 = 16.0;
/// How often the stand-in clock steps while playing.
#[cfg(any(debug_assertions, test))]
const TICK: Duration = Duration::from_millis(250);
fn interval(s: &State, forward: bool) -> f64 {
    let prefs = &s.connection.playback;
    if forward {
        f64::from(prefs.skip_forward)
    } else {
        -f64::from(prefs.skip_back)
    }
}
/// What Up and Down change the volume by.
const VOLUME_STEP: f32 = 0.05;

/// What the page keeps between frames: the item, where it is, how it plays, and the controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// The item this state belongs to. `None` until the page loads one, and again after it
    /// closes, so the next visit starts from the item's own resume point.
    pub id: Option<String>,
    /// Seconds from the start.
    pub position: f64,
    pub paused: bool,
    /// 0 to 1.
    pub volume: f32,
    pub muted: bool,
    /// 1 is normal speed.
    pub speed: f32,
    /// The audio track in use, by index.
    pub audio: usize,
    /// The subtitle track in use, by index. `None` is off.
    pub subtitle: Option<usize>,
    /// What the controls show: whether they are visible, the open list, the drag on the seek
    /// bar.
    pub chrome: Chrome,
    /// The window clock at the last key or pointer movement. The controls hide
    /// [`HIDE_AFTER`] later while playing.
    pub last_activity: f64,
    /// The pointer rests on the top bar or the control bar, which keeps them showing.
    pub over_controls: bool,
    /// Current full-screen state, kept in sync with `cx.is_full_screen()` on every OS
    /// transition (such as macOS's green traffic light or `Ctrl+Cmd+F`) and updated when Lumen
    /// requests a change.
    pub fullscreen: Cell<bool>,
    /// Last `cx.is_full_screen()` value reported by Rune, used to detect OS-driven changes.
    os_fullscreen: Cell<bool>,
    #[cfg(any(debug_assertions, test))]
    pub clock: StandIn,
    pub skipped_intro: bool,
    picture_height: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            id: None,
            position: 0.0,
            paused: false,
            volume: 1.0,
            muted: false,
            speed: 1.0,
            audio: 0,
            subtitle: None,
            chrome: Chrome::default(),
            last_activity: 0.0,
            over_controls: false,
            fullscreen: Cell::new(false),
            os_fullscreen: Cell::new(false),
            #[cfg(any(debug_assertions, test))]
            clock: StandIn::default(),
            skipped_intro: false,
            picture_height: 0.,
        }
    }
}

impl Screen {
    /// True while a debug scene holds its stand-in clock still.
    #[cfg(any(debug_assertions, test))]
    fn clock_held(&self) -> bool {
        self.clock.held
    }

    #[cfg(not(any(debug_assertions, test)))]
    #[inline(always)]
    fn clock_held(&self) -> bool {
        false
    }

    /// A fresh state for `item`, playing from its resume point with its default tracks. The
    /// volume, mute and speed carry over from what played before.
    fn for_item(&self, item: &Item) -> Screen {
        let version = session::version(item);
        Screen {
            id: Some(item.id.clone()),
            position: session::start(item),
            paused: false,
            volume: self.volume,
            muted: self.muted,
            speed: self.speed,
            audio: session::default_audio(version),
            subtitle: session::default_subtitle(version),
            chrome: Chrome::default(),
            last_activity: 0.0,
            over_controls: false,
            fullscreen: self.fullscreen.clone(),
            os_fullscreen: self.os_fullscreen.clone(),
            #[cfg(any(debug_assertions, test))]
            clock: StandIn::default(),
            skipped_intro: false,
            picture_height: self.picture_height,
        }
    }

    pub(crate) fn is_fullscreen(&self) -> bool {
        self.fullscreen.get()
    }

    /// Reconciles local full-screen state with Rune's `cx.is_full_screen()` whenever the OS
    /// transitions in or out of full screen.
    pub(super) fn sync_fullscreen(&self, os_full: bool) {
        if os_full != self.os_fullscreen.replace(os_full) {
            self.fullscreen.set(os_full);
        }
    }

    /// Clears full-screen tracking and reports whether full screen needs to be exited.
    pub(super) fn take_fullscreen(&self) -> bool {
        self.fullscreen.replace(false) || self.os_fullscreen.get()
    }
}

/// The id the route names, when the player is open.
fn routed(s: &State) -> Option<&str> {
    match &s.route {
        Route::Player(id) => Some(id),
        _ => None,
    }
}

/// The page's state for the routed item: the kept one, or a fresh one before the first poll
/// loads it.
fn screen_for<'a>(s: &'a State, item: &Item) -> Cow<'a, Screen> {
    let kept = &s.screens.watch;
    if kept.id.as_deref() == Some(item.id.as_str()) {
        Cow::Borrowed(kept)
    } else {
        Cow::Owned(kept.for_item(item))
    }
}

/// Loads the routed item into the page's state when it is not there yet. True when it did.
#[cfg(any(debug_assertions, test))]
fn ensure(s: &mut State, now: f64) -> bool {
    if !s.is_demo() {
        return false;
    }
    let Some(id) = routed(s) else {
        return false;
    };
    if s.screens.watch.id.as_deref() == Some(id) {
        return false;
    }
    let Some(item) = session::playable(&s.catalog, id) else {
        return false;
    };
    let mut fresh = s.screens.watch.for_item(item);
    fresh.last_activity = now;
    s.screens.watch = fresh;
    true
}

#[cfg(not(any(debug_assertions, test)))]
#[inline(always)]
fn ensure(_s: &mut State, _now: f64) -> bool {
    false
}

/// The kit's [`Playback`] for an item and the page's state.
fn playback(s: &State, item: &Item, w: &Screen, fullscreen: bool) -> Playback {
    let version = session::version(item);
    let (previous, next) = session::neighbours(&s.catalog, item);
    let preview = w.chrome.scrub.or(w.chrome.hover).and_then(|at| {
        let file = version?;
        if let Some(image) = s.online.preview(&file.file_id, at) {
            let mut picture = crate::ui::picture::Picture::still(&item.title);
            picture.remote = Some(s.artwork.as_ref()?.preview(image));
            return Some(picture);
        }
        let thumbnail = &file.chapter_at(at as f32)?.thumbnail;
        (s.is_demo() || thumbnail.remote.is_some()).then(|| s.still(thumbnail))
    });
    let now = s.catalog.now;
    let info = s.player.as_ref().and_then(|p| p.info.as_ref());
    Playback {
        skip_back: s.connection.playback.skip_back,
        skip_forward: s.connection.playback.skip_forward,
        title: item.heading().to_owned(),
        episode: item.player_subtitle().unwrap_or_default(),
        position: w.position,
        duration: info
            .map(|i| i.duration)
            .filter(|v| *v > 0.)
            .unwrap_or_else(|| session::duration(item)),
        buffered: s.player.as_ref().map_or(0., |p| p.buffered),
        paused: w.paused,
        volume: w.volume,
        muted: w.muted,
        speed: if s.screens.party.active { 1. } else { w.speed },
        chapters: session::chapters(version),
        markers: session::markers(version),
        subtitles: session::subtitle_tracks(version, info.map(|i| i.subtitle_tracks.as_slice())),
        subtitle: w.subtitle,
        audio: session::audio_tracks(version),
        audio_track: w.audio,
        plan: live::plan(s),
        // The page draws the badges itself, beside the window buttons.
        badges: Vec::new(),
        has_previous: !s.screens.party.active && previous.is_some(),
        has_next: !s.screens.party.active && next.is_some(),
        fullscreen,
        clock: Some(f64::from(now.hour) * 3600.0 + f64::from(now.minute) * 60.0),
        preview,
    }
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let mut night = night(s);
    night.scale = t.scale;
    let t = &night;
    let (w, h) = (cx.window_width(), cx.window_height());
    let insets = cx.chrome_insets();
    let full = cx.is_full_screen();
    s.screens.watch.sync_fullscreen(full);
    if !s.is_demo()
        && s.client.is_some()
        && let Some(pending) = live::pending(s, t, cx, w, h)
    {
        return pending;
    }
    let Some(item) = routed(s).and_then(|id| {
        if s.is_demo() {
            session::playable(&s.catalog, id)
        } else {
            s.catalog.item(id)
        }
    }) else {
        return unknown(t, cx, w, h);
    };
    let screen = screen_for(s, item);
    let p = playback(s, item, &screen, full);
    let c = &screen.chrome;
    let on = on_action(act);
    let badges: Vec<&str> = s
        .catalog
        .badges(item)
        .into_iter()
        .map(|b| b.label())
        .collect();
    let top_band = TOP_BAND + insets.top;
    let mut root = el()
        .key("watch")
        .size(w, h)
        .fill(crate::theme::VIDEO_BLACK)
        .on_layout(|s: &mut State, rect| s.screens.watch.picture_height = rect[3])
        .on_key_preview(|s: &mut State, key, tx| {
            // Mouse focus on a track button must not eat the next Space or
            // Escape. Keep native button activation for keyboard navigation.
            (key.key == Key::Escape
                || (!tx.focus_visible() && matches!(&key.key, Key::Text(s) if s == " ")))
                && on_key(s, key, tx)
        })
        .on_pointer_move_local(move |s: &mut State, e: PointerEvent, tx: &mut Tx| {
            pointer_moved(s, e.window_y, top_band, h, tx)
        })
        .on_hover_change(|s: &mut State, inside: bool, _: &mut Tx| {
            if !inside {
                s.screens.watch.over_controls = false;
            }
        })
        .child(if let Some(p) = &s.player {
            live::picture(p, t, cx, w, h)
        } else {
            picture(s, t, item, w, h)
        })
        .child(drag_band(w, insets.top))
        .child(
            el().key("watch-canvas")
                .absolute(0., top_band)
                .size(w, (h - top_band - BAR_INSET - BAR_H).max(0.))
                .on_background_press(|s: &mut State, tx: &mut Tx| {
                    if s.screens.watch.chrome.open.is_some() {
                        act(s, Action::Open(None), tx);
                    } else {
                        act(s, Action::TogglePlay, tx);
                    }
                })
                .on_double_press(|s: &mut State, tx: &mut Tx| act(s, Action::Fullscreen, tx)),
        )
        .child(player::chrome_with_insets(t, &p, c, w, h, insets, &on).absolute(0.0, 0.0))
        .child(fade(
            corner(t, cx, if s.is_demo() { &badges } else { &[] }, w),
            c.visible,
        ));
    if s.screens.party.active && c.visible {
        root = root.child(super::party::player_button(s, t).absolute(space::S4, top_band));
    }
    if s.screens.subtitles.open {
        return root.child(subtitles::dialog(s, t, w, h));
    }
    if !c.visible {
        root = root.cursor(Cursor::Hidden);
    }
    root
}

/// The theme in its dark form. The player is always in the night colours, as the design
/// asks, so its lists stay dark over the picture in a light theme too.
fn night(s: &State) -> Theme {
    let server = s.server.as_ref().and_then(|server| server.accent);
    crate::theme::resolve(s.appearance.variant(true), true, server)
}

/// The still, as large as a 16 by 9 picture fits the window, with black bars around it as a
/// video would have.
fn picture(s: &State, t: &Theme, item: &Item, w: f32, h: f32) -> El {
    let (pw, ph) = if w * 9.0 > h * 16.0 {
        ((h * 16.0 / 9.0).round(), h)
    } else {
        (w, (w * 9.0 / 16.0).round())
    };
    let still = s.still(item.still.as_ref().unwrap_or(&item.backdrop));
    row()
        .key("watch-picture")
        .size(w, h)
        .center()
        .absolute(0.0, 0.0)
        .a11y_hidden()
        .child(still.el(t, pw, ph))
}

/// The top of the window, under the top bar's controls, moves the window.
fn drag_band(w: f32, top_inset: f32) -> El {
    el().key("watch-drag")
        .size(w, TOP_BAND + top_inset)
        .absolute(0.0, 0.0)
        .window_drag()
}

/// The top right corner: the technical badges, then the window buttons.
fn corner(t: &Theme, cx: &mut Cx<State>, badges: &[&str], w: f32) -> El {
    let insets = cx.chrome_insets();
    let pad_right = if insets.trailing > 0.0 {
        12.0_f32.max(insets.trailing + 12.0)
    } else {
        12.0
    };
    let mut end = row().key("watch-corner-items").gap(6.0).items_center();
    if w >= NARROW_BELOW {
        for b in badges {
            end = end.child(Badge::new(b).on_art(true).build(t));
        }
    }
    if let Some(buttons) = shell::window_buttons(t, cx, true) {
        end = end.child(buttons.ml(6.0));
    }
    row()
        .key("watch-corner")
        .w(w)
        .h(48.0)
        .pr(pad_right)
        .justify_end()
        .items_center()
        .absolute(0.0, 14.0 + insets.top)
        .child(end)
}

/// Fades a part of the controls with the kit's bars.
fn fade(el: El, visible: bool) -> El {
    let el = el
        .opacity(if visible { 1.0 } else { 0.0 })
        .opacity_motion(motion::SETTLE);
    if visible { el } else { el.inert() }
}

/// An id that names nothing the player can play.
fn unknown(t: &Theme, cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let top_inset = cx.chrome_insets().top;
    let back = Button::new(tr("common.go_back"))
        .on_art(true)
        .icon(&icons::ARROW_LEFT)
        .build(t)
        .key("watch-leave")
        .on_press(|s: &mut State, tx: &mut Tx| leave(s, tx));
    el().key("watch-unknown")
        .size(w, h)
        .fill(crate::theme::VIDEO_BLACK)
        .child(drag_band(w, top_inset))
        .child(
            col()
                .size(w, h)
                .absolute(0.0, 0.0)
                .center()
                .gap(space::S3)
                .px(space::S5)
                .child(text(tr("watch.nothing")).font(font::HEAD_M).color(t.on_ink))
                .child(
                    text(tr("watch.nothing_help"))
                        .font(font::BODY)
                        .color(t.on_ink_2)
                        .wrap()
                        .align(Align::Center)
                        .max_w(420.0),
                )
                .child(back.mt(space::S2)),
        )
        .child(corner(t, cx, &[], w))
}

/// The pointer moved over the window: the controls come back, and they stay while the pointer
/// rests on the top bar or the control bar.
fn pointer_moved(s: &mut State, y: f32, top_band: f32, h: f32, tx: &mut Tx) {
    let w = &mut s.screens.watch;
    w.over_controls = y < top_band || y > h - BAR_INSET - BAR_H - 8.0;
    activity(s, tx);
}

/// A key or the pointer moved: the controls show and the hide timer starts again. A held
/// clock starts.
fn activity(s: &mut State, tx: &mut Tx) {
    let now = tx.clock();
    let is_demo = s.is_demo();
    let w = &mut s.screens.watch;
    #[cfg(any(debug_assertions, test))]
    {
        w.clock.held = false;
    }
    w.last_activity = now;
    w.chrome.visible = true;
    tx.wake_at(now + HIDE_AFTER.as_secs_f64());
    #[cfg(any(debug_assertions, test))]
    if is_demo && !w.paused {
        tx.wake_after(TICK);
    }
    #[cfg(not(any(debug_assertions, test)))]
    let _ = is_demo;
}

/// Moves the stand-in clock up to now, so a change of play state or position starts from
/// where playback is.
#[cfg(any(debug_assertions, test))]
fn sync(s: &mut State, now: f64) {
    if !s.is_demo() {
        return;
    }
    let w = &mut s.screens.watch;
    w.clock.step(now, &mut w.position, !w.paused, w.speed);
}

#[cfg(not(any(debug_assertions, test)))]
#[inline(always)]
fn sync(_s: &mut State, _now: f64) {}

/// Carries out what the controls report.
fn act(s: &mut State, action: Action, tx: &mut Tx) {
    let now = tx.clock();
    ensure(s, now);
    let Some(id) = s.screens.watch.id.clone() else {
        return;
    };
    sync(s, now);
    activity(s, tx);
    if s.screens.watch.chrome.apply(&action) {
        return;
    }
    let (previous, next) = match s.catalog.item(&id) {
        Some(item) => session::neighbours(&s.catalog, item),
        None => (None, None),
    };
    if s.screens.party.active
        && matches!(
            action,
            Action::Previous | Action::Next | Action::SetSpeed(_)
        )
    {
        s.toasts.push(Toast::new(tr("party.fixed")), tx);
        return;
    }
    match action {
        Action::Previous => {
            if let Some(to) = previous {
                switch(s, to, tx);
            }
        }
        Action::Next => {
            if let Some(to) = next {
                switch(s, to, tx);
            }
        }
        Action::Back => leave(s, tx),
        Action::Fullscreen => {
            let next = !s.screens.watch.is_fullscreen();
            s.screens.watch.fullscreen.set(next);
            tx.set_full_screen(next);
        }
        Action::PictureInPicture => s.toasts.push(Toast::new(tr("watch.no_pip")), tx),
        Action::SubtitleSearch if !s.is_demo() => subtitles::open(s),
        Action::SubtitleSearch => s
            .toasts
            .push(Toast::new(tr("watch.no_subtitle_search")), tx),
        Action::SubtitleSettings if !s.is_demo() => {
            s.screens.watch.chrome.open = Some(Panel::SubtitleSize)
        }
        Action::SubtitleSettings => {
            s.screens.watch.paused = true;
            session::record(&mut s.catalog, &id, s.screens.watch.position);
            s.go(Route::Settings(SettingsPane::Subtitles));
        }
        _ => apply(s, &id, &action, tx),
    }
}

/// The actions a player carries out on its own state, through the kit's [`Playback::apply`].
fn apply(s: &mut State, id: &str, action: &Action, tx: &mut Tx) {
    let Some(item) = s.catalog.item(id) else {
        return;
    };
    let mut p = playback(s, item, &s.screens.watch, false);
    if s.screens.party.active && matches!(action, Action::SeekBy(_)) {
        p.position = s.screens.party.seek_origin(p.position);
    }
    p.apply(action);
    if super::party::control(s, action, &p, tx) {
        return;
    }
    if !s.is_demo() {
        live::send(s, action, &p);
    }
    let is_demo = s.is_demo();
    let w = &mut s.screens.watch;
    w.position = p.position;
    w.paused = p.paused;
    w.volume = p.volume;
    w.muted = p.muted;
    if !s.screens.party.active {
        w.speed = p.speed;
    }
    if is_demo {
        w.subtitle = p.subtitle;
        w.audio = p.audio_track;
    }
}

/// Opens another episode in place of this one. The history stays as it was, so going back
/// still returns to the page the player was opened from.
fn switch(s: &mut State, to: String, tx: &mut Tx) {
    if let Some(id) = s.screens.watch.id.take()
        && s.is_demo()
    {
        session::record(&mut s.catalog, &id, s.screens.watch.position);
    }
    s.menus.close();
    s.route = Route::Player(to);
    ensure(s, tx.clock());
    #[cfg(any(debug_assertions, test))]
    if s.is_demo() {
        tx.wake_after(TICK);
    }
}

/// Closes the player: writes where playback stopped and returns to where it came from, or to
/// Home.
fn leave(s: &mut State, tx: &mut Tx) {
    leave_for_route(s, tx);
    s.back_or_home();
    if s.screens.party.active {
        super::party::back(s);
    }
}

/// Cleans up the active player state before switching to another route (such as from the native
/// menu bar) without changing `s.route` or `s.history`.
pub(crate) fn leave_for_route(s: &mut State, tx: &mut Tx) {
    tx.instant();
    if let Some(id) = s.screens.watch.id.take()
        && s.is_demo()
    {
        sync(s, tx.clock());
        session::record(&mut s.catalog, &id, s.screens.watch.position);
    }
    s.screens.watch.chrome = Chrome::default();
    if s.screens.watch.take_fullscreen() {
        tx.set_full_screen(false);
    }
}

/// Snapshot of the active player's state for the native menu bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuInfo {
    pub paused: bool,
    pub muted: bool,
    pub speed_hundredths: u16,
    pub has_previous: bool,
    pub has_next: bool,
    pub audio: Vec<String>,
    pub active_audio: usize,
    pub subtitles: Vec<(String, bool)>,
    pub active_subtitle: Option<usize>,
}

fn format_track(label: &str, detail: &str, fallback_index: usize) -> String {
    let label = label.trim();
    let detail = detail.trim();
    if label.is_empty() {
        trf!("watch.track", number = fallback_index + 1)
    } else if detail.is_empty() {
        label.to_owned()
    } else {
        format!("{label} ({detail})")
    }
}

/// Current playback metadata for the native menu bar, or `None` when not on the player route.
pub(crate) fn menu_info(s: &State) -> Option<MenuInfo> {
    let id = routed(s)?;
    let item = if s.is_demo() {
        session::playable(&s.catalog, id)
    } else {
        s.catalog.item(id)
    }?;
    let w = screen_for(s, item);
    let version = session::version(item);
    let (previous, next) = session::neighbours(&s.catalog, item);
    let info = s.player.as_ref().and_then(|p| p.info.as_ref());
    let audio = session::audio_tracks(version)
        .into_iter()
        .enumerate()
        .map(|(i, t)| format_track(&t.label, &t.detail, i))
        .collect();
    let subtitles = session::subtitle_tracks(version, info.map(|i| i.subtitle_tracks.as_slice()))
        .into_iter()
        .enumerate()
        .map(|(i, t)| (format_track(&t.label, &t.detail, i), !t.unavailable))
        .collect();
    Some(MenuInfo {
        paused: w.paused,
        muted: w.muted,
        speed_hundredths: (w.speed * 100.0).round().clamp(0.0, u16::MAX as f32) as u16,
        has_previous: previous.is_some(),
        has_next: next.is_some(),
        audio,
        active_audio: w.audio,
        subtitles,
        active_subtitle: w.subtitle,
    })
}

/// Runs a player action from outside the watch view (such as the native menu bar).
pub(crate) fn perform(s: &mut State, action: Action, tx: &mut Tx) {
    act(s, action, tx);
}

/// Skips forward or backward by the standard seek step.
pub(crate) fn skip(s: &mut State, forward: bool, tx: &mut Tx) {
    act(s, Action::SeekBy(interval(s, forward)), tx);
}

/// Raises or lowers playback volume by one step, unmuting when raising from mute.
pub(crate) fn step_volume(s: &mut State, up: bool, tx: &mut Tx) {
    let w = &s.screens.watch;
    let level = if w.muted { 0.0 } else { w.volume };
    let next = if up {
        (level + VOLUME_STEP).min(1.0)
    } else {
        (level - VOLUME_STEP).max(0.0)
    };
    act(s, Action::SetVolume(next), tx);
}

/// The item came to its end: the next episode starts, or the page closes.
fn finish(s: &mut State, id: &str, tx: &mut Tx) {
    let next = s
        .catalog
        .item(id)
        .and_then(|item| session::neighbours(&s.catalog, item).1);
    match next {
        Some(to) => {
            s.screens.watch.position = s
                .catalog
                .item(id)
                .map_or(s.screens.watch.position, session::duration);
            switch(s, to, tx);
        }
        None => leave(s, tx),
    }
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if s.screens.subtitles.open {
        if key.key == Key::Escape {
            subtitles::dismiss(s);
            return true;
        }
        return false;
    }
    if crate::ui::kit::controls::kbd::is_fullscreen_chord(key) {
        let now = tx.clock();
        ensure(s, now);
        if s.screens.watch.id.is_some() && !s.player.as_ref().is_some_and(|p| p.error.is_some()) {
            act(s, Action::Fullscreen, tx);
            return true;
        }
        return false;
    }
    if key.mods.cmd || key.mods.ctrl || key.mods.alt || key.mods.logo {
        return false;
    }
    let now = tx.clock();
    ensure(s, now);
    if s.screens.watch.id.is_none() || s.player.as_ref().is_some_and(|p| p.error.is_some()) {
        if key.key == Key::Escape {
            leave(s, tx);
            return true;
        }
        return false;
    }
    activity(s, tx);
    let w = &s.screens.watch;
    let level = if w.muted { 0.0 } else { w.volume };
    let action = match &key.key {
        Key::Left => Action::SeekBy(interval(s, false)),
        Key::Right => Action::SeekBy(interval(s, true)),
        Key::Up => Action::SetVolume((level + VOLUME_STEP).min(1.0)),
        Key::Down => Action::SetVolume((level - VOLUME_STEP).max(0.0)),
        Key::Home => Action::SeekTo(0.0),
        Key::End => Action::SeekTo(f64::MAX),
        Key::Escape => {
            if w.chrome.open.is_some() {
                Action::Open(None)
            } else if w.is_fullscreen() {
                Action::Fullscreen
            } else {
                Action::Back
            }
        }
        Key::Text(typed) => match s
            .connection
            .shortcut_action(&typed.to_lowercase(), key.mods.shift)
        {
            " " | "k" => Action::TogglePlay,
            "j" => Action::SeekBy(interval(s, false)),
            "l" => Action::SeekBy(interval(s, true)),
            "m" => Action::ToggleMute,
            "f" => Action::Fullscreen,
            "c" => Action::Open(Some(Panel::Subtitles)),
            "a" => Action::Open(Some(Panel::Audio)),
            "s" => Action::SkipMarker(skippable(s, w)),
            "n" if key.mods.shift => Action::Next,
            "p" if key.mods.shift => Action::Previous,
            ">" => step_speed(w.speed, 1),
            "<" => step_speed(w.speed, -1),
            digit if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
                let tenth = f64::from(digit.as_bytes()[0] - b'0') / 10.0;
                let length = routed(s)
                    .and_then(|id| s.catalog.item(id))
                    .map_or(0.0, session::duration);
                Action::SeekTo(length * tenth)
            }
            _ => return false,
        },
        _ => return false,
    };
    act(s, action, tx);
    true
}

/// The marker S skips: the credits while the position is inside them, else the intro.
fn skippable(s: &State, w: &Screen) -> MarkerKind {
    let markers =
        w.id.as_deref()
            .and_then(|id| s.catalog.item(id))
            .map(|item| session::markers(session::version(item)))
            .unwrap_or_default();
    let inside = |kind| {
        markers
            .iter()
            .any(|m| m.kind == kind && m.start <= w.position && w.position < m.end)
    };
    if inside(MarkerKind::Credits) {
        MarkerKind::Credits
    } else {
        MarkerKind::Intro
    }
}

/// The next speed up or down the kit's list.
fn step_speed(speed: f32, by: i32) -> Action {
    let at = SPEEDS
        .iter()
        .position(|s| (*s - speed).abs() < 0.01)
        .unwrap_or(2) as i32;
    let to = (at + by).clamp(0, SPEEDS.len() as i32 - 1) as usize;
    Action::SetSpeed(SPEEDS[to])
}

/// Consume player updates or step the sample clock, then manage idle controls.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if routed(s).is_none() {
        return false;
    }
    let mut changed = if s.is_demo() {
        ensure(s, now)
    } else {
        live::poll(s, now, tx)
    };
    let Some(id) = s.screens.watch.id.clone() else {
        return changed;
    };
    #[cfg(any(debug_assertions, test))]
    {
        let length = s.catalog.item(&id).map_or(0.0, session::duration);
        let is_demo = s.is_demo();
        let w = &mut s.screens.watch;
        let playing = !w.paused;
        if is_demo {
            changed |= w.clock.step(now, &mut w.position, playing, w.speed) > 0.0;
        }
        if is_demo && playing && !w.clock.held && w.position >= length {
            finish(s, &id, tx);
            return true;
        }
        if playing && is_demo {
            tx.wake_after(TICK);
        }
    }
    #[cfg(not(any(debug_assertions, test)))]
    let _ = &id;
    let w = &mut s.screens.watch;
    let playing = !w.paused;
    if w.chrome.visible && !w.clock_held() {
        let idle = now - w.last_activity;
        let rest = Playback {
            paused: w.paused,
            ..Playback::default()
        };
        let keep = s.screens.party.open
            || w.over_controls
            || w.chrome.volume_active()
            || s.screens.subtitles.open;
        if !keep && w.chrome.should_hide(&rest, idle) {
            w.chrome.visible = false;
            w.chrome.hover = None;
            changed = true;
        } else if playing && idle < HIDE_AFTER.as_secs_f64() {
            tx.wake_at(w.last_activity + HIDE_AFTER.as_secs_f64());
        }
    }
    // mpv composites captions into the video before Rune draws the controls.
    // Reserve room only while the control bar is actually on screen.
    if let Some(player) = &mut s.player {
        let position = if w.chrome.visible && w.picture_height > 0. {
            (100. - (BAR_INSET + BAR_H) * 100. / w.picture_height)
                .round()
                .clamp(50., 100.) as u8
        } else {
            100
        };
        player.subtitle_position(position);
    }
    changed
}

/// A scene's state: the item loaded at a fixed position, the clock held until the first
/// input so renders do not drift.
#[cfg(any(debug_assertions, test))]
fn scene(s: &mut State, id: &str, position: f64, paused: bool, chrome: Chrome) {
    *s = State::demo();
    s.go(Route::Player(id.to_owned()));
    let Some(item) = session::playable(&s.catalog, id) else {
        return;
    };
    let mut w = Screen::default().for_item(item);
    w.position = position;
    w.paused = paused;
    w.chrome = chrome;
    w.volume = 0.7;
    w.clock.held = true;
    s.screens.watch = w;
}

#[cfg(any(debug_assertions, test))]
fn open(panel: Panel) -> Chrome {
    Chrome {
        open: Some(panel),
        ..Chrome::default()
    }
}

/// The Breakwater at the board's moment, 29:44.
#[cfg(any(debug_assertions, test))]
const AT: f64 = 29.0 * 60.0 + 44.0;

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("watch-find-subtitles", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            true,
            Chrome::default(),
        );
        subtitles::example(s);
    }),
    ("watch", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            false,
            Chrome::default(),
        )
    }),
    ("watch-paused", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            true,
            Chrome::default(),
        )
    }),
    ("watch-hidden", |s| {
        let hidden = Chrome {
            visible: false,
            ..Chrome::default()
        };
        scene(s, crate::model::fixtures::BREAKWATER, AT, false, hidden)
    }),
    ("watch-audio", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            false,
            open(Panel::Audio),
        )
    }),
    ("watch-subtitles", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            false,
            open(Panel::Subtitles),
        )
    }),
    ("watch-chapters", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            false,
            open(Panel::Chapters),
        )
    }),
    ("watch-speed", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            AT,
            false,
            open(Panel::Speed),
        )
    }),
    ("watch-intro", |s| {
        scene(
            s,
            crate::model::fixtures::BREAKWATER,
            95.0,
            false,
            Chrome::default(),
        )
    }),
    ("watch-film", |s| {
        scene(s, FILM, 46.0 * 60.0 + 12.0, false, Chrome::default())
    }),
    ("watch-unknown", |s| {
        *s = State::demo();
        s.go(Route::Player("nothing-by-this-id".to_owned()));
    }),
];

/// The film the scenes and tests play: The Long Harvest, part way through.
#[cfg(any(debug_assertions, test))]
const FILM: &str = "movie-the-long-harvest";
