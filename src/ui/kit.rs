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
//! - Each module has a `gallery(t)` that shows every variant and state. The debug scenes
//!   render it.

use rune::{El, col, row, text};

use crate::theme::{Theme, tok::space};
use crate::ui::font;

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

/// A titled block on a gallery page.
#[cfg(any(debug_assertions, test))]
pub fn specimen(t: &Theme, title: &str, body: El) -> El {
    col()
        .gap(space::S3)
        .child(text(title).font(font::HEAD_S).color(t.fg_3))
        .child(body)
}

/// A wrapping row of gallery samples.
#[cfg(any(debug_assertions, test))]
pub fn samples(items: impl IntoIterator<Item = El>) -> El {
    row()
        .gap(space::S3)
        .flex_wrap()
        .items_center()
        .children(items)
}

/// A gallery page: a title over specimens, on the window background.
#[cfg(any(debug_assertions, test))]
pub fn gallery_page(t: &Theme, title: &str, specimens: impl IntoIterator<Item = El>) -> El {
    col()
        .key("gallery")
        .w_full()
        .fill(t.bg)
        .padding(space::S6)
        .gap(space::S6)
        .child(text(title).font(font::HEAD_L).color(t.fg))
        .children(specimens)
}

/// The foundation's own gallery page: buttons, badges and progress bars.
#[cfg(any(debug_assertions, test))]
pub fn gallery(t: &Theme) -> El {
    gallery_page(
        t,
        "Buttons, badges, progress",
        [button::gallery(t), badge::gallery(t), progress::gallery(t)],
    )
}
