//! Key caps: the shortcut that goes with a field or a tooltip.

use rune::{Color, El, row, text};

use crate::theme::{Theme, tok::radius};

use super::ui;

/// Where a key cap sits, which sets its colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KbdLook {
    /// On the window or a surface.
    Plain,
    /// Over artwork, in the night colours.
    OnArt,
    /// Inside something with its own text colour, such as a tooltip. The outline is that colour
    /// at 35%.
    Ink(Color),
}

/// A key cap such as "Ctrl K".
#[must_use]
pub struct Kbd<'a> {
    keys: &'a str,
    look: KbdLook,
}

impl<'a> Kbd<'a> {
    pub fn new(keys: &'a str) -> Self {
        Kbd {
            keys,
            look: KbdLook::Plain,
        }
    }

    pub fn on_art(mut self, on_art: bool) -> Self {
        if on_art {
            self.look = KbdLook::OnArt;
        }
        self
    }

    /// Takes `color` for its text and outline, as a key cap inside a tooltip does.
    pub fn ink(mut self, color: Color) -> Self {
        self.look = KbdLook::Ink(color);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (ink, edge) = match self.look {
            KbdLook::Plain => (t.fg_3, t.line_2),
            KbdLook::OnArt => (t.on_ink_2, Color::WHITE.alpha(0.22)),
            KbdLook::Ink(c) => (c, c.alpha(c.a * 0.35)),
        };
        row()
            .h(20.0)
            .px(5.0)
            .center()
            .radius(radius::R1)
            .border(1.0, edge)
            .label(self.keys)
            .child(
                text(self.keys)
                    .font(ui(12.0, 600.0))
                    .color(ink)
                    .a11y_hidden(),
            )
    }
}
