//! Settings rows: one setting per row, its name and one line of help on the left and its
//! control on the right, a hairline between rows.

use rune::{Align, El, col, el, row, text};

use crate::theme::Theme;
use crate::ui::font;

/// One setting. The label column is 320 points wide by default.
#[must_use]
pub struct SettingRow<'a> {
    name: &'a str,
    help: Option<&'a str>,
    label_width: Option<f32>,
    end: bool,
    compact: bool,
    rule: bool,
}

impl<'a> SettingRow<'a> {
    pub fn new(name: &'a str) -> Self {
        SettingRow {
            name,
            help: None,
            label_width: Some(320.0),
            end: false,
            compact: false,
            rule: true,
        }
    }

    /// One line of help under the name, where the name does not say it all. It wraps when the label column is narrow.
    pub fn help(mut self, help: impl Into<Option<&'a str>>) -> Self {
        self.help = help.into();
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

    /// A lower row, for a long list.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The first row of a group has no hairline above it.
    pub fn first(mut self) -> Self {
        self.rule = false;
        self
    }

    pub fn build(self, t: &Theme, control: El) -> El {
        let mut label = col().child(text(self.name).font(font::SETTING).color(t.fg).wrap());
        if let Some(help) = self.help {
            label = label.child(text(help).font(font::BODY_L).color(t.fg_2).wrap().mt(4.));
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
            .min_h(if self.compact { 48. } else { 76. })
            .py(if self.compact { 8. } else { 16. })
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
        .font(font::num(font::LABEL_L))
        .color(t.fg_2)
        .w(52.0)
        .align(Align::End)
}
