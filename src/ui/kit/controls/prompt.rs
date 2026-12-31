//! The buttons on a remote and gamepad. The surrounding TV line owns focus and speech.

use rune::{El, Icon, icon, row, text};

use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::{font, kit::tv};

#[derive(Clone, Copy)]
pub enum Prompt {
    Ring,
    Ok,
    Back,
    Menu,
    Media,
    PadAndStick,
    Face(&'static str),
    Bumpers,
    Start,
    View,
    Left,
    Right,
    UpDown,
}

impl Prompt {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ring => tr("remote.arrows"),
            Self::Ok => "OK",
            Self::Back => tr("common.back"),
            Self::Menu => tr("remote.menu"),
            Self::Media => tr("remote.media"),
            Self::PadAndStick => tr("remote.stick"),
            Self::Face(letter) => letter,
            Self::Bumpers => "LB, RB",
            Self::Start => "Start",
            Self::View => "View",
            Self::Left => tr("remote.left"),
            Self::Right => tr("remote.right"),
            Self::UpDown => tr("remote.vertical"),
        }
    }

    pub fn build(self, t: &Theme) -> El {
        let pair = || row().gap(space::S3).items_center();
        let letter = |s| text(s).font(font::strong(font::LABEL_XL));
        match self {
            Self::Ring => directions(t, &RING, self),
            Self::Ok => round(t, text("OK").font(font::STRONG), size::CONTROL),
            Self::Back => round(t, icon(&BACK, space::S5), size::CONTROL),
            Self::Menu | Self::Start => round(t, icon(&MENU, space::S5), size::CONTROL),
            Self::Media => row().gap(space::S1).children(
                [&REWIND, &PLAY_PAUSE, &FORWARD]
                    .map(|symbol| round(t, icon(symbol, space::S5), size::CONTROL_SM)),
            ),
            Self::PadAndStick => pair().child(directions(t, &PAD, self)).child(tv::ink(
                icon(&STICK, size::CONTROL_LG),
                t,
                t.fg,
            )),
            Self::Face(key) => round(t, letter(key), size::CONTROL),
            Self::Bumpers => row()
                .gap(space::S1)
                .children([(&LB, "LB"), (&RB, "RB")].map(|(shape, key)| {
                    row()
                        .size(size::CONTROL_XL, size::CONTROL_XL)
                        .center()
                        .child(tv::ink(
                            icon(shape, size::CONTROL_XL).absolute(0., 0.),
                            t,
                            t.fg,
                        ))
                        .child(text(key).font(font::STRONG).color(t.bg).group_color(t.fg))
                })),
            Self::View => round(t, icon(&VIEW, space::S5), size::CONTROL),
            Self::Left | Self::Right | Self::UpDown => pair()
                .child(directions(t, &RING, self))
                .child(directions(t, &PAD, self)),
        }
    }
}

fn round(t: &Theme, mark: El, diameter: f32) -> El {
    row()
        .size(diameter, diameter)
        .radius(radius::FULL)
        .fill(t.fg)
        .group_fill(t.bg)
        .center()
        .child(mark.color(t.bg).group_color(t.fg))
}

/// Both shapes start with the up button. Keep the other arms visible for orientation.
fn directions(t: &Theme, arm: &'static Icon, prompt: Prompt) -> El {
    let side = size::CONTROL_LG;
    row().size(side, side).children((0..4).map(|turn| {
        let active = match prompt {
            Prompt::Left => turn == 3,
            Prompt::Right => turn == 1,
            Prompt::UpDown => turn == 0 || turn == 2,
            _ => true,
        };
        let alpha = if active { 1. } else { 0.3 };
        icon(arm, side)
            .absolute(0., 0.)
            .rotate(turn as f32 * std::f32::consts::FRAC_PI_2)
            .color(t.fg.alpha(alpha))
            .group_color(t.bg.alpha(alpha))
    }))
}

static RING: Icon = Icon {
    name: "remote-ring-arm",
    view: 40.,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M7.3 5.9a19 19 0 0 1 25.4 0l-7.1 7.1a9 9 0 0 0-11.2 0ZM20 3.8 16 8.5h8Z"/>"#,
};
static PAD: Icon = Icon {
    name: "dpad-arm",
    view: 40.,
    body: r#"<path fill="currentColor" fill-rule="evenodd" d="M14 3q0-2 2-2h8q2 0 2 2v10l-6 5.5-6-5.5ZM20 4l-4 5h8Z"/>"#,
};
static STICK: Icon = Icon {
    name: "left-stick",
    view: 40.,
    body: r#"<g fill="currentColor" fill-rule="evenodd"><path d="M20 6a14 14 0 1 0 0 28 14 14 0 1 0 0-28ZM16 13h3.5v11H25v3h-9Z"/><path d="M20 0l-4 4h8ZM20 40l-4-4h8ZM0 20l4-4v8ZM40 20l-4-4v8Z"/></g>"#,
};
static LB: Icon = Icon {
    name: "left-bumper",
    view: 48.,
    body: r#"<path fill="currentColor" d="M2 32Q2 11 22 11h20q4 0 4 4v18q0 4-4 4H6q-4 0-4-5Z"/>"#,
};
static RB: Icon = Icon {
    name: "right-bumper",
    view: 48.,
    body: r#"<path fill="currentColor" d="M46 32Q46 11 26 11H6q-4 0-4 4v18q0 4 4 4h36q4 0 4-5Z"/>"#,
};
static MENU: Icon = Icon {
    name: "button-menu",
    view: 24.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" d="M5 7h14M5 12h14M5 17h14"/>"#,
};
static BACK: Icon = Icon {
    name: "button-back",
    view: 24.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round" d="M9 4 4 9l5 5M5 9h10a5 5 0 0 1 0 10h-4"/>"#,
};
static VIEW: Icon = Icon {
    name: "button-view",
    view: 24.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="2" d="M9 10h11v9H9ZM6 14H4V5h11v2"/>"#,
};
static REWIND: Icon = Icon {
    name: "button-rewind",
    view: 24.,
    body: r#"<path fill="currentColor" d="m3 12 8-6v12Zm8 0 8-6v12Z"/>"#,
};
static PLAY_PAUSE: Icon = Icon {
    name: "button-play-pause",
    view: 24.,
    body: r#"<path fill="currentColor" d="M5 6v12l7-6Zm8 0h2.5v12H13Zm4.5 0H20v12h-2.5Z"/>"#,
};
static FORWARD: Icon = Icon {
    name: "button-forward",
    view: 24.,
    body: r#"<path fill="currentColor" d="m21 12-8-6v12Zm-8 0-8-6v12Z"/>"#,
};
