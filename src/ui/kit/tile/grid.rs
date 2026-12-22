//! The library grid: tiles in as many columns as fit the width, with the kit's gaps.

use std::borrow::Cow;

use rune::{El, GrowthSpec, Spring, col, row};

use super::artwork::Shape;
use crate::theme::tok::space;

/// The gap between columns.
pub const COL_GAP: f32 = space::S4;
/// The gap between rows. Captions sit under the posters, so rows stand further apart.
pub const ROW_GAP: f32 = space::S4;
/// The poster width the library aims for.
pub const POSTER_W: f32 = 164.;
/// Reserve up to two title lines and a line for metadata in the virtual grid.
pub const CAPTION_H: f32 = super::caption::HEIGHT;

/// How a width divides into columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub count: usize,
    /// Each tile's width. Tiles stretch from `min` so the row fills the width exactly.
    pub tile: f32,
}

/// As many columns of at least `min` points as fit `width`, with `COL_GAP` between them.
pub fn columns(width: f32, min: f32) -> Columns {
    let count = (((width + COL_GAP) / (min + COL_GAP)).floor() as usize).max(1);
    let tile = (width - COL_GAP * (count - 1) as f32) / count as f32;
    Columns {
        count,
        tile: tile.max(1.0),
    }
}

/// A grid of a few dozen tiles, built at once. `width` is the width it fills, usually the
/// window less two margins. `tile` builds tile `i` at the width it is given.
pub fn grid(width: f32, min: f32, count: usize, tile: impl Fn(usize, f32) -> El) -> El {
    let cols = columns(width, min);
    let mut grid = col().w(width).gap(ROW_GAP);
    let mut i = 0;
    while i < count {
        let end = (i + cols.count).min(count);
        grid = grid.child(
            row()
                .gap(COL_GAP)
                .items_start()
                .children((i..end).map(|j| tile(j, cols.tile))),
        );
        i = end;
    }
    grid.role("grid")
}

/// How a list that only builds the rows in view settles once it has measured them: at once.
/// Rune scrolls by moving the drawn page and repaints it all while a list is still growing, so
/// a row easing to its height off screen costs every frame of the scroll that brought it in.
pub fn settled() -> GrowthSpec {
    GrowthSpec {
        spring: Spring::NONE,
        ..GrowthSpec::default()
    }
}

/// A grid for a whole library: only the rows in view are built. It must sit inside a vertical
/// scroll viewport. `key` names tile `i` and `build` builds it; both read the state, so the
/// grid follows the library as it loads. Tiles keep their width and the column count follows
/// the width, as `virtual_grid` lays them out.
pub fn virtual_grid<S: 'static>(
    shape: Shape,
    tile_w: f32,
    count: usize,
    key: impl for<'a> Fn(&'a S, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&S, usize) -> El + 'static,
) -> El {
    let cell = (tile_w, shape.height(tile_w) + CAPTION_H);
    col()
        .w_full()
        .gaps(ROW_GAP, COL_GAP)
        .role("grid")
        .virtual_grid(count, cell, key, build)
}
