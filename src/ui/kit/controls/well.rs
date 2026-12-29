//! Colour wells and theme swatches: the round colour that opens a picker, and the small
//! preview of a theme the Appearance screen offers.

use rune::{Color, El, el, icon};

use crate::theme::{
    Lch, Theme,
    tok::{motion, radius},
};

use super::slider::ring;
use crate::ui::icons;

/// A round swatch of `color`. Pressing it opens a colour picker: attach `.on_press(..)`.
#[must_use]
pub struct Well<'a> {
    color: Color,
    label: &'a str,
    selected: Option<bool>,
}

impl<'a> Well<'a> {
    /// `label` names the colour for a screen reader, such as "Accent, #EF4444".
    pub fn new(color: Color, label: &'a str) -> Self {
        Well {
            color,
            label,
            selected: None,
        }
    }

    /// In a palette the well is a choice, not the button that opens the picker.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let well = el()
            .size(28.0, 28.0)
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
            .focus_ring(2.0, 5.0, t.accent_text);
        match self.selected {
            None => well,
            Some(on) => well.checked(on).center().children(on.then(|| {
                icon(&icons::CHECK, 16.)
                    .color(Lch::of(self.color).foreground())
                    .a11y_hidden()
            })),
        }
    }
}

/// A single light or dark palette. The pools of colour use the same resolved
/// roles as the window, including any overrides from the theme file.
#[must_use]
pub struct ThemeSwatch<'a> {
    name: &'a str,
    preview: &'a Theme,
    on: bool,
    size: f32,
}

impl<'a> ThemeSwatch<'a> {
    pub fn new(name: &'a str, preview: &'a Theme) -> Self {
        Self {
            name,
            preview,
            on: false,
            size: 48.,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The palette alone, for a line that is itself the control.
    pub fn disc(&self, t: &Theme) -> El {
        let p = self.preview;
        let d = self.size;
        let layer = || el().absolute(0., 0.).size(d, d).radius(radius::FULL);
        let glow = |center, color: Color, strength| {
            layer().radial_gradient(
                center,
                d * 0.9,
                [
                    (0., color.alpha(strength)),
                    (0.35, color.alpha(strength * 0.62)),
                    (1., color.alpha(0.)),
                ],
            )
        };
        let (accent, tint) = if p.dark {
            ([0.24, 0.82], [0.83, 0.08])
        } else {
            ([0.76, 0.16], [0.08, 0.9])
        };
        el().size(d, d).radius(radius::FULL).a11y_hidden().child(
            layer()
                .fill(p.bg)
                .clip_rounded(radius::FULL)
                .child(glow(tint, p.accent_line, 0.95))
                .child(glow(accent, p.accent, 0.94))
                .child(glow([0.12, 0.36], p.surface_3, 0.48))
                .child(layer().border(1., t.line)),
        )
    }

    pub fn build(self, t: &Theme) -> El {
        let d = self.size;
        let mut target = el()
            .size(d, d)
            .radius(radius::FULL)
            .role("button")
            .label(self.name.to_owned())
            .help(self.name.to_owned())
            .checked(self.on)
            .focusable(true)
            .hover_scale(1.06)
            .press_scale(0.97)
            .hover_motion(motion::SNAP, motion::SNAP)
            .focus_ring(2., 7., t.accent_text)
            .child(self.disc(t));
        if self.on {
            let glyph = if self.preview.dark {
                &icons::MOON
            } else {
                &icons::SUN
            };
            target = target
                .child(
                    el().absolute(-6., -6.)
                        .size(d + 12., d + 12.)
                        .radius(radius::FULL)
                        .border(2., t.accent_text)
                        .a11y_hidden(),
                )
                .child(
                    el().absolute(d - 14., d - 14.)
                        .size(19., 19.)
                        .center()
                        .radius(radius::FULL)
                        .fill(t.surface_2)
                        .border(1., t.line_2)
                        .child(icon(glyph, 12.).color(t.fg))
                        .a11y_hidden(),
                );
        }
        target
    }
}
