//! Avatars: a profile's initials on a round colour.

use rune::{Color, El, row, text};

use crate::theme::{Lch, Theme, tok::radius};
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

/// A round initial. 28 points by default, the size the kit has.
#[must_use]
pub struct Avatar<'a> {
    initials: &'a str,
    name: &'a str,
    look: AvatarLook,
    size: f32,
}

impl<'a> Avatar<'a> {
    /// `initials` is what the circle shows, `name` what a screen reader says.
    pub fn new(initials: &'a str, name: &'a str) -> Self {
        Avatar {
            initials,
            name,
            look: AvatarLook::Plain,
            size: 28.0,
        }
    }

    pub fn look(mut self, look: AvatarLook) -> Self {
        self.look = look;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (fill, ink) = match self.look {
            AvatarLook::Plain => (t.surface_3, t.fg),
            AvatarLook::Header => (mix_oklch(t.accent, 0.3, t.surface_3), t.fg),
            AvatarLook::OnArt => (Color::WHITE.alpha(0.18), t.on_ink),
        };
        let type_size = (self.size * 12.0 / 28.0).round();
        let style = rune::TextStyle {
            size: type_size,
            weight: 700.0,
            line_height: type_size,
            tracking: 0.0,
            ..font::HEAD_S
        };
        row()
            .size(self.size, self.size)
            .center()
            .radius(radius::FULL)
            .fill(fill)
            .role("img")
            .label(self.name)
            .child(text(self.initials).font(style).color(ink).a11y_hidden())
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
