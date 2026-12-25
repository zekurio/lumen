//! Profile photos with initials while loading or when no photo is available.

use rune::{Color, El, Pixels, SurfaceFit, el, row, text};

use crate::theme::{
    Lch, Theme,
    tok::{radius, size},
};
use crate::ui::font;

/// Where an avatar sits, which sets its colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarLook {
    /// A neutral circle, as in a profile list.
    #[default]
    Plain,
    /// In the solid header: the accent mixed into the raised surface.
    Header,
    /// In the header over artwork: a pane of light.
    OnArt,
}

/// A circular avatar for a profile, with an accessible name.
#[must_use]
pub struct Avatar<'a> {
    initials: String,
    pixels: Option<Pixels>,
    name: &'a str,
    look: AvatarLook,
    size: f32,
}

impl<'a> Avatar<'a> {
    /// `initials` is what the circle shows, `name` what a screen reader says.
    pub fn new(initials: &str, name: &'a str) -> Self {
        Avatar {
            initials: initials.to_owned(),
            pixels: None,
            name,
            look: AvatarLook::Plain,
            size: size::AVATAR,
        }
    }

    pub fn pixels(mut self, pixels: Option<Pixels>) -> Self {
        self.pixels = pixels;
        self
    }

    pub fn look(mut self, look: AvatarLook) -> Self {
        self.look = look;
        self
    }

    /// How wide the circle is.
    pub fn side(mut self, side: f32) -> Self {
        self.size = side;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (fill, ink) = match self.look {
            AvatarLook::Plain => (t.surface_3, t.fg),
            AvatarLook::Header => (mix_oklch(t.accent, 0.3, t.surface_3), t.fg),
            AvatarLook::OnArt => (mix_oklch(t.accent, 0.5, t.ink), t.on_ink),
        };
        let side = self.size;
        let mut circle = row()
            .size(side, side)
            .center()
            .radius(radius::FULL)
            .fill(fill)
            .role("img")
            .label(self.name);
        if self.pixels.as_ref().is_none_or(|p| p.size().0 == 0) {
            circle = circle.child(
                text(self.initials)
                    .font(if side > size::AVATAR {
                        rune::TextStyle {
                            size: side * 0.36,
                            line_height: side * 0.36,
                            ..font::STRONG
                        }
                    } else {
                        font::STRONG
                    })
                    .color(ink)
                    .a11y_hidden(),
            );
        }
        if let Some(photo) = self.pixels {
            let edge = if self.look == AvatarLook::OnArt {
                t.on_ink.alpha(0.28)
            } else {
                t.line
            };
            circle = circle.child(
                el().absolute(0., 0.)
                    .size(side, side)
                    .pixels_fit(&photo, SurfaceFit::Fill)
                    .radius(radius::FULL)
                    .border(1., edge)
                    .a11y_hidden(),
            );
        }
        circle
    }
}

/// CSS `color-mix(in oklch, a <share>, b)`: the hue takes the shorter arc.
fn mix_oklch(a: Color, share: f32, b: Color) -> Color {
    let (a, b) = (Lch::of(a), Lch::of(b));
    let dh = (a.h - b.h + 540.0).rem_euclid(360.0) - 180.0;
    Lch::new(
        b.l + (a.l - b.l) * share,
        b.c + (a.c - b.c) * share,
        (b.h + dh * share).rem_euclid(360.0),
    )
    .color()
}
