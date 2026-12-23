//! Settings rows: one setting per row, its name and one line of help on the left and its
//! control on the right, a hairline between rows.

use rune::{Align, El, col, el, row, text};

use crate::theme::Theme;
use crate::ui::font;

use super::ui;

/// One setting. The label column is 320 points wide by default.
#[must_use]
pub struct SettingRow<'a> {
    name: &'a str,
    help: Option<&'a str>,
    label_width: Option<f32>,
    end: bool,
    rule: bool,
}

impl<'a> SettingRow<'a> {
    pub fn new(name: &'a str) -> Self {
        SettingRow {
            name,
            help: None,
            label_width: Some(320.0),
            end: false,
            rule: true,
        }
    }

    /// One line of help under the name. It wraps when the label column is narrow.
    pub fn help(mut self, help: &'a str) -> Self {
        self.help = Some(help);
        self
    }

    /// Another label width, or `None` for a label that takes the room the control leaves.
    /// A switch row takes `None`.
    pub fn label_width(mut self, width: Option<f32>) -> Self {
        self.label_width = width;
        self
    }

    /// The control sits at the right edge instead of filling the row, as a switch or a
    /// segmented control does.
    pub fn end(mut self, end: bool) -> Self {
        self.end = end;
        self
    }

    /// The first row of a group has no hairline above it.
    pub fn first(mut self) -> Self {
        self.rule = false;
        self
    }

    pub fn build(self, t: &Theme, control: El) -> El {
        let mut label = col().child(
            text(self.name)
                .font(rune::TextStyle {
                    line_height: 14.0 * 1.3,
                    ..ui(14.0, 650.0)
                })
                .color(t.fg),
        );
        if let Some(help) = self.help {
            label = label.child(text(help).font(font::SMALL).color(t.fg_3).wrap().mt(2.0));
        }
        let auto = self.label_width.is_none();
        label = match self.label_width {
            Some(w) => label.w(w),
            None => label.grow(1.0).shrink(),
        };
        let mut ctl = row().gap(12.0).items_center().child(control);
        ctl = if auto {
            ctl
        } else if self.end {
            ctl.grow(1.0).shrink().justify_end()
        } else {
            ctl.grow(1.0).shrink()
        };
        let mut r = row()
            .w_full()
            .gap(24.0)
            .py(8.0)
            .items_center()
            .child(label)
            .child(ctl);
        if self.rule {
            r = r.child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h(1.0)
                    .fill(t.line)
                    .a11y_hidden(),
            );
        }
        r
    }
}

/// The value beside a slider, such as "25°", "Subtle" or "0.15": 52 wide, right-aligned.
pub fn value(t: &Theme, value: impl Into<String>) -> El {
    text(value.into())
        .font(font::num(ui(14.0, 500.0)))
        .color(t.fg_2)
        .w(52.0)
        .align(Align::End)
}
