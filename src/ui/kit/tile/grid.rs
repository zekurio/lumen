//! The library grid: tiles in as many columns as fit the width, with the kit's gaps.

use std::borrow::Cow;

use rune::{El, GrowthSpec, Spring, col, row};

use super::artwork::Shape;
use crate::theme::tok::space;

/// The gap between columns.
pub const COL_GAP: f32 = space::S4;
/// The gap between rows. Captions sit under the posters, so rows stand further apart.
pub const ROW_GAP: f32 = space::S4;
/// A poster's width where nothing sets one.
pub const POSTER_W: f32 = 164.;
/// Reserve up to two title lines and a line for metadata in the virtual grid.
pub const CAPTION_H: f32 = super::caption::HEIGHT;

/// The poster width every page aims for in a window this wide. It only ever grows with the
/// window, so a wider one shows more posters, not smaller ones.
pub fn poster_target(window_w: f32) -> f32 {
    let room = ((window_w - 640.0) / (1200.0 - 640.0)).clamp(0.0, 1.0);
    140.0 + room * (192.0 - 140.0)
}

/// How a width divides into columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub count: usize,
    /// Each tile's width. Tiles stretch or shrink so the row fills the width exactly.
    pub tile: f32,
}

/// A row of tiles `tile` points wide on average, `gap` apart. The width is seldom a whole
/// number when tiles fill a row, but each tile has to start and end on a whole point: a picture
/// with an edge between two pixels is blurred, or moves when it grows under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub tile: f32,
    pub gap: f32,
}

impl Lane {
    /// Fills `width` with as many tiles as come closest to `target` points wide.
    pub fn fill(width: f32, target: f32, gap: f32) -> Self {
        let count = ((width + gap) / (target + gap)).round().max(1.0);
        Lane {
            tile: ((width + gap) / count - gap).max(1.0),
            gap,
        }
    }

    /// How many tiles fit `width`.
    pub fn count(self, width: f32) -> usize {
        ((width + self.gap) / (self.tile + self.gap)).round() as usize
    }

    /// The width of tile `i`, in whole points. The row as a whole keeps its length.
    pub fn width(self, i: usize) -> f32 {
        let start = |i: usize| (i as f32 * (self.tile + self.gap)).round();
        start(i + 1) - start(i) - self.gap
    }
}

/// The columns that fill `width` with tiles closest to `target` points wide.
pub fn columns(width: f32, target: f32) -> Columns {
    let lane = Lane::fill(width, target, COL_GAP);
    Columns {
        count: lane.count(width).max(1),
        tile: lane.tile,
    }
}

/// A grid of a few dozen tiles, built at once. `width` is the width it fills, usually the
/// window less two margins. `tile` builds tile `i` at the width it is given.
pub fn grid(width: f32, target: f32, count: usize, tile: impl Fn(usize, f32) -> El) -> El {
    let cols = columns(width, target);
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
