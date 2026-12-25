//! How a request stands, the same on a card, in a list and on a title's page: a colour with a
//! sign, and four steps from asked for to in the library.

use rune::{Color, El, Icon, col, el, icon, row, text};

use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{font, icons};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Someone has to approve it.
    Waiting,
    /// It is queued or downloading.
    Moving,
    /// It is in the library.
    Done,
    /// It was declined or went wrong.
    Trouble,
    /// There is nothing to report.
    Quiet,
}

impl Tone {
    pub fn color(self, t: &Theme) -> Color {
        match self {
            Tone::Waiting => t.warn,
            Tone::Moving => t.info,
            Tone::Done => t.ok,
            Tone::Trouble => t.danger,
            Tone::Quiet => t.fg_4,
        }
    }

    /// The sign says the same as the colour, for whoever cannot tell the colours apart.
    fn glyph(self) -> &'static Icon {
        match self {
            Tone::Waiting => &icons::CLOCK,
            Tone::Moving => &icons::DOWNLOAD,
            Tone::Done => &icons::CHECK,
            Tone::Trouble => &icons::ALERT,
            Tone::Quiet => &icons::MINIMIZE,
        }
    }
}

/// The sign on a round ground, `side` points across, for the corner of a poster.
pub fn disc(t: &Theme, tone: Tone, side: f32) -> El {
    // The colours are pale in a dark theme and deep in a light one.
    let ink = if t.dark { t.ink } else { t.on_ink };
    row()
        .size(side, side)
        .center()
        .radius(radius::FULL)
        .fill(tone.color(t))
        .child(icon(tone.glyph(), (side * 0.66).round()).color(ink))
        .a11y_hidden()
}

/// A dot in the colour and the words beside it.
pub fn status(t: &Theme, tone: Tone, words: &str, style: rune::TextStyle, ink: Color) -> El {
    row()
        .gap(space::S2)
        .items_center()
        .min_w(0.)
        .child(
            el().size(8., 8.)
                .radius(radius::FULL)
                .fill(tone.color(t))
                .a11y_hidden(),
        )
        .child(
            text(words.to_owned())
                .font(style)
                .color(ink)
                .truncate()
                .shrink(),
        )
}

/// The four steps as a bar in four parts, `width` across. `share` fills the part that is under
/// way when it is known how far it has got.
pub fn track(
    t: &Theme,
    tone: Tone,
    done: u8,
    current: Option<u8>,
    share: Option<f32>,
    width: f32,
) -> El {
    const GAP: f32 = 3.;
    let part = ((width - 3. * GAP) / 4.).floor();
    let color = tone.color(t);
    row().gap(GAP).a11y_hidden().children((0..4u8).map(|i| {
        let filled = if i < done {
            1.
        } else if Some(i) == current {
            share.unwrap_or(0.5).clamp(0.08, 1.)
        } else {
            0.
        };
        let mut slot = el()
            .size(part, 4.)
            .radius(radius::FULL)
            .fill(t.line_2)
            .clip_rounded(radius::FULL);
        if filled > 0. {
            slot = slot.child(
                el().size((part * filled).round(), 4.)
                    .radius(radius::FULL)
                    .fill(color),
            );
        }
        slot
    }))
}

/// One of the four steps on a title's page.
pub struct Step<'a> {
    pub name: &'a str,
    /// When it happened, or how far it has got.
    pub note: Option<String>,
}

/// The steps with their names, from left to right across `width`.
pub fn steps(
    t: &Theme,
    tone: Tone,
    done: u8,
    current: Option<u8>,
    share: Option<f32>,
    steps: [Step; 4],
    width: f32,
) -> El {
    const GAP: f32 = 6.;
    let part = ((width - 3. * GAP) / 4.).floor();
    let color = tone.color(t);
    row()
        .gap(GAP)
        .items_start()
        .role("list")
        .children(steps.into_iter().zip(0..4u8).map(|(step, i)| {
            let reached = i < done;
            let now = Some(i) == current;
            let filled = if reached {
                1.
            } else if now {
                share.unwrap_or(0.5).clamp(0.04, 1.)
            } else {
                0.
            };
            let mut bar = el()
                .size(part, 4.)
                .radius(radius::FULL)
                .fill(t.line_2)
                .clip_rounded(radius::FULL);
            if filled > 0. {
                bar = bar.child(
                    el().size((part * filled).round(), 4.)
                        .radius(radius::FULL)
                        .fill(color),
                );
            }
            let ink = if reached || now { t.fg } else { t.fg_3 };
            let mut item = col()
                .w(part)
                .gap(2.)
                .role("listitem")
                .child(bar.mb(space::S1).a11y_hidden())
                .child(
                    text(step.name.to_owned())
                        .font(if now { font::STRONG } else { font::BODY })
                        .color(ink)
                        .wrap()
                        .max_lines(2),
                );
            if let Some(note) = step.note {
                item = item.child(
                    text(note)
                        .font(font::num(font::SMALL))
                        .color(t.fg_3)
                        .wrap()
                        .max_lines(2),
                );
            }
            item
        }))
}
