//! The page's measures at a window size, from the breakpoints in `design/src/layouts.html`.

use rune::TextStyle;

use crate::theme::tok::{size, space};
use crate::ui::font;
use crate::ui::shell;

/// Below this height the hero takes the minimum window's measures whatever the width, so the
/// first shelf's heading stays in view.
const SHORT_BELOW: f32 = 540.0;
/// From this width and height the hero, the title and the tiles take a size up.
const WIDE_FROM: (f32, f32) = (1600.0, 900.0);

/// Everything on Home that changes with the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: f32,
    /// The page margin.
    pub margin: f32,
    /// Below 960 wide: the shelves take the compact heading and gaps.
    pub compact: bool,
    /// The hero takes the minimum window's measures: narrow or short.
    pub short: bool,
    pub hero_h: f32,
    /// How far the backdrop runs below the hero, so its horizon lands under the buttons.
    pub backdrop_below: f32,
    /// The backdrop is this many times as wide as the window. The minimum window crops its
    /// right side away so the picture's centre sits further right.
    pub backdrop_scale: f32,
    /// From the top of the window to the hero's title.
    pub top: f32,
    /// The display sizes the title steps through, largest first.
    pub titles: &'static [TextStyle],
    pub line_font: TextStyle,
    pub line_gap: f32,
    pub progress_w: f32,
    pub progress_gap: f32,
    pub large_buttons: bool,
    /// Between the hero's buttons and the first shelf, and between shelves.
    pub section_gap: f32,
    pub still_w: f32,
    pub poster_w: f32,
}

const TITLES: &[TextStyle] = &[
    font::DISPLAY_XL,
    font::DISPLAY_L,
    font::DISPLAY_M,
    font::DISPLAY_S,
];
const TITLES_SHORT: &[TextStyle] = &[font::DISPLAY_L, font::DISPLAY_M, font::DISPLAY_S];

impl Metrics {
    pub fn new(width: f32, height: f32) -> Self {
        let compact = width < size::COMPACT_BELOW;
        let short = compact || height < SHORT_BELOW;
        let wide = width >= WIDE_FROM.0 && height >= WIDE_FROM.1;
        let margin = shell::margin(width);
        let (still_w, poster_w) = if compact {
            (160.0, 112.0)
        } else if wide {
            (264.0, 156.0)
        } else {
            (216.0, 132.0)
        };
        let hero_h = if short {
            320.0
        } else {
            // 400 at 720 high, as the board sets it, and a little more on a tall window.
            (height * 0.555).clamp(400.0, 560.0)
        };
        Metrics {
            width,
            margin,
            compact,
            short,
            hero_h,
            // The placeholder's horizon sits a little above 58% of its height. On a taller hero
            // the backdrop grows so the horizon stays in the gap under the buttons.
            backdrop_below: if short {
                100.0
            } else {
                ((hero_h - 110.0) / 0.58 - hero_h).max(100.0)
            },
            backdrop_scale: if compact { 1.6 } else { 1.0 },
            top: if short { 60.0 } else { 64.0 + (hero_h - 400.0) },
            titles: if short { TITLES_SHORT } else { TITLES },
            line_font: if short { font::HEAD_S } else { font::HEAD_M },
            line_gap: if short { space::S1 } else { space::S2 },
            progress_w: if short { 200.0 } else { 280.0 },
            progress_gap: if short { space::S3 } else { space::S4 },
            large_buttons: !short,
            section_gap: if compact { space::S5 } else { 28.0 },
            still_w,
            poster_w,
        }
    }

    /// How wide the hero's title may run before it steps down a size.
    pub fn title_room(&self) -> f32 {
        let inner = self.width - 2.0 * self.margin;
        inner.min((self.width * 0.62).max(480.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_sizes_hold_at_the_two_board_windows() {
        let big = Metrics::new(1280.0, 720.0);
        assert_eq!(big.hero_h, 400.0);
        assert_eq!(big.top, 64.0);
        assert_eq!(big.still_w, 216.0);
        assert_eq!(big.poster_w, 132.0);
        assert_eq!(big.margin, 32.0);
        let small = Metrics::new(640.0, 360.0);
        assert_eq!(small.hero_h, 320.0);
        assert_eq!(small.top, 60.0);
        assert_eq!(small.still_w, 160.0);
        assert_eq!(small.margin, 24.0);
        assert_eq!(small.titles[0].size, font::DISPLAY_L.size);
    }
}
