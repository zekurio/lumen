//! Lumen's components. `design/kit.css` is the spec and `design/dist/kit.html` shows it.
//!
//! Conventions every component follows:
//!
//! - A component is a builder that ends in `.build(t)` with the `&Theme`, or a plain function
//!   that takes `t` first. It returns an `El`.
//! - A component never names a colour. It reads roles from the theme. Over artwork it reads
//!   the fixed night roles (`ink`, `on_ink`, `on_ink_2`, `scrim`).
//! - The caller attaches behaviour to the returned element: `.on_press(|s: &mut State| ..)`,
//!   `.key("play")`. A component that owns several press targets takes its handlers as
//!   arguments.
//! - Sizes, radii and spacing come from `theme::tok`. Type comes from `ui::font`.
//! - What you press is round, what you look at is square.

use rune::El;

use crate::theme::Theme;

pub mod badge;
pub mod button;
pub mod progress;

pub mod brand;
pub mod controls;
pub mod overlay;
pub mod player;
pub mod tile;

pub use badge::Badge;
pub use button::{Button, IconButton};
pub use progress::progress;

/// The keyboard focus ring: 2 points of `accent_text`, 2 points out.
pub fn focus_ring(el: El, t: &Theme) -> El {
    el.focus_ring(2.0, 2.0, t.accent_text)
}

/// The shadow under menus, tooltips and dialogs.
pub fn pop_shadow(el: El, t: &Theme) -> El {
    el.shadow(14.0, 36.0, t.shadow_far)
        .shadow(2.0, 6.0, t.shadow_near)
}
