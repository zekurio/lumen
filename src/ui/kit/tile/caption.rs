//! The caption under a tile, `.k-tile-meta`: a title, then a line of metadata.
//!
//! Titles step down a type size when they do not fit. Rune lays text out
//! after the view is built and offers no way to measure a string while building it, so the
//! caption estimates the title's width from its characters: each character has an advance in
//! ems measured from Sofia Sans at weight 500, and the sum times the type size is the width.
//! Kerning is left out, so the estimate errs a little wide, which is the safe side. The
//! caption takes the largest of 14, 13 and 12 points whose estimate fits the tile. A title too
//! long even at 12 stays on one line and ends in an ellipsis, as the stylesheet says, so every
//! tile in a grid has the same height. A test checks the estimate against the width
//! Rune's layout measures.

use rune::{El, TextStyle, col, text};

use crate::theme::Theme;
use crate::ui::font;

/// The sizes a caption title steps through, largest first.
pub const TITLE_SIZES: [f32; 3] = [14.0, 13.0, 12.0];

/// The line box every title size keeps, so captions in a row line up whatever their size.
const TITLE_LINE: f32 = 14.0 * 1.25;

/// The title role at `size`: weight 500, Sofia Sans.
pub fn title_style(size: f32) -> TextStyle {
    TextStyle::new(size, 500.0)
        .family(font::TEXT)
        .lh(TITLE_LINE.max(size * 1.25))
}

/// The metadata line: 13 points, `fg_3`, tabular figures.
pub fn sub_style() -> TextStyle {
    font::num(
        TextStyle::new(13.0, 400.0)
            .family(font::TEXT)
            .lh(13.0 * 1.3),
    )
}

/// How a title fits a width: the size it takes, and whether it is too long even for the
/// smallest size and ends in an ellipsis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub size: f32,
    pub clips: bool,
}

/// The size a title takes in `width` points.
pub fn fit(title: &str, width: f32) -> Fit {
    let ems = advance_ems(title);
    for size in TITLE_SIZES {
        if ems * size <= width {
            return Fit { size, clips: false };
        }
    }
    Fit {
        size: TITLE_SIZES[TITLE_SIZES.len() - 1],
        clips: true,
    }
}

/// The estimated width of `s` in ems of Sofia Sans at weight 500.
pub fn advance_ems(s: &str) -> f32 {
    s.chars().map(char_ems).sum()
}

/// Advances of Sofia Sans at weight 500, in ems, measured with Rune's own shaping. A letter
/// with a mark takes its base letter's advance. Anything else takes an average capital's.
fn char_ems(c: char) -> f32 {
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'Ä' | 'Á' | 'À' | 'Å' => 'A',
        'É' | 'È' => 'E',
        'Ö' | 'Ó' | 'Ø' => 'O',
        'Ü' | 'Ú' => 'U',
        '’' | '‘' => '\'',
        '–' | '—' => '-',
        c => c,
    };
    match base {
        'a' => 0.497,
        'b' => 0.537,
        'c' => 0.516,
        'd' => 0.544,
        'e' => 0.522,
        'f' => 0.370,
        'g' => 0.519,
        'h' => 0.557,
        'i' => 0.238,
        'j' => 0.239,
        'k' => 0.499,
        'l' => 0.238,
        'm' => 0.843,
        'n' => 0.557,
        'o' => 0.538,
        'p' => 0.538,
        'q' => 0.542,
        'r' => 0.359,
        's' => 0.452,
        't' => 0.389,
        'u' => 0.543,
        'v' => 0.501,
        'w' => 0.725,
        'x' => 0.486,
        'y' => 0.502,
        'z' => 0.467,
        'A' => 0.588,
        'B' => 0.578,
        'C' => 0.628,
        'D' => 0.643,
        'E' => 0.535,
        'F' => 0.508,
        'G' => 0.655,
        'H' => 0.663,
        'I' => 0.259,
        'J' => 0.262,
        'K' => 0.592,
        'L' => 0.479,
        'M' => 0.774,
        'N' => 0.664,
        'O' => 0.645,
        'P' => 0.549,
        'Q' => 0.645,
        'R' => 0.607,
        'S' => 0.550,
        'T' => 0.544,
        'U' => 0.646,
        'V' => 0.592,
        'W' => 0.856,
        'X' => 0.574,
        'Y' => 0.553,
        'Z' => 0.548,
        '0' => 0.584,
        '1' => 0.462,
        '2' => 0.543,
        '3' => 0.552,
        '4' => 0.552,
        '5' => 0.528,
        '6' => 0.573,
        '7' => 0.536,
        '8' => 0.581,
        '9' => 0.585,
        ' ' => 0.208,
        '.' => 0.242,
        ',' => 0.242,
        ':' => 0.240,
        ';' => 0.246,
        '\'' => 0.191,
        '!' => 0.239,
        '?' => 0.475,
        '-' => 0.523,
        '&' => 0.674,
        '(' => 0.272,
        ')' => 0.272,
        'ß' => 0.545,
        _ => 0.6,
    }
}

/// A tile's caption, `width` points wide: the title in `fg`, stepped down to fit, over the
/// metadata in `fg_3`. The caller keys and labels the tile; the caption is read through it.
pub fn caption(t: &Theme, title: &str, meta: Option<&str>, width: f32) -> El {
    let Fit { size, clips } = fit(title, width);
    let mut title_el = text(title.to_owned())
        .key("caption-title")
        .font(title_style(size))
        .color(t.fg)
        .a11y_hidden();
    if clips {
        // A title too long for the smallest size stays on one line and ends in an ellipsis, as
        // `.k-tile-meta .title` does. Every tile then has the same height, which a grid with
        // fixed rows needs. The tile's label still reads the whole title.
        title_el = title_el.w(width).truncate();
    }
    let mut el = col().w(width).pt(8.0).child(title_el);
    if let Some(meta) = meta {
        el = el.child(
            text(meta.to_owned())
                .font(sub_style())
                .color(t.fg_3)
                .w(width)
                .truncate()
                .a11y_hidden(),
        );
    }
    el
}
