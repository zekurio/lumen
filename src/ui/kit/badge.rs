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
}

impl<'a> Badge<'a> {
    pub fn new(label: &'a str) -> Self {
        Badge {
            label,
            solid: false,
            on_art: false,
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

    pub fn build(self, t: &Theme) -> El {
        let style = rune::TextStyle {
            size: 11.0,
            weight: 700.0,
            line_height: 11.0,
            tracking: 11.0 * 0.04,
            family: font::HEAD,
            ..font::MICRO
        };
        let el = row()
            .h(18.0)
            .px(5.0)
            .center()
            .radius(radius::R1)
            .label(self.label);
        let (el, ink) = match (self.solid, self.on_art) {
            (true, false) => (el.fill(t.fg), t.bg),
            (true, true) => (el.fill(t.on_ink), t.ink),
            (false, false) => (el.border(1.0, t.line_2), t.fg_2),
            (false, true) => (el.border(1.0, rune::Color::WHITE.alpha(0.4)), t.on_ink),
        };
        el.child(text(self.label).font(style).color(ink).a11y_hidden())
    }
}

#[cfg(any(debug_assertions, test))]
pub fn gallery(t: &Theme) -> El {
    let plain =
        ["4K", "HDR10", "DV", "ATMOS", "5.1", "AV1"].map(|label| Badge::new(label).build(t));
    let over_art = row()
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::R2)
        .fill(t.ink)
        .children([
            Badge::new("4K").on_art(true).build(t),
            Badge::new("HDR").on_art(true).build(t),
            Badge::new("NEW").solid(true).on_art(true).build(t),
        ]);
    let all = plain.into_iter().chain([
        Badge::new("NEW").solid(true).build(t).key("badge-solid"),
        over_art,
    ]);
    kit::specimen(t, "Badges", kit::samples(all))
}
