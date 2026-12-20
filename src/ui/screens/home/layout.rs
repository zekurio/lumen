//! Home scales from a short landscape window to a tall desktop tile.

use rune::TextStyle;

use crate::theme::tok::{size, space};
use crate::ui::font;
use crate::ui::shell;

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
    max_still_w: f32,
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
        let short = height < 540.;
        let margin = shell::margin(width);
        let gap = if compact { space::S3 } else { space::S4 };
        // One 16:9 still spans two posters and their gutter. All lanes share
        // both edges even when the window is tiled or has a fractional scale.
        let available = width - 2. * margin + gap;
        let pairs = (available / 372.).round().max(2.);
        let still_w = available / pairs - gap;
        let poster_w = available / (2. * pairs) - gap;
        let hero_h = if short {
            (height * 0.64).clamp(228., 286.)
        } else {
            (height * 0.44).clamp(286., 456.)
        };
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
            max_still_w: (height * 0.6).clamp(420., 624.),
            poster_w,
        }
    }

    /// Spread a short queue across the row if all of it fits comfortably.
    /// Keep a single unfinished film at its natural size on a large display.
    pub fn for_queue(&self, count: usize) -> Self {
        let fit = (self.width - 2. * self.margin + self.gap) / count.max(1) as f32 - self.gap;
        if count > 1 && fit > self.still_w && fit <= self.max_still_w {
            Self {
                still_w: fit,
                ..*self
            }
        } else {
            *self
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
    fn short_queues_share_the_space_without_blowing_up_a_single_still() {
        for (w, h) in [(1268., 1384.), (1552., 908.), (1920., 1080.)] {
            let m = Metrics::new(w, h);
            let row = m.for_queue(3);
            assert!((3. * row.still_w + 2. * row.gap - (w - 2. * m.margin)).abs() < 0.01);
            assert_eq!(m.for_queue(1), m);
            assert_eq!(m.for_queue(10), m);
        }
    }

    #[test]
    fn rows_fit_the_window_and_align_across_shelves() {
        for (width, height, count) in [
            (640., 360., 2.),
            (1268., 1384., 3.),
            (1280., 720., 3.),
            (1552., 908., 4.),
            (1920., 1080., 5.),
        ] {
            let m = Metrics::new(width, height);
            assert!((m.still_w - (2. * m.poster_w + m.gap)).abs() < 0.01);
            let end = m.margin + count * (m.still_w + m.gap) - m.gap;
            assert!((end - (width - m.margin)).abs() < 0.01);
            assert!(m.hero_h + m.section_gap < height - 60.);
        }
    }
}
