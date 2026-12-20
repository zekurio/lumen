//! Small controls: chips, fields, key caps, segmented controls, switches, sliders, colour wells,
//! avatars, settings rows and the side navigation.
//!
//! Each control lives in a file of its own under `controls/` and follows the conventions in
//! `kit.rs`. The ones with several press targets take their handler as an argument:
//! `impl Fn(&mut State, T, &mut Tx) + 'static`, where `T` is what was chosen.

use rune::TextStyle;

use crate::ui::font;

mod avatar;
mod chip;
mod field;
pub mod kbd;
mod segmented;
mod setting;
mod sidenav;
mod slider;
mod switch;
mod well;

pub use avatar::{Avatar, AvatarLook};
pub use chip::Chip;
pub use field::TextField;
pub use kbd::Kbd;
pub use segmented::Segmented;
pub use setting::{SettingRow, value};
pub use sidenav::SideNav;
pub use slider::{Slider, Track};
pub use switch::Switch;
pub use well::{ThemeSwatch, Well};

/// Text in the controls' own sizes: Sofia Sans with a line as tall as the type, as the kit's
/// `font: <weight> <size>/1` rules set it.
pub(crate) const fn ui(size: f32, weight: f32) -> TextStyle {
    TextStyle {
        size,
        weight,
        line_height: size,
        tracking: 0.0,
        ..font::BODY
    }
}

#[cfg(any(debug_assertions, test))]
mod gallery;
#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(test)]
mod tests;
