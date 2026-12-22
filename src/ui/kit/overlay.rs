//! What floats over the page: menus, tooltips, toasts, and the popover and dialog shells.
//!
//! Overlays draw in a layer at the end of the root view, so they paint above the page and
//! escape its clipping. A menu or popover is anchored to its trigger by key, flips when it
//! would leave the window, holds focus while open, closes on Escape or a press outside, and
//! hands focus back to its trigger as it closes. Which overlay is open lives in the app state:
//! [`Open`] for menus and [`Toasts`] for the toast queue.

pub mod menu;
pub mod surface;
pub mod toast;
pub mod tooltip;

pub use menu::{Entry, Item, Menu, Open};
pub use surface::{dialog, dialog_card, panel, popover};
pub use toast::{Toast, Toasts};
pub use tooltip::{help_look, keycap, tooltip};

#[cfg(any(debug_assertions, test))]
use crate::app::State;

/// Finds a piece of overlay state in the app state, as `|s| &mut s.menus`.
pub type Lens<S, T> = fn(&mut S) -> &mut T;

#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(any(debug_assertions, test))]
mod gallery;

#[cfg(test)]
mod tests;
