//! What lies on the picture: the title and the time above, the seek bar over one row of buttons
//! below, and what the player offers to press by itself.

use rune::{Color, El, Key, KeyEvent, Transition, Tx, col, el, row, spacer, text};

use super::{Offer, commit, decline, scrub};
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::model::{Item, ItemText};
use crate::theme::{
    Theme, VIDEO_BLACK,
    tok::{motion, radius, size, space},
};
use crate::ui::kit::player::{
    Action, Chrome, MarkerKind, Panel, Playback, clock_time, format_time, spoken_time, track,
};
use crate::ui::kit::{self, Button, IconButton};
use crate::ui::screens::watch::{Screen, act};
use crate::ui::{font, icons};

/// How far everything stays from the edges of the screen.
const MARGIN: f32 = space::S7;
const ROW: f32 = size::CONTROL_XL;
/// The seek bar's box. The track sits in its middle.
const BAR: f32 = 28.;
const TRACK: f32 = 6.;
const THUMB: f32 = 16.;
/// The track and the marker while they have focus.
const TRACK_LIT: f32 = 10.;
const THUMB_LIT: f32 = 26.;
/// The times at both ends of the bar. Their digits change, the bar's place must not.
const TIME: f32 = 88.;
/// The picture above a moved marker.
const PREVIEW: (f32, f32) = (256., 144.);

/// What the controls take up at the bottom of the screen, and the seek bar by itself.
pub(super) const CONTROLS_H: f32 = space::S6 + ROW + space::S4 + BAR + space::S3;
pub(super) const GLANCE_H: f32 = space::S6 + BAR + space::S3;

fn press(el: El, action: Action) -> El {
    el.on_press(move |s: &mut State, tx: &mut Tx| act(s, action, tx))
}

fn fade(el: El) -> El {
    el.animated_changes()
        .transition(Transition::opacity())
        .transition_motion(motion::SETTLE, motion::SETTLE)
}

/// Darkens the picture behind the controls, from an edge of the screen inwards.
fn shade(w: f32, h: f32, top: bool) -> El {
    let dark = |a: f32| VIDEO_BLACK.alpha(a);
    el().size(w, h)
        .linear_gradient(
            if top { std::f32::consts::PI } else { 0. },
            [
                (0., dark(0.86)),
                (0.45, dark(0.6)),
                (0.75, dark(0.2)),
                (1., dark(0.)),
            ],
        )
        .a11y_hidden()
}

pub(super) fn controls(s: &State, t: &Theme, p: &Playback, screen: &Screen, w: f32, h: f32) -> El {
    let inner = w - 2. * MARGIN;
    let row_y = h - space::S6 - ROW;
    let party = &s.screens.party;
    let mut root = el()
        .key("controls")
        .size(w, h)
        .absolute(0., 0.)
        .child(shade(w, 200., true).absolute(0., 0.))
        .child(shade(w, 240., false).absolute(0., h - 240.))
        .child(head(t, p, &screen.chrome, inner).absolute(MARGIN, space::S6))
        .child(
            timeline(t, p, &screen.chrome, inner, Some(screen))
                .absolute(MARGIN, row_y - space::S4 - BAR),
        )
        .child(buttons(t, p, inner).absolute(MARGIN, row_y));
    if party.active {
        // Says what the room is waiting for. It opens from More.
        root = root.child(
            crate::ui::screens::party::player_button(s, t)
                .inert()
                .absolute(MARGIN, space::S6 + 84.),
        );
    }
    fade(root)
}

/// The seek bar without the controls, for a skip.
pub(super) fn glance(t: &Theme, p: &Playback, c: &Chrome, w: f32, h: f32) -> El {
    fade(
        el().key("glance")
            .size(w, h)
            .absolute(0., 0.)
            .inert()
            .child(shade(w, 160., false).absolute(0., h - 160.))
            .child(timeline(t, p, c, w - 2. * MARGIN, None).absolute(MARGIN, h - space::S6 - BAR)),
    )
}

/// The title over the episode, and the time of day over when the video ends.
fn head(t: &Theme, p: &Playback, c: &Chrome, w: f32) -> El {
    let mut title = col().grow(1.).shrink().min_w(0.).gap(space::S1).child(
        text(p.title.clone())
            .font(font::PANE)
            .color(t.on_ink)
            .truncate(),
    );
    if !p.episode.is_empty() {
        title = title.child(
            text(p.episode.clone())
                .font(font::HEAD_M)
                .color(t.on_ink_2)
                .truncate(),
        );
    }
    let mut head = row().w(w).gap(space::S6).items_start().child(title);
    if let Some(now) = p.clock {
        let left = (p.duration - c.shown(p)).max(0.) / f64::from(p.speed.max(0.01));
        head = head.child(
            col()
                .items_end()
                .gap(space::S1)
                .child(
                    text(clock_time(now))
                        .font(font::num(font::PANE))
                        .color(t.on_ink),
                )
                .child(
                    text(trf!("time.ends_at", time = clock_time(now + left)))
                        .key("ends")
                        .font(font::num(font::BODY_L))
                        .color(t.on_ink_2),
                ),
        );
    }
    head
}

/// The seek bar between the time and what is left. `screen` makes it a control.
fn timeline(t: &Theme, p: &Playback, c: &Chrome, w: f32, screen: Option<&Screen>) -> El {
    let shown = c.shown(p);
    let time = |words: String| {
        text(words)
            .font(font::num(font::HEAD_M))
            .color(t.on_ink)
            .a11y_hidden()
    };
    row()
        .size(w, BAR)
        .items_center()
        .child(
            row()
                .w(TIME)
                .child(time(format_time(shown)).key("seek-time")),
        )
        .child(bar(t, p, c, w - 2. * TIME, screen))
        .child(
            row()
                .w(TIME)
                .justify_end()
                .child(time(format!("-{}", format_time(p.duration - shown)))),
        )
}

fn bar(t: &Theme, p: &Playback, c: &Chrome, w: f32, screen: Option<&Screen>) -> El {
    let shown = c.shown(p);
    let lit = screen.is_some_and(|s| s.remote.on_bar);
    let (line, thumb) = if lit {
        (TRACK_LIT, THUMB_LIT)
    } else {
        (TRACK, THUMB)
    };
    let x = if p.duration > 0. {
        (shown / p.duration).clamp(0., 1.) as f32 * w
    } else {
        0.
    };
    let bar = el()
        .size(w, BAR)
        .child(track(t, p, shown, w, line).absolute(0., (BAR - line) / 2.))
        .child(
            el().size(thumb, thumb)
                .absolute(x - thumb / 2., (BAR - thumb) / 2.)
                .radius(radius::FULL)
                .fill(t.on_ink)
                .shadow(1., 4., Color::BLACK.alpha(0.5))
                .a11y_hidden(),
        );
    let Some(screen) = screen else {
        return bar;
    };
    // Down goes back to the button the remote came from.
    let button = screen.remote.button.unwrap_or("play");
    let bar = kit::focus_ring(
        bar.key("seek")
            .role("slider")
            .label(tr("player.seek"))
            .range_value(shown, 0., p.duration.max(1e-6))
            .a11y_value(trf!(
                "player.position",
                position = spoken_time(shown),
                total = spoken_time(p.duration),
            ))
            .focusable(true)
            .focus_ring_radius(radius::FULL)
            .on_key(move |s: &mut State, key: &KeyEvent, tx: &mut Tx| {
                match key.key {
                    Key::Left => scrub(s, false, tx),
                    Key::Right => scrub(s, true, tx),
                    Key::Down => tx.focus(button, true),
                    _ => return false,
                }
                true
            })
            .on_press(commit)
            .on_focus_change(|s: &mut State, on: bool, _: &mut Tx| {
                s.screens.watch.remote.on_bar = on;
                if !on {
                    super::cancel(s);
                }
            }),
        t,
    );
    match c.scrub {
        Some(at) => bar.child(preview(t, p, at, x, w)),
        None => bar,
    }
}

/// The picture at the marker over its time, and the chapter it is in.
fn preview(t: &Theme, p: &Playback, at: f64, x: f32, w: f32) -> El {
    const PAD: f32 = 6.;
    const ROOM: f32 = PREVIEW.1 + 96.;
    let width = if p.preview.is_some() {
        PREVIEW.0 + 2. * PAD
    } else {
        160.
    };
    let mut card = col()
        .w(width)
        .padding(PAD)
        .gap(space::S1)
        .items_center()
        .radius(radius::R3)
        .fill(t.scrim);
    if let Some(picture) = &p.preview {
        card = card.child(
            picture
                .el(t, PREVIEW.0, PREVIEW.1)
                .radius(radius::R2)
                .clip_rounded(radius::R2),
        );
    }
    card = card.child(
        text(format_time(at))
            .key("seek-preview")
            .font(font::num(font::HEAD_L))
            .color(t.on_ink)
            .py(space::S1),
    );
    if let Some(chapter) = p.chapter_at(at) {
        card = card.child(
            text(p.chapters[chapter].title.clone())
                .font(font::BODY_L)
                .color(t.on_ink_2)
                .truncate()
                .max_w_full(),
        );
    }
    col()
        .size(width, ROOM)
        .justify_end()
        .absolute(
            (x - width / 2.).clamp(0., (w - width).max(0.)).round(),
            -(ROOM + space::S3),
        )
        .inert()
        .a11y_hidden()
        .child(kit::pop_shadow(card, t))
}

/// The one row of buttons. A word stands where the icon alone would leave doubt.
fn buttons(t: &Theme, p: &Playback, w: f32) -> El {
    let round = |icon, label: &str, key: &str, action| {
        press(
            IconButton::new(icon, label)
                .lg()
                .tonal(true)
                .on_art(true)
                .build(t)
                .key(key.to_owned()),
            action,
        )
    };
    let worded = |icon, label: &str, key: &str, action| {
        press(
            Button::new(label)
                .lg()
                .icon(icon)
                .on_art(true)
                .build(t)
                .px(space::S4)
                .key(key.to_owned()),
            action,
        )
    };
    let sheet = |icon, label: &str, key: &str, panel| {
        worded(icon, label, key, Action::Open(Some(panel))).has_popup(rune::HasPopup::Menu)
    };
    let (glyph, label) = if p.paused {
        (&icons::PLAY, tr("common.play"))
    } else {
        (&icons::PAUSE, tr("common.pause"))
    };
    let ten = |seconds, ten, other| if seconds == 10 { ten } else { other };
    let mut row = row()
        .key("controls-row")
        .w(w)
        .gap(space::S3)
        .items_center()
        .focus_group()
        .focus_group_axis(rune::FocusGroupAxis::Horizontal)
        .focus_group_wrap(false)
        .child(round(glyph, label, "play", Action::TogglePlay))
        .child(round(
            ten(p.skip_back, &icons::BACK10, &icons::REWIND),
            &trf!("player.back_seconds", seconds = p.skip_back),
            "back10",
            Action::SeekBy(-f64::from(p.skip_back)),
        ))
        .child(round(
            ten(p.skip_forward, &icons::FWD10, &icons::FORWARD),
            &trf!("player.forward_seconds", seconds = p.skip_forward),
            "fwd10",
            Action::SeekBy(f64::from(p.skip_forward)),
        ));
    if p.has_next {
        row = row.child(worded(
            &icons::SKIP_FORWARD,
            tr("player.next_episode"),
            "next",
            Action::Next,
        ));
    }
    row = row.child(spacer()).child(sheet(
        &icons::SUBTITLES,
        tr("common.subtitles"),
        "subtitles",
        Panel::Subtitles,
    ));
    if !p.audio.is_empty() {
        row = row.child(sheet(
            &icons::AUDIO,
            tr("common.audio"),
            "audio",
            Panel::Audio,
        ));
    }
    if p.plan.is_some() {
        row = row.child(sheet(
            &icons::SETTINGS,
            tr("player.quality"),
            "quality",
            Panel::Quality,
        ));
    }
    row.child(sheet(&icons::MORE, tr("common.more"), "more", Panel::More))
}

/// "Skip intro", "Skip credits" or the next episode, at the lower right of the bare picture or
/// over the controls.
#[allow(clippy::too_many_arguments)]
pub(super) fn offer(
    s: &State,
    t: &Theme,
    item: &Item,
    p: &Playback,
    offer: Offer,
    controls: bool,
    w: f32,
    h: f32,
) -> Option<El> {
    let content = match offer {
        Offer::Skip(kind) => press(
            Button::new(match kind {
                MarkerKind::Intro => tr("player.skip_intro"),
                MarkerKind::Credits => tr("player.skip_credits"),
            })
            .lg()
            .primary()
            .trailing(&icons::SKIP_FORWARD)
            .on_art(true)
            .build(t)
            .key("skip"),
            Action::SkipMarker(kind),
        ),
        Offer::Next => up_next(s, t, item, p)?,
    };
    let bottom = if controls {
        CONTROLS_H + space::S4
    } else {
        MARGIN
    };
    Some(fade(
        col()
            .key("offer")
            .size(w, h - bottom)
            .absolute(0., 0.)
            .pr(MARGIN)
            .justify_end()
            .items_end()
            // Beside the button there is only the picture. The arrows still skip there, but not
            // from between the controls.
            .on_key(move |_: &mut State, key: &KeyEvent, _: &mut Tx| {
                controls && matches!(key.key, Key::Left | Key::Right)
            })
            .child(content),
    ))
}

/// The episode that follows, with the time until it starts by itself.
fn up_next(s: &State, t: &Theme, item: &Item, p: &Playback) -> Option<El> {
    let next = s.catalog.item(&super::next_episode(s, item)?)?;
    let still = s.still(next.still.as_ref().unwrap_or(&next.backdrop));
    let mut words = col().grow(1.).shrink().min_w(0.).gap(space::S1).child(
        text(tr("player.next_episode"))
            .font(font::STRONG)
            .color(t.on_ink_2),
    );
    words = words.child(
        text(next.player_subtitle().unwrap_or_else(|| next.title.clone()))
            .font(font::SETTING)
            .color(t.on_ink)
            .wrap()
            .max_lines(2),
    );
    if s.connection.playback.next_episode {
        let left = (p.duration - p.position).max(0.) / f64::from(p.speed.max(0.01));
        words = words.child(
            text(trf!("player.starts_in", time = format_time(left.ceil())))
                .key("up-next-countdown")
                .font(font::num(font::BODY_L))
                .color(t.on_ink_2),
        );
    }
    let buttons = row()
        .gap(space::S3)
        .focus_group()
        .focus_group_axis(rune::FocusGroupAxis::Horizontal)
        .focus_group_wrap(false)
        .child(
            Button::new(tr("player.play_now"))
                .lg()
                .primary()
                .icon(&icons::PLAY)
                .on_art(true)
                .build(t)
                .key("up-next-play")
                .on_press(|s: &mut State, tx: &mut Tx| act(s, Action::Next, tx)),
        )
        .child(
            Button::new(tr("player.stay"))
                .lg()
                .on_art(true)
                .build(t)
                .key("up-next-stay")
                .on_press(|s: &mut State, tx: &mut Tx| decline(s, Offer::Next, tx)),
        );
    Some(kit::pop_shadow(
        col()
            .key("up-next")
            .w(440.)
            .padding(space::S4)
            .gap(space::S4)
            .radius(radius::R4)
            .fill(t.surface_1)
            .border(1., t.line_2)
            .child(
                row()
                    .w_full()
                    .gap(space::S4)
                    .items_center()
                    .child(
                        still
                            .el(t, 160., 90.)
                            .radius(radius::R2)
                            .clip_rounded(radius::R2),
                    )
                    .child(words),
            )
            .child(buttons),
        t,
    ))
}
