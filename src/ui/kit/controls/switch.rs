//! The switch: a setting that is on or off and applies at once.

use rune::{El, el};

use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::kit;

const W: f32 = 34.0;
const H: f32 = 20.0;
const KNOB: f32 = 14.0;
const INSET: f32 = 3.0;

/// A switch. Attach `.on_press(..)` that flips the setting to what `build` returns. `label`
/// is what a screen reader says, usually the name of the settings row.
#[must_use]
pub struct Switch<'a> {
    on: bool,
    label: &'a str,
    disabled: bool,
}

impl<'a> Switch<'a> {
    pub fn new(on: bool, label: &'a str) -> Self {
        Switch {
            on,
            label,
            disabled: false,
        }
    }

    /// The setting cannot change now. The switch dims and ignores presses.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (track, knob) = if self.on {
            (t.accent, t.on_accent)
        } else {
            (t.surface_3, t.fg_2)
        };
        let x = if self.on { W - KNOB - INSET } else { INSET };
        let el = el()
            .size(W, H)
            .radius(radius::FULL)
            .fill(track)
            .role("switch")
            .checked(self.on)
            .label(self.label)
            .disabled(self.disabled)
            .child(
                el().key("knob")
                    .size(KNOB, KNOB)
                    .radius(radius::FULL)
                    .fill(knob)
                    .absolute(x, INSET)
                    .frame_motion(motion::SNAP)
                    .a11y_hidden(),
            );
        if self.disabled {
            return el.opacity(0.4);
        }
        kit::focus_ring(el.focusable(true), t)
    }
}
