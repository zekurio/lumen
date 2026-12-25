//! Technical badges: resolution, range, audio. They are abbreviations, so they keep their
//! capitals. Square, because you look at them.

use rune::{El, row, text};

use crate::theme::{Theme, tok::radius, tok::space};
use crate::ui::{font, kit};

/// A small outlined label such as "4K" or "HDR".
#[must_use]
pub struct Badge<'a> {
    label: &'a str,
    solid: bool,
    on_art: bool,
    on_tile: bool,
}

impl<'a> Badge<'a> {
    pub fn new(label: &'a str) -> Self {
        Badge {
            label,
            solid: false,
            on_art: false,
            on_tile: false,
        }
    }

    /// Filled with the text colour. For the one badge that matters most.
    pub fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    pub fn on_art(mut self, on_art: bool) -> Self {
        self.on_art = on_art;
        self
    }

    /// In the corner of a tile, where nothing darkens the picture. It brings a ground of its
    /// own, and the tile says what it means.
    pub fn on_tile(mut self) -> Self {
        self.on_tile = true;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let style = if t.tv { font::BADGE_TV } else { font::BADGE };
        let el = row()
            .h(if t.tv { 22.0 } else { 18.0 })
            .px(5.0)
            .center()
            .radius(radius::R1)
            .label(self.label);
        if self.on_tile {
            return el
                .max_w(96.0)
                .fill(t.ink.alpha(0.72))
                .border(1.0, t.on_ink.alpha(0.2))
                .a11y_hidden()
                .child(
                    text(self.label)
                        .font(style)
                        .color(t.on_ink)
                        .truncate()
                        .shrink()
                        .min_w(0.0),
                );
        }
        let (el, ink) = match (self.solid, self.on_art) {
            (true, false) => (el.fill(t.fg), t.bg),
            (true, true) => (el.fill(t.on_ink), t.ink),
            (false, false) => (el.border(1.0, t.line_2), t.fg_2),
            (false, true) => (el.border(1.0, rune::Color::WHITE.alpha(0.4)), t.on_ink),
        };
        el.child(text(self.label).font(style).color(ink).a11y_hidden())
    }
}
