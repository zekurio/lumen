//! Home scales from a short landscape window to a tall desktop tile.

use rune::TextStyle;

use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::font;
use crate::ui::kit::tile::{Lane, poster_width};

/// Everything on Home that changes with the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: f32,
    /// The page margin.
    pub margin: f32,
    /// Below 960 wide: the shelves take the compact heading and gaps.
    pub compact: bool,
    /// A short window keeps room for the first shelf heading.
    pub short: bool,
    /// The bottom of the hero controls. The backdrop extends to the next heading.
    pub hero_h: f32,
    /// The picture's centre sits further right when the frame is narrow.
    pub backdrop_scale: f32,
    /// The display sizes the title steps through, largest first.
    pub titles: &'static [TextStyle],
    pub line_font: TextStyle,
    pub line_gap: f32,
    pub progress_w: f32,
    /// Between the hero's buttons and the first shelf, and between shelves.
    pub section_gap: f32,
    pub gap: f32,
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
    pub fn on(t: &Theme, width: f32, height: f32) -> Self {
        let m = Self::sized(width, height, t.margin(width), poster_width(t, width));
        if t.tv {
            // A hero that leaves the first shelf's artwork in view shows that there is more.
            // Its captions are above the bottom edge as well.
            Metrics {
                hero_h: (height * 0.43).floor(),
                titles: TITLES_SHORT,
                section_gap: space::S6,
                ..m
            }
        } else {
            m
        }
    }

    #[cfg(test)]
    fn new(width: f32, height: f32) -> Self {
        let target = crate::ui::kit::tile::poster_target(width);
        Self::sized(width, height, size::margin(width), target)
    }

    fn sized(width: f32, height: f32, margin: f32, target: f32) -> Self {
        let compact = width < size::COMPACT_BELOW;
        let short = height < 540.;
        let gap = if compact { space::S3 } else { space::S4 };
        // A 16:9 still is about as wide as two posters and their gutter, and exactly
        // that when the posters are even in number. All lanes share both edges.
        let inner = width - 2. * margin;
        let poster_w = Lane::fill(inner, target, gap).tile;
        let still_w = Lane::fill(inner, 2. * target + gap, gap).tile;
        let hero_h = if short {
            (height * 0.64).clamp(228., 286.)
        } else {
            (height * 0.44).clamp(286., 456.)
        }
        // Everything below follows from this, and pictures belong on whole points.
        .floor();
        Metrics {
            width,
            margin,
            compact,
            short,
            hero_h,
            backdrop_scale: if compact { 1.28 } else { 1. },
            titles: if short || compact {
                TITLES_SHORT
            } else {
                TITLES
            },
            line_font: if short { font::HEAD_M } else { font::HEAD_L },
            line_gap: if short { space::S1 } else { space::S2 },
            progress_w: if compact { 124. } else { 180. },
            section_gap: if short { space::S5 } else { space::S6 },
            gap,
            still_w,
            poster_w,
        }
    }

    /// Spread a short queue across the row if that takes only a little more than its natural
    /// size. Stretched further, the cards would dwarf the posters and then shrink back as soon
    /// as the window got wider.
    pub fn for_queue(&self, count: usize) -> Self {
        let fit = (self.width - 2. * self.margin + self.gap) / count.max(1) as f32 - self.gap;
        if count > 1 && fit > self.still_w && fit <= self.still_w * 1.25 {
            Self {
                still_w: fit,
                ..*self
            }
        } else {
            *self
        }
    }

    /// The row of a play queue.
    pub fn stills(&self) -> Lane {
        Lane {
            tile: self.still_w,
            gap: self.gap,
        }
    }

    /// The row of any other shelf.
    pub fn posters(&self) -> Lane {
        Lane {
            tile: self.poster_w,
            gap: self.gap,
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
    fn a_short_queue_fills_the_row_only_if_it_barely_grows() {
        // Five stills where six fit.
        let m = Metrics::new(2540., 1384.);
        let row = m.for_queue(5);
        assert!((5. * row.still_w + 4. * row.gap - (2540. - 2. * m.margin)).abs() < 0.01);
        for count in [1, 3, 10] {
            assert_eq!(m.for_queue(count), m);
        }
    }

    #[test]
    fn rows_fit_the_window_and_share_both_edges() {
        for (width, height) in [
            (640., 360.),
            (1268., 1384.),
            (1280., 720.),
            (1552., 908.),
            (1920., 1080.),
            (2540., 1384.),
        ] {
            let m = Metrics::new(width, height);
            let inner = width - 2. * m.margin;
            for lane in [m.posters(), m.stills()] {
                let n = lane.count(inner);
                let sum: f32 = (0..n).map(|i| lane.width(i)).sum();
                assert_eq!(sum + (n - 1) as f32 * lane.gap, inner, "{width}: {lane:?}");
            }
            assert!(m.hero_h + m.section_gap < height - 60.);
        }
    }

    #[test]
    fn cards_keep_their_size_as_the_window_widens() {
        // Half of a 2560 point display, then all of it.
        let (half, full) = (Metrics::new(1268., 1384.), Metrics::new(2540., 1384.));
        assert!(full.poster_w >= half.poster_w && full.poster_w < half.poster_w * 1.05);
        assert!(full.still_w >= half.still_w && full.still_w < half.still_w * 1.05);
        for width in 1200..3840 {
            let m = Metrics::new(width as f32, 1080.);
            assert!(
                (172.0..=212.0).contains(&m.poster_w),
                "{width}: {}",
                m.poster_w
            );
        }
    }
}
