//! The player's controls. They sit on the picture, so they take the fixed night colours. The
//! played part of the seek bar is the one themed colour.
//!
//! Nothing here plays anything. A view reads a [`Playback`], what the player is doing, and a
//! [`Chrome`], what the controls themselves show, and reports every press, drag and key as an
//! [`Action`] through one handler. The app maps the actions to libmpv and feeds the new state
//! back. [`Chrome::apply`] handles the actions that only change the controls.

use std::rc::Rc;

use rune::{Cx, El, Tx};

#[cfg(any(debug_assertions, test))]
use crate::app::State;
use crate::i18n::tr;
use crate::theme::Theme;
use crate::ui::picture::Picture;

mod bars;
mod controls;
mod lists;
mod seek;

#[cfg(any(debug_assertions, test))]
mod gallery;
#[cfg(test)]
mod tests;

pub use bars::{BAR_H, chrome, chrome_with_insets};
pub use lists::SPEEDS;
pub use seek::seek_bar;

/// Below this width the bars fold: the right-hand cluster becomes one "more" button and the
/// end time goes.
pub const NARROW_BELOW: f32 = crate::theme::tok::size::COMPACT_BELOW;

/// How long the pointer rests while playing before the controls fade out.
pub const HIDE_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

/// A chapter, from its start to the next chapter's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub start: f64,
    pub title: String,
}

/// A span the server marks, such as the intro or the credits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Intro,
    Credits,
}

/// A marked span in seconds. The seek bar draws it as a brighter span.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub kind: MarkerKind,
    pub start: f64,
    pub end: f64,
}

/// One subtitle or audio track as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// "English", "Deutsch (forced)".
    pub label: String,
    /// The codec or layout at the end of the row: "SRT", "PGS", "5.1".
    pub detail: String,
    pub unavailable: bool,
}

impl Track {
    pub fn new(label: &str, detail: &str) -> Self {
        Track {
            label: label.to_owned(),
            detail: detail.to_owned(),
            unavailable: false,
        }
    }
}

/// Quality names follow the order offered by Silo, beginning with Auto.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub summary: String,
    pub qualities: Vec<String>,
    pub selected: usize,
    pub subtitle_scale: f32,
    pub subtitle_search: bool,
}

/// What the player is doing, as plain data. Times are seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    pub skip_back: u8,
    pub skip_forward: u8,
    /// The series or the film.
    pub title: String,
    /// The episode line, "S2 E7, The Breakwater". Empty for a film.
    pub episode: String,
    pub position: f64,
    pub duration: f64,
    /// How far the player has loaded, from the start.
    pub buffered: f64,
    pub paused: bool,
    /// 0 to 1.
    pub volume: f32,
    pub muted: bool,
    /// 1 is normal speed.
    pub speed: f32,
    pub chapters: Vec<Chapter>,
    pub markers: Vec<Marker>,
    pub subtitles: Vec<Track>,
    /// The subtitle track in use. `None` is off.
    pub subtitle: Option<usize>,
    pub audio: Vec<Track>,
    pub audio_track: usize,
    pub plan: Option<Plan>,
    /// Technical badges in the top bar, such as "4K" and "HDR10".
    pub badges: Vec<String>,
    pub has_previous: bool,
    pub has_next: bool,
    pub fullscreen: bool,
    /// The local wall clock in seconds since midnight, for "Ends at". `None` hides it.
    pub clock: Option<f64>,
    /// The still the hover bubble shows, cut from the seek sprite sheet. `None` shows the
    /// time alone.
    pub preview: Option<Picture>,
}

impl Default for Playback {
    fn default() -> Self {
        Playback {
            skip_back: 10,
            skip_forward: 10,
            title: String::new(),
            episode: String::new(),
            position: 0.0,
            duration: 0.0,
            buffered: 0.0,
            paused: true,
            volume: 1.0,
            muted: false,
            speed: 1.0,
            chapters: Vec::new(),
            markers: Vec::new(),
            subtitles: Vec::new(),
            subtitle: None,
            audio: Vec::new(),
            audio_track: 0,
            plan: None,
            badges: Vec::new(),
            has_previous: false,
            has_next: false,
            fullscreen: false,
            clock: None,
            preview: None,
        }
    }
}

impl Playback {
    /// The chapter playing at `at`, by index.
    pub fn chapter_at(&self, at: f64) -> Option<usize> {
        self.chapters.iter().rposition(|c| c.start <= at)
    }

    /// The marker of this kind that holds `at`.
    pub fn marker_at(&self, kind: MarkerKind, at: f64) -> Option<&Marker> {
        self.markers
            .iter()
            .find(|m| m.kind == kind && m.start <= at && at < m.end)
    }

    /// Clamps a time to the item.
    pub fn clamp(&self, at: f64) -> f64 {
        at.clamp(0.0, self.duration.max(0.0))
    }

    /// The level the volume control shows: 0 while muted.
    pub fn audible(&self) -> f32 {
        if self.muted { 0.0 } else { self.volume }
    }

    /// Applies an action as a player would, for the gallery and the tests. The real app sends
    /// the action to libmpv instead and reads the result back.
    pub fn apply(&mut self, action: &Action) {
        match *action {
            Action::TogglePlay => self.paused = !self.paused,
            Action::SeekTo(at) => self.position = self.clamp(at),
            Action::SeekBy(by) => self.position = self.clamp(self.position + by),
            Action::SetVolume(v) => {
                self.volume = v.clamp(0.0, 1.0);
                self.muted = false;
            }
            Action::ToggleMute => self.muted = !self.muted,
            Action::PickSubtitle(i) => self.subtitle = i,
            Action::PickAudio(i) => self.audio_track = i,
            Action::SetSpeed(s) => self.speed = s,
            Action::PickChapter(i) => {
                if let Some(c) = self.chapters.get(i) {
                    self.position = c.start;
                }
            }
            Action::SkipMarker(kind) => {
                if let Some(end) = self.marker_at(kind, self.position).map(|m| m.end) {
                    self.position = self.clamp(end);
                }
            }
            Action::Fullscreen => self.fullscreen = !self.fullscreen,
            _ => {}
        }
    }
}

/// A list the controls open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Subtitles,
    Audio,
    Speed,
    Chapters,
    Quality,
    SubtitleSize,
    /// The folded cluster on a narrow window.
    More,
}

/// What the controls themselves show, apart from playback. The app keeps one per player.
#[derive(Clone, Debug, PartialEq)]
pub struct Chrome {
    /// The bars are showing. See [`Chrome::should_hide`].
    pub visible: bool,
    /// Where the pointer is over the seek bar, as a time.
    pub hover: Option<f64>,
    /// Where a drag on the seek bar is. The bar shows it in place of the position.
    pub scrub: Option<f64>,
    /// The right time label shows what is left instead of the total.
    pub remaining: bool,
    /// The list that is open.
    pub open: Option<Panel>,
    pub volume_hover: bool,
    pub volume_focus: bool,
}

impl Default for Chrome {
    fn default() -> Self {
        Chrome {
            visible: true,
            hover: None,
            scrub: None,
            remaining: false,
            open: None,
            volume_hover: false,
            volume_focus: false,
        }
    }
}

impl Chrome {
    /// The time the bar shows: the drag while scrubbing, else the position.
    pub fn shown(&self, p: &Playback) -> f64 {
        p.clamp(self.scrub.unwrap_or(p.position))
    }

    /// The speaker or volume rail has hover or focus.
    pub fn volume_active(&self) -> bool {
        self.volume_hover || self.volume_focus
    }

    /// Whether the bars should fade after the pointer and the keys rested `idle` seconds. They
    /// stay while paused, while a list is open and while the seek bar is held.
    pub fn should_hide(&self, p: &Playback, idle: f64) -> bool {
        !p.paused && self.open.is_none() && self.scrub.is_none() && idle >= HIDE_AFTER.as_secs_f64()
    }

    /// Applies the actions that only change the controls. Returns false for an action the
    /// player has to carry out.
    pub fn apply(&mut self, action: &Action) -> bool {
        match *action {
            Action::Hover(at) => self.hover = at,
            Action::Scrubbing(at) => self.scrub = Some(at),
            Action::SeekTo(_) => {
                self.scrub = None;
                return false;
            }
            Action::ToggleTimeMode => self.remaining = !self.remaining,
            Action::Open(panel) => {
                self.open = if self.open == panel { None } else { panel };
            }
            Action::VolumeHover(on) => self.volume_hover = on,
            Action::VolumeFocus(on) => self.volume_focus = on,
            Action::Activity => self.visible = true,
            Action::PickSubtitle(_)
            | Action::PickAudio(_)
            | Action::SetSpeed(_)
            | Action::PickQuality(_)
            | Action::SetSubtitleScale(_)
            | Action::PickChapter(_) => {
                self.open = None;
                return false;
            }
            _ => return false,
        }
        true
    }
}

/// Everything the user can do with the controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    TogglePlay,
    /// Jump to a time. A drag on the seek bar ends with one of these.
    SeekTo(f64),
    /// Jump by seconds from the position: the back 10 and forward 10 buttons.
    SeekBy(f64),
    /// The seek bar is being dragged and is at this time. For a preview frame.
    Scrubbing(f64),
    /// The pointer is over the seek bar at this time, or left it.
    Hover(Option<f64>),
    Previous,
    Next,
    /// 0 to 1. Setting a level unmutes.
    SetVolume(f32),
    ToggleMute,
    VolumeHover(bool),
    VolumeFocus(bool),
    /// The time label was pressed: remaining or total.
    ToggleTimeMode,
    /// Open this list, or close the open one with `None`. Opening the open one closes it.
    Open(Option<Panel>),
    PickSubtitle(Option<usize>),
    PickAudio(usize),
    SetSpeed(f32),
    PickChapter(usize),
    PickQuality(usize),
    SetSubtitleScale(f32),
    PictureInPicture,
    Fullscreen,
    /// The back arrow in the top bar.
    Back,
    /// The subtitle list's "Search for subtitles".
    SubtitleSearch,
    /// The subtitle list's "Subtitle settings".
    SubtitleSettings,
    /// Skip to the end of the marker the playhead is in.
    SkipMarker(MarkerKind),
    /// The pointer moved or a key went down. The bars come back.
    Activity,
}

/// The one handler the controls report through.
pub type OnAction<S> = Rc<dyn Fn(&mut S, Action, &mut Tx)>;

/// Wraps a closure as an [`OnAction`].
pub fn on_action<S>(f: impl Fn(&mut S, Action, &mut Tx) + 'static) -> OnAction<S> {
    Rc::new(f)
}

/// A time as the player shows it: `1:02:45`, `42:07`, `0:05`.
pub fn format_time(secs: f64) -> String {
    let total = if secs.is_finite() {
        secs.max(0.0).floor() as u64
    } else {
        0
    };
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// A time as a screen reader says it: "1 hour 2 minutes 45 seconds".
pub fn spoken_time(secs: f64) -> String {
    let total = if secs.is_finite() {
        secs.max(0.0).floor() as u64
    } else {
        0
    };
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    let unit = |n: u64, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(unit(h, tr("units.hour"), tr("units.hours")));
    }
    if m > 0 {
        parts.push(unit(m, tr("units.minute"), tr("units.minutes")));
    }
    if s > 0 || parts.is_empty() {
        parts.push(unit(s, tr("units.second"), tr("units.seconds")));
    }
    parts.join(" ")
}

/// A wall-clock time of day as `22:14`, from seconds since midnight.
pub fn clock_time(secs: f64) -> String {
    let total = (secs.max(0.0).floor() as u64) % 86_400;
    format!("{}:{:02}", total / 3600, total / 60 % 60)
}

/// Every variant and state of what this module builds. The `kit-player` scene shows it.
#[cfg(any(debug_assertions, test))]
pub fn gallery(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    gallery::gallery(s, t, cx)
}

/// Fills `s.scratch` with what the gallery's samples need before the first frame.
#[cfg(any(debug_assertions, test))]
pub fn gallery_setup(s: &mut State) {
    gallery::setup(s);
}
