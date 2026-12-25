//! The toast, `.k-toast`: a short message at the bottom centre of the window that leaves by
//! itself. One shows at a time and the rest wait their turn.
//!
//! [`Toasts`] is the queue and its clock. It runs on the window's logical clock (`Tx::clock`):
//! pushing a toast arms a wake with `Tx::wake_at`, and the app's `poll` calls
//! [`Toasts::poll`] to retire the toast whose time is up and start the next.
//!
//! A television draws it with [`banner`] instead of [`layer`]: larger, longer and at the top.

use std::collections::VecDeque;

use rune::{Color, Cx, El, Icon, Transition, Tx, icon, row, text};

use super::{Lens, surface};

use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::{font, icons, kit};

/// How long a toast stays when nothing holds it, in seconds.
pub const SECS: f64 = 4.0;

/// The colour of a toast's icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Something worked: a check in `ok`.
    Ok,
    /// Something failed: the info mark in `danger`.
    Danger,
}

impl Tone {
    fn color(self, t: &Theme) -> Color {
        match self {
            Tone::Ok => t.ok,
            Tone::Danger => t.danger,
        }
    }
}

/// One message.
#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub icon: Option<(&'static Icon, Tone)>,
    /// A label and the id the action handler receives, such as ("Undo", "undo-watchlist").
    pub action: Option<(String, String)>,
    /// Seconds it stays on screen.
    pub secs: f64,
}

impl Toast {
    pub fn new(message: impl Into<String>) -> Self {
        Toast {
            message: message.into(),
            icon: None,
            action: None,
            secs: SECS,
        }
    }

    /// Something worked. Shows a check.
    pub fn ok(message: impl Into<String>) -> Self {
        Toast::new(message).icon(&icons::CHECK, Tone::Ok)
    }

    /// Something failed. Shows the info mark in the danger colour.
    pub fn error(message: impl Into<String>) -> Self {
        Toast::new(message).icon(&icons::INFO, Tone::Danger)
    }

    pub fn icon(mut self, icon: &'static Icon, tone: Tone) -> Self {
        self.icon = Some((icon, tone));
        self
    }

    /// One action, such as Undo. Pressing it sends `id` to the action handler and closes the
    /// toast.
    pub fn action(mut self, label: impl Into<String>, id: impl Into<String>) -> Self {
        self.action = Some((label.into(), id.into()));
        self
    }
}

/// The queue of toasts and the timer of the one on screen. The app keeps one in its state.
#[derive(Clone, Debug, Default)]
pub struct Toasts {
    queue: VecDeque<Toast>,
    /// When the front toast leaves, on `Tx::clock`. `None` while it is held or none shows.
    due: Option<f64>,
    /// Seconds the front toast has left while the pointer holds it.
    held: Option<f64>,
    /// The window is a television, so a toast stays for as long as its words take to read
    /// across a room.
    pub television: bool,
    /// What has focus on a television, so that the toast can keep clear of it.
    focus: Option<String>,
}

impl Toasts {
    /// The toast on screen.
    pub fn current(&self) -> Option<&Toast> {
        self.queue.front()
    }

    /// How many wait behind the one on screen.
    pub fn waiting(&self) -> usize {
        self.queue.len().saturating_sub(1)
    }

    /// Queues `toast`. It shows at once when none is on screen.
    pub fn push(&mut self, toast: Toast, tx: &mut Tx) {
        self.queue.push_back(toast);
        if self.queue.len() == 1 {
            self.start(tx.clock(), tx);
        }
    }

    /// Takes the front toast away and starts the next.
    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.queue.pop_front();
        self.held = None;
        self.due = None;
        if !self.queue.is_empty() {
            self.start(tx.clock(), tx);
        }
    }

    /// Call from the app's `poll` with its clock. Retires the toast whose time is up and starts
    /// the next. True when what shows changed.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let focus = tx.focused().filter(|_| self.television);
        let mut moved = self.focus.as_deref() != focus;
        if moved {
            self.focus = focus.map(str::to_owned);
            moved = !self.queue.is_empty();
        }
        let retired = match self.due {
            Some(due) if clock >= due => {
                self.queue.pop_front();
                self.due = None;
                if !self.queue.is_empty() {
                    self.start(clock, tx);
                }
                true
            }
            _ => false,
        };
        retired || moved
    }

    /// The pointer entered or left the toast. While it is inside the clock stops.
    pub fn hold(&mut self, on: bool, clock: f64, tx: &mut Tx) {
        if on {
            if let Some(due) = self.due.take() {
                self.held = Some((due - clock).max(0.0));
            }
        } else if let Some(left) = self.held.take() {
            // Give the reader a moment after the pointer leaves.
            let due = clock + left.max(1.0);
            self.due = Some(due);
            tx.wake_at(due);
        }
    }

    fn start(&mut self, clock: f64, tx: &mut Tx) {
        let mut secs = self.queue.front().map_or(SECS, |t| t.secs);
        if self.television {
            let letters = self.queue.front().map_or(0, |t| t.message.chars().count());
            secs = (secs + letters as f64 * 0.05).max(6.);
        }
        let due = clock + secs;
        self.due = Some(due);
        self.held = None;
        tx.wake_at(due);
    }
}

/// A toast drawn in place, without behaviour. `action` presses nothing. For still renders.
pub fn card(t: &Theme, toast: &Toast) -> El {
    draw::<()>(t, toast, None)
}

/// The toast on screen, pinned to the bottom centre of the window, or `None` when the queue is
/// empty. Put it in the overlay layer. `lens` finds the [`Toasts`] in the state, and `on_action`
/// receives the id of a pressed action after the toast closes.
pub fn layer<S: 'static>(
    t: &Theme,
    toasts: &Toasts,
    lens: Lens<S, Toasts>,
    on_action: impl Fn(&mut S, &str, &mut Tx) + 'static,
) -> Option<El> {
    let toast = toasts.current()?;
    let press = toast.action.as_ref().map(|(_, id)| {
        let id = id.clone();
        Box::new(move |s: &mut S, tx: &mut Tx| {
            lens(s).dismiss(tx);
            on_action(s, &id, tx);
        }) as Press<S>
    });
    let card = draw(t, toast, press).key("toast").on_hover_change(
        move |s: &mut S, on: bool, tx: &mut Tx| {
            let clock = tx.clock();
            lens(s).hold(on, clock, tx);
        },
    );
    Some(
        slide(row().key("toasts"), 1.)
            .pin(Some(0.0), None, Some(0.0), Some(space::S6))
            .justify_center()
            .child(card),
    )
}

/// The toast on a television, at the top of the page, where a page has its title and few of its
/// controls. While the remote is up there the toast is at the bottom. `left` and `right` are what
/// the sidebar and an open sheet take from the page. It has no action, because the arrows would
/// have to find it before it leaves.
pub fn banner<S>(t: &Theme, toasts: &Toasts, cx: &Cx<S>, [left, right]: [f32; 2]) -> Option<El> {
    const TOP: f32 = space::S5;
    /// A toast of three lines.
    const TALL: f32 = 112.;
    let toast = toasts.current()?;
    let below = toasts
        .focus
        .as_deref()
        .and_then(|key| cx.window_layout(key))
        // The player's picture is as tall as the window and has nothing to cover.
        .is_some_and(|[_, y, _, h]| y < TOP + TALL && h < cx.window_height() / 2.);
    let mut card = row()
        .key("toast")
        .min_h(56.)
        .max_w(520.)
        .px(space::S5)
        .py(space::S4)
        .gap(space::S4)
        .items_center()
        .radius(radius::R3)
        .fill(t.surface_3)
        .border(1., t.line_2)
        .role("status")
        .label(toast.message.clone());
    if let Some((i, tone)) = toast.icon {
        card = card.child(icon(i, 24.).color(tone.color(t)).a11y_hidden());
    }
    card = card.child(
        text(toast.message.clone())
            .font(font::SETTING)
            .color(t.fg)
            .wrap()
            .shrink()
            .a11y_hidden(),
    );
    let strip = slide(row().key("toasts"), if below { 1. } else { -1. }).justify_center();
    let strip = if below {
        strip.pin(Some(left), None, Some(right), Some(TOP))
    } else {
        strip.pin(Some(left), Some(TOP), Some(right), None)
    };
    Some(strip.inert().child(surface::pop(card, t)))
}

/// A toast comes in over the edge of the window it sits at and leaves the same way. `down` is 1
/// at the bottom and -1 at the top.
fn slide(strip: El, down: f32) -> El {
    /// Farther than the tallest toast and its distance from the edge.
    const AWAY: f32 = 160.;
    strip
        .animated_changes()
        .transition(Transition::offset(0., down * AWAY).fade_last(0.01))
        .transition_motion(motion::SETTLE, motion::SETTLE)
}

type Press<S> = Box<dyn Fn(&mut S, &mut Tx)>;

fn draw<S: 'static>(t: &Theme, toast: &Toast, press: Option<Press<S>>) -> El {
    let style = font::BODY.lh(18.0);
    let mut el = row()
        .min_h(40.0)
        .max_w(560.0)
        .px(14.0)
        .py(space::S2)
        .gap(10.0)
        .items_center()
        .radius(radius::R3)
        .fill(t.surface_2)
        .border(1.0, t.line_2)
        .role("status")
        .label(toast.message.clone());
    if let Some((i, tone)) = toast.icon {
        el = el.child(icon(i, 16.0).color(tone.color(t)).a11y_hidden());
    }
    el = el.child(
        text(toast.message.clone())
            .font(style)
            .color(t.fg)
            .wrap()
            .shrink()
            .a11y_hidden(),
    );
    if let Some((label, _)) = &toast.action {
        let action = row()
            // CSS puts the label 6 points further out than the gap; the press target's own
            // padding eats into that and into the toast's end padding.
            .ml(6.0 - space::S2)
            .mr(-space::S2)
            .h(24.0)
            .px(space::S2)
            .items_center()
            .radius(radius::FULL)
            .role("button")
            .label(label.clone())
            .child(
                text(label.clone())
                    .font(font::strong(font::LABEL_M))
                    .color(t.accent_text)
                    .a11y_hidden(),
            );
        el = el.child(match press {
            Some(press) => kit::focus_ring(
                action
                    .key("toast-action")
                    .focusable(true)
                    .hover_fill(t.line)
                    .press_fill(t.line_2)
                    .hover_motion(motion::SNAP, motion::SNAP)
                    .on_press(move |s: &mut S, tx: &mut Tx| press(s, tx)),
                t,
            ),
            None => action,
        });
    }
    surface::pop(el, t)
}
