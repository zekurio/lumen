//! Filter chips: the pills in a library's filter row. Round, because you press them.

use rune::{Color, El, Icon, icon, row, text};

use crate::theme::{
    Theme,
    tok::{motion, radius, size},
};
use crate::ui::{font, kit};

use super::ui;

/// A filter that is off or on, with an optional leading icon, an optional count and an
/// optional trailing icon such as the chevron of a chip that opens a menu. Attach
/// `.on_press(..)` to what `build` returns.
#[must_use]
pub struct Chip<'a> {
    label: &'a str,
    icon: Option<&'static Icon>,
    trailing: Option<&'static Icon>,
    count: Option<u32>,
    on: bool,
}

impl<'a> Chip<'a> {
    pub fn new(label: &'a str) -> Self {
        Chip {
            label,
            icon: None,
            trailing: None,
            count: None,
            on: false,
        }
    }

    /// The filter is applied.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// An icon before the label, such as the filter glyph of "More filters".
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// An icon after the label. A chevron says the chip opens a menu.
    pub fn trailing(mut self, icon: &'static Icon) -> Self {
        self.trailing = Some(icon);
        self
    }

    /// How many items the filter matches, after the label.
    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (fill, ink, edge, glyph_ink) = if self.on {
            (t.accent_tint, t.accent_text, t.accent_line, t.accent_text)
        } else {
            (Color::TRANSPARENT, t.fg_2, t.line_2, t.fg_3)
        };
        // Off, the chip lights up under the pointer. On, it keeps its tint.
        let hover_ink = if self.on { ink } else { t.fg };
        let glyph = |i: &'static Icon| {
            icon(i, 16.)
                .color(glyph_ink)
                .group_color(if self.on { glyph_ink } else { t.fg_2 })
                .a11y_hidden()
        };
        let spoken = match self.count {
            Some(n) => format!("{}, {n}", self.label),
            None => self.label.to_owned(),
        };
        let mut el = row()
            .h(size::CONTROL)
            .pl(12.0)
            // The trailing icon pulls 2 points into the padding.
            .pr(if self.trailing.is_some() { 10.0 } else { 12.0 })
            .items_center()
            .radius(radius::FULL)
            .fill(fill)
            .border(1.0, edge)
            .role("button")
            .checked(self.on)
            .label(spoken);
        if let Some(i) = self.icon {
            el = el.child(glyph(i).mr(4.0));
        }
        el = el.child(
            text(self.label)
                .max_w(164.)
                .truncate()
                .font(ui(14., 500.))
                .color(ink)
                .group_color(hover_ink)
                .a11y_hidden(),
        );
        if let Some(n) = self.count {
            el = el.child(
                text(n.to_string())
                    .font(font::num(ui(14., 500.)))
                    .color(if self.on { ink } else { t.fg_3 })
                    .ml(6.0)
                    .a11y_hidden(),
            );
        }
        if let Some(i) = self.trailing {
            el = el.child(glyph(i).ml(6.0));
        }
        let mut el = el
            .hover_group()
            .press_scale(0.98)
            .hover_motion(motion::SNAP, motion::SNAP)
            .focusable(true);
        if !self.on {
            el = el.hover_fill(t.line);
        }
        kit::focus_ring(el, t)
    }
}
