//! Small controls: chips, fields, key caps, segmented controls, switches, sliders, colour wells,
//! avatars, settings rows and the side navigation.
//!
//! Each control lives in a file of its own under `controls/` and follows the conventions in
//! `kit.rs`. The ones with several press targets take their handler as an argument:
//! `impl Fn(&mut State, T, &mut Tx) + 'static`, where `T` is what was chosen.

mod avatar;
mod chip;
mod field;
pub mod kbd;
mod prompt;
mod segmented;
mod setting;
mod sidenav;
mod slider;
mod switch;
mod well;

pub use avatar::{Avatar, AvatarLook};
pub use chip::Chip;
pub use field::{EditAccess, TextField};
pub use kbd::Kbd;
pub use prompt::Prompt;
pub use segmented::Segmented;
pub use setting::{SettingRow, value};
pub use sidenav::SideNav;
pub use slider::{RangeSlider, Slider, Track};
pub use switch::Switch;
pub use well::{ThemeSwatch, Well};
