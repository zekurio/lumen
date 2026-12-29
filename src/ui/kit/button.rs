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
    /// A companion to a text field.
    Field,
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
    /// Every control is a size larger on a television.
    fn on(self, t: &Theme) -> Self {
        match self {
            _ if !t.tv => self,
            Size::Sm | Size::Md => Size::Lg,
            Size::Lg | Size::Xl => Size::Xl,
        }
    }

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
        Kind::Tonal | Kind::Field => {
            let (fill, outline) = if kind == Kind::Field {
                let (fill, edge) = t.field_colors();
                (fill, Some(edge))
            } else {
                (t.surface_2, (!t.dark).then_some(t.line_2))
            };
            Look {
                fill,
                hover: t.surface_3,
                pressed: t.surface_3,
                ink: t.fg,
                hover_ink: t.fg,
                outline,
            }
        }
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
    let el = if t.tv { el.hover_scale(1.05) } else { el };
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
        let size = self.size.on(t);
        let (pad, gap, style, glyph) = match size {
            Size::Sm => (space::S3, 6.0, font::LABEL_S, 14.0),
            Size::Md => (14.0, space::S2, font::LABEL_M, 16.0),
            Size::Lg => (20.0, space::S2, font::LABEL_L, 20.0),
            Size::Xl => (space::S5, space::S2, font::LABEL_XL, 22.),
        };
        let style = font::strong(style);
        let glyph = |i: &'static Icon| {
            icon(i, glyph)
                .color(look.ink)
                .group_color(look.hover_ink)
                .a11y_hidden()
        };
        let mut el = row()
            .h(size.height())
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
            // An icon has room around it, which the padding would add to.
            el = el.child(glyph(i).mr(-3.0));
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
    kind: Kind,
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
            kind: Kind::Quiet,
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
        self.kind = if tonal { Kind::Tonal } else { Kind::Quiet };
        self
    }

    /// Match the search field's height and solid palette. Over art, keep the icon disc.
    pub fn field_action(mut self) -> Self {
        self.kind = Kind::Field;
        self.size = Size::Lg;
        self
    }

    /// A selected toggle uses the accent, or an inverted disc over artwork.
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
        let quiet = self.kind == Kind::Quiet;
        // A disc over artwork already has a white icon. Invert the disc on selection.
        let kind = if self.on && self.on_art && !quiet {
            Kind::Primary
        } else {
            self.kind
        };
        let mut look = look(t, kind, self.on_art && !quiet, self.disabled);
        if self.on_art && quiet && !self.disabled {
            look = Look {
                fill: Color::TRANSPARENT,
                hover: Color::WHITE.alpha(0.14),
                pressed: Color::WHITE.alpha(0.22),
                ink: if self.on { t.on_ink } else { t.on_ink_2 },
                hover_ink: t.on_ink,
                outline: None,
            };
        } else if self.on && !self.on_art && !self.disabled {
            look.ink = t.accent_text;
            look.hover_ink = t.accent_text;
        }
        let size = self.size.on(t);
        let side = if self.kind == Kind::Field {
            size::SEARCH
        } else {
            size.height()
        };
        let glyph = match size {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_actions_match_fields_on_solid_backgrounds_and_discs_on_art() {
        let theme =
            |dark| crate::theme::derive(rune::hex("#ef4444").unwrap(), 25., 0.008, 0.15, dark);
        let light = theme(false);
        let action = look(&light, Kind::Field, false, false);
        let (fill, edge) = light.field_colors();
        assert_eq!((action.fill, action.outline), (fill, Some(edge)));

        let dark = theme(true);
        let action = look(&dark, Kind::Field, true, false);
        let disc = look(&dark, Kind::Tonal, true, false);
        assert_eq!((action.fill, action.outline), (disc.fill, disc.outline));
    }
}
