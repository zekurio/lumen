//! Colour wells and theme swatches: the round colour that opens a picker, and the small
//! preview of a theme the Appearance screen offers.

use rune::{Color, El, col, el, text};

use crate::theme::{
    Theme,
    tok::{motion, radius},
};

use super::{slider::ring, ui};

/// A round swatch of `color`. Pressing it opens a colour picker: attach `.on_press(..)`.
#[must_use]
pub struct Well<'a> {
    color: Color,
    label: &'a str,
}

impl<'a> Well<'a> {
    /// `label` names the colour for a screen reader, such as "Accent, #EF4444".
    pub fn new(color: Color, label: &'a str) -> Self {
        Well { color, label }
    }

    pub fn build(self, t: &Theme) -> El {
        el().size(28.0, 28.0)
            .radius(radius::FULL)
            .fill(self.color)
            // A hairline 2 points out, with the window between, so any colour holds its edge.
            .box_shadow(ring(3.0, t.line_2))
            .box_shadow(ring(2.0, t.bg))
            .role("button")
            .label(self.label)
            .focusable(true)
            .press_scale(0.94)
            .hover_motion(motion::SNAP, motion::SNAP)
            .focus_ring(2.0, 5.0, t.accent_text)
    }
}

/// A theme as the Appearance screen offers it: a small window in the theme's own colours, its
/// background, a raised bar, the accent and two lines of text, with the name under it.
/// Attach `.on_press(..)` that picks the theme.
#[must_use]
pub struct ThemeSwatch<'a> {
    name: &'a str,
    preview: &'a Theme,
    on: bool,
}

impl<'a> ThemeSwatch<'a> {
    /// `preview` is the theme resolved for the scheme it would show in.
    pub fn new(name: &'a str, preview: &'a Theme) -> Self {
        ThemeSwatch {
            name,
            preview,
            on: false,
        }
    }

    /// The theme in use.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        const W: f32 = 80.0;
        let p = self.preview;
        let line = |top: f32, right: f32, color: Color| {
            el().absolute(27.0, top)
                .size(W - 27.0 - right, 4.0)
                .radius(2.0)
                .fill(color)
        };
        let window = el()
            .size(W, 50.0)
            .radius(radius::R3)
            .fill(p.bg)
            .clip_rounded(radius::R3)
            .child(el().absolute(0.0, 0.0).size(W, 12.0).fill(p.surface_2))
            .child(
                el().absolute(9.0, 22.0)
                    .size(12.0, 12.0)
                    .radius(radius::FULL)
                    .fill(p.accent),
            )
            .child(line(22.0, 18.0, p.fg))
            .child(line(30.0, 26.0, p.fg_3))
            // The edge goes last so the bar does not cover it.
            .child(
                el().absolute(0.0, 0.0)
                    .size(W, 50.0)
                    .radius(radius::R3)
                    .border(1.0, p.line_2),
            );
        // The selection ring sits on an unclipped frame around the clipped window.
        let mut frame = el()
            .key("frame")
            .size(W, 50.0)
            .radius(radius::R3)
            .child(window)
            .a11y_hidden()
            .focus_ring(2.0, 6.0, t.accent_text)
            .focus_ring_radius(radius::R3 + 6.0);
        if self.on {
            frame = frame
                .box_shadow(ring(4.0, t.accent_text))
                .box_shadow(ring(2.0, t.bg));
        }
        col()
            .w(W)
            .gap(8.0)
            .items_center()
            .role("radio")
            .label(self.name)
            .checked(self.on)
            .focusable(true)
            .hover_group()
            .child(frame)
            .child(
                text(self.name)
                    .font(ui(13.0, if self.on { 650.0 } else { 500.0 }))
                    .color(if self.on { t.fg } else { t.fg_2 })
                    .group_color(t.fg)
                    .a11y_hidden(),
            )
    }
}
