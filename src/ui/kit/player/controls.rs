//! The buttons on the control bar: transport, times, volume and the right-hand cluster.

use rune::{Color, Drag, El, Icon, Key, KeyEvent, Phase, Tx, el, icon, row, text};

use super::{Action, Chrome, OnAction, Panel, Playback, clock_time, format_time};

use crate::i18n::{decimal, tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::{font, icons, kit};

/// A control bar button, 36 points.
pub(super) const SIDE: f32 = 36.0;
/// Play and pause, the largest.
pub(super) const SIDE_LG: f32 = 44.0;
const GLYPH: f32 = 20.0;
const GLYPH_SEEK: f32 = 22.0;
const GLYPH_LG: f32 = 24.0;
/// The volume slider's track.
const VOL_W: f32 = 72.0;
const VOL_KNOB: f32 = 10.0;
const VOL_STEP: f32 = 0.05;

/// The mute button's icon for a level of 0 to 1: a cross while muted, then no wave, one wave
/// and two waves as the level rises.
pub fn volume_icon(volume: f32, muted: bool) -> &'static Icon {
    if muted {
        &icons::VOLUME_OFF
    } else if volume <= 0.0 {
        &icons::VOLUME_SILENT
    } else if volume < 0.5 {
        &icons::VOLUME_LOW
    } else {
        &icons::VOLUME
    }
}

/// A round button on the picture: clear at rest, a pane of light under the pointer or while
/// its list is open. The caller adds `.on_press` and a key.
pub(super) fn button(t: &Theme, glyph: &'static Icon, label: &str, open: bool) -> El {
    sized(t, glyph, label, SIDE, GLYPH, open)
}

pub(super) fn sized(
    t: &Theme,
    glyph: &'static Icon,
    label: &str,
    side: f32,
    glyph_size: f32,
    open: bool,
) -> El {
    dress(
        t,
        row()
            .size(side, side)
            .center()
            .role("button")
            .label(label)
            .help(label)
            .child(icon(glyph, glyph_size).color(t.on_ink).a11y_hidden()),
        open,
    )
}

/// Fill, hover, press and focus for a control on the picture.
fn dress(t: &Theme, el: El, open: bool) -> El {
    let rest = if open {
        Color::WHITE.alpha(0.16)
    } else {
        Color::TRANSPARENT
    };
    let el = el
        .radius(radius::FULL)
        .fill(rest)
        .hover_fill(Color::WHITE.alpha(if open { 0.2 } else { 0.14 }))
        .press_fill(Color::WHITE.alpha(0.22))
        .press_scale(0.96)
        .hover_motion(motion::SNAP, motion::SNAP)
        .focusable(true);
    kit::focus_ring(el, t)
}

fn press<S: 'static>(el: El, on: &OnAction<S>, action: Action) -> El {
    let on = on.clone();
    el.on_press(move |s: &mut S, tx: &mut Tx| on(s, action, tx))
}

/// Play and the two numbered seek arrows, in the same order on desktop and TV.
pub fn transport_buttons<S: 'static>(t: &Theme, p: &Playback, on: &OnAction<S>) -> [El; 3] {
    let round = |glyph, label: &str, side, size| {
        if t.tv {
            kit::IconButton::new(glyph, label)
                .lg()
                .tonal(true)
                .on_art(true)
                .build(t)
        } else {
            sized(t, glyph, label, side, size, false)
        }
    };
    let skip = |glyph, seconds: u8, label: String| {
        let control = round(glyph, &label, SIDE, GLYPH_SEEK);
        control.child(
            el().absolute(0., 0.)
                .w_full()
                .h_full()
                .center()
                .inert()
                .a11y_hidden()
                .child(
                    text(seconds.to_string())
                        .font(font::seek_seconds(seconds, t.tv))
                        .color(t.on_ink),
                ),
        )
    };
    let (glyph, label) = if p.paused {
        (&icons::PLAY, tr("common.play"))
    } else {
        (&icons::PAUSE, tr("common.pause"))
    };
    [
        press(
            round(glyph, label, SIDE_LG, GLYPH_LG),
            on,
            Action::TogglePlay,
        )
        .key("play"),
        press(
            skip(
                &icons::SEEK_BACK,
                p.skip_back,
                trf!("player.back_seconds", seconds = p.skip_back),
            ),
            on,
            Action::SeekBy(-f64::from(p.skip_back)),
        )
        .key("back10"),
        press(
            skip(
                &icons::SEEK_FORWARD,
                p.skip_forward,
                trf!("player.forward_seconds", seconds = p.skip_forward),
            ),
            on,
            Action::SeekBy(f64::from(p.skip_forward)),
        )
        .key("fwd10"),
    ]
}

/// The desktop adds previous and next when there are episodes on either side.
pub fn transport<S: 'static>(t: &Theme, p: &Playback, on: &OnAction<S>) -> El {
    let mut el = row()
        .gap(2.0)
        .items_center()
        .children(transport_buttons(t, p, on));
    if p.has_previous {
        el = el.child(
            press(
                button(t, &icons::SKIP_BACK, tr("player.previous_episode"), false),
                on,
                Action::Previous,
            )
            .key("previous"),
        );
    }
    if p.has_next {
        el = el.child(
            press(
                button(t, &icons::SKIP_FORWARD, tr("player.next_episode"), false),
                on,
                Action::Next,
            )
            .key("next"),
        );
    }
    el
}

/// The elapsed time over the total, or over what is left. Pressing it switches. With a wall
/// clock and `ends` set, "Ends at 22:14" follows.
pub fn time_labels<S: 'static>(
    t: &Theme,
    p: &Playback,
    c: &Chrome,
    ends: bool,
    on: &OnAction<S>,
) -> El {
    let shown = c.shown(p);
    let rest = if c.remaining {
        format!(" / -{}", format_time(p.duration - shown))
    } else {
        format!(" / {}", format_time(p.duration))
    };
    let style = font::num(font::strong(font::LABEL_M));
    let label = if c.remaining {
        tr("player.show_total")
    } else {
        tr("player.show_remaining")
    };
    let times = row()
        .key("time")
        .h(SIDE)
        .px(6.0)
        .items_center()
        .role("button")
        .label(label)
        .a11y_value(format!("{}{}", format_time(shown), rest))
        .child(
            text(format_time(shown))
                .font(style)
                .color(t.on_ink)
                .a11y_hidden(),
        )
        .child(
            text(rest)
                .font(font::quiet(style))
                .color(t.on_ink_2)
                .a11y_hidden(),
        );
    let times = press(dress(t, times, false), on, Action::ToggleTimeMode);
    let mut el = row().gap(8.0).items_center().child(times);
    if ends && let Some(clock) = p.clock {
        let left = (p.duration - shown).max(0.0) / f64::from(p.speed.max(0.01));
        el = el.child(
            text(trf!("time.ends_at", time = clock_time(clock + left)))
                .key("ends")
                .font(font::num(font::quiet(font::LABEL_S)))
                .color(t.on_ink_2),
        );
    }
    el
}

/// The speaker and rail stay put. Only the thumb and contrast change on
/// hover or focus, so moving to mute never puts the rail under the pointer.
pub fn volume<S: 'static>(t: &Theme, p: &Playback, c: &Chrome, on: &OnAction<S>) -> El {
    let level = p.audible();
    let label = if p.muted {
        tr("player.unmute")
    } else {
        tr("common.mute")
    };
    let focus = on.clone();
    let mute = press(
        button(t, volume_icon(p.volume, p.muted), label, false),
        on,
        Action::ToggleMute,
    )
    .key("mute")
    .on_focus_change(move |s: &mut S, f: bool, tx: &mut Tx| focus(s, Action::VolumeFocus(f), tx));
    let hover = on.clone();
    row()
        .key("volume")
        .gap(2.0)
        .items_center()
        .on_hover_change(move |s: &mut S, inside: bool, tx: &mut Tx| {
            hover(s, Action::VolumeHover(inside), tx)
        })
        .child(mute)
        .child(slider(t, level, c.volume_active(), on))
}

fn slider<S: 'static>(t: &Theme, level: f32, active: bool, on: &OnAction<S>) -> El {
    const INSET: f32 = VOL_KNOB / 2.0;
    let x = level.clamp(0.0, 1.0) * VOL_W;
    let (on_drag, on_key, on_set, on_focus) = (on.clone(), on.clone(), on.clone(), on.clone());
    let at = |x: f32| ((x - INSET) / VOL_W).clamp(0.0, 1.0);
    let el = el()
        .key("volume-slider")
        .size(VOL_W + 2.0 * INSET, SIDE)
        .role("slider")
        .label(tr("common.volume"))
        .range_value(f64::from(level), 0.0, 1.0)
        .range_step(f64::from(VOL_STEP))
        .a11y_value(format!("{}%", (level * 100.0).round()))
        .focusable(true)
        .focus_ring_radius(radius::FULL)
        .on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            on_drag(s, Action::SetVolume(at(d.x)), tx);
            if d.phase == Phase::Move {
                tx.instant();
            }
        })
        .on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| {
            let to = match e.key {
                Key::Left | Key::Down => level - VOL_STEP,
                Key::Right | Key::Up => level + VOL_STEP,
                Key::Home => 0.0,
                Key::End => 1.0,
                _ => return false,
            };
            on_key(s, Action::SetVolume(to.clamp(0.0, 1.0)), tx);
            true
        })
        .on_set_value(move |s: &mut S, v: f64, tx: &mut Tx| {
            on_set(s, Action::SetVolume(v.clamp(0.0, 1.0) as f32), tx)
        })
        .on_focus_change(move |s: &mut S, f: bool, tx: &mut Tx| {
            on_focus(s, Action::VolumeFocus(f), tx)
        })
        .child(
            el().size(VOL_W, 4.0)
                .absolute(INSET, (SIDE - 4.0) / 2.0)
                .opacity(if active { 1. } else { 0.72 })
                .animated_changes()
                .opacity_motion(motion::SNAP)
                .radius(radius::FULL)
                .fill(t.on_ink.alpha(0.32))
                .a11y_hidden()
                .child(
                    el().size(x, 4.0)
                        .absolute(0.0, 0.0)
                        .radius(radius::FULL)
                        .fill(t.on_ink),
                ),
        )
        .child(
            el().size(VOL_KNOB, VOL_KNOB)
                .key("volume-thumb")
                .absolute(x, (SIDE - VOL_KNOB) / 2.0)
                .opacity(if active { 1. } else { 0. })
                .animated_changes()
                .opacity_motion(motion::SNAP)
                .radius(radius::FULL)
                .fill(t.on_ink)
                .a11y_hidden(),
        );
    kit::focus_ring(el, t)
}

/// The speed as the button writes it: `1×`, `1.5×`.
pub fn speed_label(speed: f32) -> String {
    let s = format!("{speed:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{}×", decimal(s))
}

fn panel_button<S: 'static>(
    t: &Theme,
    c: &Chrome,
    glyph: &'static Icon,
    label: &str,
    panel: Panel,
    on: &OnAction<S>,
) -> El {
    let open = c.open == Some(panel);
    press(button(t, glyph, label, open), on, Action::Open(Some(panel)))
        .expanded(open)
        .has_popup(rune::HasPopup::Menu)
}

/// Track and playback menus, followed by fullscreen.
pub fn cluster<S: 'static>(t: &Theme, p: &Playback, c: &Chrome, on: &OnAction<S>) -> El {
    let speed_open = c.open == Some(Panel::Speed);
    let speed = dress(
        t,
        row()
            .key("speed")
            .h(SIDE)
            .min_w(SIDE)
            .px(8.0)
            .center()
            .role("button")
            .label(tr("player.speed"))
            .a11y_value(speed_label(p.speed))
            .help(tr("player.speed"))
            .child(
                text(speed_label(p.speed))
                    .font(font::num(font::strong(font::LABEL_M)))
                    .color(t.on_ink)
                    .a11y_hidden(),
            ),
        speed_open,
    );
    let speed = press(speed, on, Action::Open(Some(Panel::Speed)))
        .expanded(speed_open)
        .has_popup(rune::HasPopup::Menu);
    let (full_icon, full_label) = if p.fullscreen {
        (&icons::EXIT_FULLSCREEN, tr("player.leave_fullscreen"))
    } else {
        (&icons::FULLSCREEN, tr("common.fullscreen"))
    };
    let mut el = row()
        .gap(2.0)
        .items_center()
        .child(
            panel_button(
                t,
                c,
                &icons::SUBTITLES,
                tr("common.subtitles"),
                Panel::Subtitles,
                on,
            )
            .key("subtitles"),
        )
        .child(panel_button(t, c, &icons::AUDIO, tr("common.audio"), Panel::Audio, on).key("audio"))
        .child(speed);
    if !p.chapters.is_empty() {
        el = el.child(
            panel_button(
                t,
                c,
                &icons::CHAPTERS,
                tr("player.chapters"),
                Panel::Chapters,
                on,
            )
            .key("chapters"),
        );
    }
    if p.plan.is_some() {
        el = el.child(
            panel_button(
                t,
                c,
                &icons::SETTINGS,
                tr("common.video_quality"),
                Panel::Quality,
                on,
            )
            .key("quality"),
        );
    } else {
        el = el.child(
            press(
                button(t, &icons::PIP, tr("player.picture_in_picture"), false),
                on,
                Action::PictureInPicture,
            )
            .key("pip"),
        );
    }
    el.child(
        press(
            button(t, full_icon, full_label, false),
            on,
            Action::Fullscreen,
        )
        .key("fullscreen"),
    )
}

/// The cluster folded into one button, for a narrow window. It opens [`Panel::More`].
pub fn more_button<S: 'static>(t: &Theme, c: &Chrome, on: &OnAction<S>) -> El {
    panel_button(t, c, &icons::MORE, tr("player.more"), Panel::More, on).key("more")
}
