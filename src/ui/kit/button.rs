//! Buttons. Round, because you press them.

use rune::{Color, El, Icon, col, icon, row, text};

use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{font, icons, kit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A raised neutral button.
    Tonal,
    /// The one action a page is about. At most one in view.
    Primary,
    /// An outline. Sits next to a primary button.
    Ghost,
    /// Text only until hovered. Toolbars and rows.
    Quiet,
    /// An outlined destructive action. Give it an icon: with a red accent, colour alone does
    /// not tell it from a primary button.
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    Lg,
    Xl,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Sm => size::CONTROL_SM,
            Size::Md => size::CONTROL,
            Size::Lg => size::CONTROL_LG,
            Size::Xl => size::CONTROL_XL,
        }
    }
}

/// What a button's colours are, at rest and under the pointer.
struct Look {
    fill: Color,
    hover: Color,
    pressed: Color,
    ink: Color,
    hover_ink: Color,
    outline: Option<Color>,
}

fn look(t: &Theme, kind: Kind, on_art: bool, disabled: bool) -> Look {
    let clear = Color::TRANSPARENT;
    if disabled {
        return Look {
            fill: t.surface_1,
            hover: t.surface_1,
            pressed: t.surface_1,
            ink: t.fg_4,
            hover_ink: t.fg_4,
            outline: None,
        };
    }
    if on_art {
        // Over artwork a button is a pane of light, whatever the theme.
        let pane = |a: f32| Color::WHITE.alpha(a);
        return match kind {
            Kind::Primary => Look {
                fill: t.on_ink,
                hover: Color::WHITE,
                pressed: t.on_ink_2,
                ink: t.ink,
                hover_ink: t.ink,
                outline: None,
            },
            _ => Look {
                fill: pane(0.14),
                hover: pane(0.22),
                pressed: pane(0.10),
                ink: t.on_ink,
                hover_ink: t.on_ink,
                outline: None,
            },
        };
    }
    match kind {
        Kind::Tonal => Look {
            fill: t.surface_2,
            hover: t.surface_3,
            pressed: t.surface_3,
            ink: t.fg,
            hover_ink: t.fg,
            // A white button on a pale window needs a hairline to hold its edge.
            outline: (!t.dark).then_some(t.line_2),
        },
        Kind::Primary => Look {
            fill: t.accent,
            hover: t.accent_hi,
            pressed: t.accent_lo,
            ink: t.on_accent,
            hover_ink: t.on_accent,
            outline: None,
        },
        Kind::Ghost => Look {
            fill: clear,
            hover: t.line,
            pressed: t.line_2,
            ink: t.fg,
            hover_ink: t.fg,
            outline: Some(t.line_2),
        },
        Kind::Quiet => Look {
            fill: clear,
            hover: t.line,
            pressed: t.line_2,
            ink: t.fg_2,
            hover_ink: t.fg,
            outline: None,
        },
        Kind::Danger => Look {
            fill: clear,
            hover: t.danger.alpha(0.12),
            pressed: t.danger.alpha(0.2),
            ink: t.danger,
            hover_ink: t.danger,
            outline: Some(t.danger.alpha(0.45)),
        },
    }
}

/// Dresses a press target: fill, hover, press, outline, focus ring, motion.
fn dress(el: El, t: &Theme, look: &Look, disabled: bool) -> El {
    let mut el = el.radius(radius::FULL).fill(look.fill).disabled(disabled);
    if let Some(outline) = look.outline {
        el = el.border(1.0, outline);
    }
    if disabled {
        return el;
    }
    let el = el
        .hover_group()
        .hover_fill(look.hover)
        .press_fill(look.pressed)
        .press_scale(0.98)
        .hover_motion(motion::SNAP, motion::SNAP)
        .focusable(true);
    kit::focus_ring(el, t)
}

/// A labelled button. Attach `.on_press(..)` to what `build` returns.
#[must_use]
pub struct Button<'a> {
    label: &'a str,
    icon: Option<&'static Icon>,
    trailing: Option<&'static Icon>,
    kind: Kind,
    size: Size,
    on_art: bool,
    disabled: bool,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str) -> Self {
        Button {
            label,
            icon: None,
            trailing: None,
            kind: Kind::Tonal,
            size: Size::Md,
            on_art: false,
            disabled: false,
        }
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub fn primary(self) -> Self {
        self.kind(Kind::Primary)
    }

    pub fn ghost(self) -> Self {
        self.kind(Kind::Ghost)
    }

    pub fn quiet(self) -> Self {
        self.kind(Kind::Quiet)
    }

    pub fn danger(self) -> Self {
        self.kind(Kind::Danger)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(Size::Sm)
    }

    pub fn lg(self) -> Self {
        self.size(Size::Lg)
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// An icon after the label, such as a chevron.
    pub fn trailing(mut self, icon: &'static Icon) -> Self {
        self.trailing = Some(icon);
        self
    }

    /// The button sits on a picture and takes the fixed night colours.
    pub fn on_art(mut self, on_art: bool) -> Self {
        self.on_art = on_art;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let look = look(t, self.kind, self.on_art, self.disabled);
        let (pad, gap, type_size, glyph) = match self.size {
            Size::Sm => (space::S3, 6.0, 13.0, 14.0),
            Size::Md => (14.0, space::S2, 14.0, 16.0),
            Size::Lg => (20.0, space::S2, 16.0, 20.0),
            Size::Xl => (space::S5, space::S2, 18., 22.),
        };
        let style = rune::TextStyle {
            size: type_size,
            line_height: type_size,
            tracking: type_size * 0.005,
            ..font::STRONG
        };
        let glyph = |i: &'static Icon| {
            icon(i, glyph)
                .color(look.ink)
                .group_color(look.hover_ink)
                .a11y_hidden()
        };
        let mut el = row()
            .h(self.size.height())
            .px(pad)
            .gap(gap)
            .center()
            .role("button")
            .label(self.label);
        if let Some(i) = self.icon {
            el = el.child(glyph(i));
        }
        el = el.child(
            text(self.label)
                .font(style)
                .color(look.ink)
                .group_color(look.hover_ink)
                .a11y_hidden(),
        );
        if let Some(i) = self.trailing {
            el = el.child(glyph(i));
        }
        if self.on_art && !self.disabled && self.kind != Kind::Primary {
            el = el.backdrop_blur(12.0);
        }
        dress(el, t, &look, self.disabled)
    }
}

/// A round button that is only an icon. `label` is what a screen reader and the tooltip say.
#[must_use]
pub struct IconButton<'a> {
    icon: &'static Icon,
    label: &'a str,
    size: Size,
    tonal: bool,
    on: bool,
    on_art: bool,
    disabled: bool,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: &'static Icon, label: &'a str) -> Self {
        IconButton {
            icon,
            label,
            size: Size::Md,
            tonal: false,
            on: false,
            on_art: false,
            disabled: false,
        }
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(Size::Sm)
    }

    pub fn lg(self) -> Self {
        self.size(Size::Lg)
    }

    /// A filled circle instead of a clear one.
    pub fn tonal(mut self, tonal: bool) -> Self {
        self.tonal = tonal;
        self
    }

    /// The thing the button toggles is on. The icon takes the accent.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn on_art(mut self, on_art: bool) -> Self {
        self.on_art = on_art;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let kind = if self.tonal { Kind::Tonal } else { Kind::Quiet };
        let mut look = look(t, kind, self.on_art && self.tonal, self.disabled);
        if self.on_art && !self.tonal && !self.disabled {
            look = Look {
                fill: Color::TRANSPARENT,
                hover: Color::WHITE.alpha(0.14),
                pressed: Color::WHITE.alpha(0.22),
                ink: t.on_ink_2,
                hover_ink: t.on_ink,
                outline: None,
            };
        }
        if self.on && !self.disabled {
            let ink = if self.on_art { t.on_ink } else { t.accent_text };
            look.ink = ink;
            look.hover_ink = ink;
        }
        let side = self.size.height();
        let glyph = match self.size {
            Size::Xl => 24.,
            Size::Lg => 22.,
            Size::Md => 18.,
            Size::Sm => 16.,
        };
        let el = row()
            .size(side, side)
            .center()
            .role("button")
            .label(self.label)
            .help(self.label)
            .child(
                icon(self.icon, glyph)
                    .color(look.ink)
                    .group_color(look.hover_ink)
                    .a11y_hidden(),
            );
        dress(el, t, &look, self.disabled)
    }
}

#[cfg(any(debug_assertions, test))]
pub fn gallery(t: &Theme) -> El {
    let kinds = [
        ("Tonal", Kind::Tonal),
        ("Primary", Kind::Primary),
        ("Ghost", Kind::Ghost),
        ("Quiet", Kind::Quiet),
        ("Danger", Kind::Danger),
    ];
    let by_kind = kit::samples(kinds.map(|(name, kind)| {
        Button::new(name)
            .kind(kind)
            .build(t)
            .key(format!("btn-{}", name.to_lowercase()))
    }));
    let sizes = kit::samples([
        Button::new("Play")
            .primary()
            .lg()
            .icon(&icons::PLAY)
            .build(t)
            .key("btn-play"),
        Button::new("Play").primary().icon(&icons::PLAY).build(t),
        Button::new("Play")
            .primary()
            .sm()
            .icon(&icons::PLAY)
            .build(t),
        Button::new("More").trailing(&icons::CHEVRON_DOWN).build(t),
        Button::new("Remove from server")
            .danger()
            .icon(&icons::X)
            .build(t),
        Button::new("Not available")
            .disabled(true)
            .build(t)
            .key("btn-disabled"),
    ]);
    let icon_buttons = kit::samples([
        IconButton::new(&icons::BELL, "Notifications")
            .build(t)
            .key("iconbtn-bell"),
        IconButton::new(&icons::HEART, "Favourite")
            .on(true)
            .build(t),
        IconButton::new(&icons::PLUS, "Add to list")
            .tonal(true)
            .build(t),
        IconButton::new(&icons::PLAY, "Play")
            .tonal(true)
            .lg()
            .build(t),
        IconButton::new(&icons::MORE, "More").sm().build(t),
        IconButton::new(&icons::SEARCH, "Search")
            .disabled(true)
            .build(t),
    ]);
    let over_art = row()
        .gap(space::S3)
        .padding(space::S4)
        .items_center()
        .radius(radius::R2)
        .linear_gradient(
            2.1,
            [
                (0.0, rune::oklch(0.45, 0.12, 250.0)),
                (1.0, rune::oklch(0.75, 0.13, 60.0)),
            ],
        )
        .children([
            Button::new("Play")
                .primary()
                .on_art(true)
                .icon(&icons::PLAY)
                .build(t),
            Button::new("Trailer").on_art(true).build(t),
            IconButton::new(&icons::PLUS, "Add to list")
                .tonal(true)
                .on_art(true)
                .build(t),
            IconButton::new(&icons::MORE, "More").on_art(true).build(t),
        ]);
    kit::specimen(
        t,
        "Buttons",
        col()
            .gap(space::S4)
            .children([by_kind, sizes, icon_buttons, over_art]),
    )
}
