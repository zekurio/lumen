//! Artwork tiles, the marks on them, shelves and list rows. Home, Library and the detail page
//! are built from these.
//!
//! Every builder takes plain data: a `Picture`, a title, a line of metadata, progress from 0 to
//! 1 and a `Mark`. The screens map the model onto them.

mod artwork;
mod caption;
mod grid;
mod mark;
mod row;
mod shelf;

pub use artwork::{Pose, Shape, Tile, card, more_button, on_hover, play_button};
pub use grid::{
    COL_GAP, Lane, POSTER_W, ROW_GAP, columns, grid, poster_target, settled, virtual_grid,
};
pub use mark::Mark;
pub use row::{Lead, ListRow, folded, rows};
pub use shelf::Shelf;

#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(any(debug_assertions, test))]
mod gallery;

#[cfg(test)]
mod tests;
