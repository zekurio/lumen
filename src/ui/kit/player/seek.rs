//! The seek bar, `.k-seek`: track, buffered, played, markers, chapter ticks, thumb, and the
//! time bubble over the pointer.

use rune::{Color, Drag, El, Key, KeyEvent, Phase, PointerEvent, Tx, col, el, text};

use super::{Action, Chrome, OnAction, Playback, format_time, spoken_time};

use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::{font, kit};

/// The bar's box. The track sits in its middle.
pub(super) const HEIGHT: f32 = 16.0;
const TRACK: f32 = 4.0;
/// The track under the pointer or a drag.
const TRACK_HOT: f32 = 6.0;
const THUMB: f32 = 14.0;
/// Seconds an arrow moves, and with Shift.
pub(super) const STEP: f64 = 5.0;
pub(super) const STEP_BIG: f64 = 30.0;
/// The bubble over the pointer.
const BUBBLE_W: f32 = 184.0;
/// The bubble without a still: the time and the chapter.
const BUBBLE_W_TEXT: f32 = 120.0;
const BUBBLE_GAP: f32 = 18.0;

/// The track of a seek bar, `w` by `h`: what has loaded, what has played up to `shown`, the
/// marked spans and a gap at every chapter.
pub fn track(t: &Theme, p: &Playback, shown: f64, w: f32, h: f32) -> El {
    let x_of = |at: f64| {
        if p.duration > 0.0 {
            (at / p.duration).clamp(0.0, 1.0) as f32 * w
        } else {
            0.0
        }
    };
    let mut track = el()
        .size(w, h)
        .radius(radius::FULL)
        .fill(Color::WHITE.alpha(0.24))
        .a11y_hidden()
        .child(
            el().size(x_of(p.buffered), h)
                .absolute(0.0, 0.0)
                .radius(radius::FULL)
                .fill(Color::WHITE.alpha(0.28)),
        )
        .child(
            el().key("seek-played")
                .size(x_of(shown), h)
                .absolute(0.0, 0.0)
                .radius(radius::FULL)
                .fill(t.accent),
        );
    for m in &p.markers {
        let (a, b) = (x_of(m.start), x_of(m.end));
        track = track.child(
            el().size((b - a).max(2.0), h + 2.0)
                .absolute(a, -1.0)
                .radius(2.0)
                .fill(Color::WHITE.alpha(0.62)),
        );
    }
    for ch in p.chapters.iter().filter(|ch| ch.start > 0.0) {
        track = track.child(
            el().size(2.0, h + 4.0)
                .absolute(x_of(ch.start) - 1.0, -2.0)
                .fill(t.ink),
        );
    }
    track
}

/// The seek bar, `w` points wide. It reports hover, scrubbing and seeking through `on`.
///
/// A drag reports [`Action::Scrubbing`] at every step and one [`Action::SeekTo`] on release.
/// Left and Right seek by 5 seconds, by 30 with Shift. Home and End jump to the ends.
pub fn seek_bar<S: 'static>(t: &Theme, p: &Playback, c: &Chrome, w: f32, on: &OnAction<S>) -> El {
    let duration = p.duration.max(0.0);
    let frac = |at: f64| {
        if duration > 0.0 {
            (at / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    };
    let shown = c.shown(p);
    let hot = c.hover.is_some() || c.scrub.is_some();
    let th = if hot { TRACK_HOT } else { TRACK };
    let x_of = move |at: f64| frac(at) * w;

    let mut track = track(t, p, shown, w, th)
        .key("seek-track")
        .absolute(0.0, (HEIGHT - th) / 2.0);
    if let Some(at) = c.hover.filter(|_| c.scrub.is_none()) {
        track = track.child(
            el().size(2.0, th + 8.0)
                .absolute(x_of(at) - 1.0, -4.0)
                .radius(1.0)
                .fill(t.on_ink),
        );
    }

    let thumb = el()
        .key("seek-thumb")
        .size(THUMB, THUMB)
        .absolute(x_of(shown) - THUMB / 2.0, (HEIGHT - THUMB) / 2.0)
        .radius(radius::FULL)
        .fill(t.on_ink)
        .shadow(1.0, 4.0, Color::BLACK.alpha(0.5))
        .a11y_hidden();

    let time_at = move |x: f32| f64::from((x / w).clamp(0.0, 1.0)) * duration;
    let (on_move, on_leave, on_drag, on_key, on_set) =
        (on.clone(), on.clone(), on.clone(), on.clone(), on.clone());
    let position = p.position;
    let mut bar = el()
        .key("seek")
        .size(w, HEIGHT)
        .role("slider")
        .label(tr("player.seek"))
        .range_value(shown, 0.0, duration.max(1e-6))
        .range_step(STEP)
        .a11y_value(trf!(
            "player.position",
            position = spoken_time(shown),
            total = spoken_time(duration),
        ))
        .focusable(true)
        .focus_ring_radius(radius::FULL)
        .hover_motion(motion::SNAP, motion::SNAP)
        .on_pointer_move_local(move |s: &mut S, e: PointerEvent, tx: &mut Tx| {
            on_move(s, Action::Hover(Some(time_at(e.x))), tx);
        })
        .on_hover_change(move |s: &mut S, inside: bool, tx: &mut Tx| {
            if !inside {
                on_leave(s, Action::Hover(None), tx);
            }
        })
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            let at = time_at(d.x);
            match d.phase {
                Phase::Down => {
                    d.data = position as f32;
                    on_drag(s, Action::Scrubbing(at), tx);
                }
                Phase::Move => {
                    on_drag(s, Action::Scrubbing(at), tx);
                    tx.instant();
                }
                Phase::Up => {
                    let end = if d.cancelled() { f64::from(d.data) } else { at };
                    on_drag(s, Action::SeekTo(end), tx);
                }
            }
        })
        .on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| {
            let step = if e.mods.shift { STEP_BIG } else { STEP };
            let action = match e.key {
                Key::Left => Action::SeekTo((position - step).max(0.0)),
                Key::Right => Action::SeekTo((position + step).min(duration)),
                Key::Home => Action::SeekTo(0.0),
                Key::End => Action::SeekTo(duration),
                _ => return false,
            };
            on_key(s, action, tx);
            true
        })
        .on_set_value(move |s: &mut S, v: f64, tx: &mut Tx| {
            on_set(s, Action::SeekTo(v.clamp(0.0, duration)), tx);
        })
        .child(track)
        .child(thumb);
    bar = kit::focus_ring(bar, t);
    if let Some(at) = c.scrub.or(c.hover) {
        bar = bar.child(bubble(t, p, at, x_of(at), w));
    }
    bar
}

/// The bubble over the pointer: a still when the server has a sprite sheet, the time, and the
/// chapter's name.
fn bubble(t: &Theme, p: &Playback, at: f64, x: f32, w: f32) -> El {
    let chapter = p.chapter_at(at).map(|i| p.chapters[i].title.clone());
    let still_w = BUBBLE_W - 8.0;
    let still_h = (still_w * 9.0 / 16.0).round();
    let mut h = 4.0 + 14.0 + 8.0;
    let bw = if p.preview.is_some() {
        BUBBLE_W
    } else {
        BUBBLE_W_TEXT
    };
    let mut body = col().items_center().w(bw).pt(4.0).pb(8.0).px(4.0);
    if let Some(picture) = &p.preview {
        h += still_h + 7.0;
        body = body.child(
            picture
                .el(t, still_w, still_h)
                .radius(radius::R2)
                .clip_rounded(radius::R2),
        );
        body = body.child(el().h(7.0));
    } else {
        h += 4.0;
        body = body.pt(8.0);
    }
    body = body.child(
        text(format_time(at))
            .font(rune::TextStyle {
                weight: 700.0,
                line_height: 14.0,
                ..font::num(font::STRONG)
            })
            .color(t.on_ink),
    );
    if let Some(name) = chapter {
        h += 16.0;
        body = body.child(el().h(4.0)).child(
            text(name)
                .font(rune::TextStyle {
                    size: 12.0,
                    line_height: 12.0,
                    ..font::BODY
                })
                .color(t.on_ink_2),
        );
    }
    let left = (x - bw / 2.0).clamp(0.0, (w - bw).max(0.0));
    let bubble = body
        .key("seek-bubble")
        .h(h)
        .absolute(left, -(h + BUBBLE_GAP))
        .radius(radius::R3)
        .fill(t.scrim)
        .backdrop_blur(20.0)
        .inert()
        .a11y_hidden();
    kit::pop_shadow(bubble, t)
}
