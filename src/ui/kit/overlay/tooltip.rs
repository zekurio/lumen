//! The tooltip, `.k-tooltip`: a short label, with an optional key cap, that names what the
//! pointer rests on.
//!
//! Live tooltips are Rune's own `.help(label)` tooltips, restyled for the whole window by
//! [`help_look`]. [`tooltip`] draws one in place for still renders.

use rune::{Color, El, HelpLook, Shadow, TextStyle, row, text};

use crate::theme::{Theme, tok::radius};

/// The tooltip's type: 500 12, on an 18 point line so a key cap fits the same 26 point bar.
const LABEL: TextStyle = TextStyle::new(12.0, 500.0).lh(12.0);
const CAP: TextStyle = TextStyle::new(11.0, 600.0).lh(11.0);

/// How every `.help(..)` tooltip in the window looks. Call `cx.help_look(help_look(&t))` in the
/// root view on every run. Tooltips show after half a second, at once on keyboard focus except on a television, and
/// at once while the pointer moves along a row of buttons.
pub fn help_look(t: &Theme) -> HelpLook {
    let shadow = |y: f32, blur: f32, color: Color| Shadow {
        x: 0.0,
        y,
        blur,
        spread: 0.0,
        color,
        inset: false,
    };
    HelpLook::system(t.dark)
        .fill(t.fg)
        .ink(t.bg)
        .ring(0.0, t.fg)
        .radius(radius::R2)
        // 18 point line plus 4 above and below makes the 26 point bar.
        .font(TextStyle {
            line_height: 18.0,
            ..LABEL
        })
        .padding(9.0, 4.0)
        .max_width(Some(320.0))
        .gap(6.0)
        .margin(8.0)
        .delay(0.5)
        .skip_delay(0.3)
        // A television names every control on the control itself.
        .on_focus(!t.tv)
        .fade(0.12, 0.08, 0.96)
        .shadows([shadow(2.0, 6.0, t.shadow_near)])
        // Rune's key caps take a fill and no outline. A faint wash stands in for the CSS
        // outline in `currentColor` at 35%.
        .keycaps(t.bg.alpha(0.16), t.bg, CAP, false)
        .keycap_shape(18.0, 5.0, 4.0, 4.0, 8.0)
}

/// A key cap, `.k-kbd`: one key of a shortcut, outlined.
pub fn keycap(_t: &Theme, label: &str, ink: Color, outline: Color) -> El {
    row()
        .h(18.0)
        .px(5.0)
        .items_center()
        .radius(4.0)
        .border(1.0, outline)
        .child(text(label.to_owned()).font(CAP).color(ink))
        .a11y_hidden()
}

/// A tooltip drawn in place: `label`, then `keys` as key caps.
pub fn tooltip(t: &Theme, label: &str, keys: &[&str]) -> El {
    row()
        .h(26.0)
        .px(9.0)
        .gap(8.0)
        .items_center()
        .radius(radius::R2)
        .fill(t.fg)
        .role("tooltip")
        .label(label.to_owned())
        .child(text(label.to_owned()).font(LABEL).color(t.bg).a11y_hidden())
        .children(keys.iter().map(|k| keycap(t, k, t.bg, t.bg.alpha(0.35))))
}
