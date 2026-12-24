//! Type roles. One family in three widths: Sofia Sans for text, Condensed for headings, Extra
//! Condensed for display titles. All three are variable on weight, 100 to 900.
//!
//! Set a role with `text("Tidewater").font(font::DISPLAY_L)`. Titles step down a size when they
//! don't fit. They never truncate.

use rune::{Family, TextStyle};

/// The font files Lumen ships. `AppSpec::fonts` takes this.
pub static FILES: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/SofiaSans[wght].ttf"),
    include_bytes!("../../assets/fonts/SofiaSansCondensed[wght].ttf"),
    include_bytes!("../../assets/fonts/SofiaSansExtraCondensed[wght].ttf"),
];

/// Sans and mono family names for `AppSpec::families`.
pub const FAMILIES: (&str, &str) = ("Sofia Sans", "ui-monospace");

pub const TEXT: Family = Family::Sans;
pub const HEAD: Family = Family::Named("Sofia Sans Condensed");
pub const DISPLAY: Family = Family::Named("Sofia Sans Extra Condensed");

/// Tabular figures and case-sensitive forms, for times, counts and anything that ticks.
pub const NUM: &str = "'tnum' 1, 'case' 1";

const fn role(family: Family, size: f32, weight: f32, leading: f32, tracking_em: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .family(family)
        .lh((size * leading).round())
        .tracking(size * tracking_em)
}

/// A hero title on a wide window.
pub const DISPLAY_XL: TextStyle = role(DISPLAY, 88.0, 800.0, 0.9, -0.005);
/// A hero title.
pub const DISPLAY_L: TextStyle = role(DISPLAY, 64.0, 800.0, 0.92, -0.002);
/// A hero title that didn't fit a size up, and the sign-in code.
pub const DISPLAY_M: TextStyle = role(DISPLAY, 44.0, 750.0, 0.95, 0.0);
/// The smallest display size. The wordmark.
pub const DISPLAY_S: TextStyle = role(DISPLAY, 32.0, 700.0, 1.0, 0.002);

/// The active settings pane.
pub const PANE: TextStyle = role(HEAD, 34., 700., 1.1, 0.);
pub const SETTING: TextStyle = role(TEXT, 18., 650., 1.3, 0.);

/// A page title.
pub const HEAD_L: TextStyle = role(HEAD, 24.0, 650.0, 1.1, 0.002);
/// A shelf title.
pub const HEAD_M: TextStyle = role(HEAD, 20.0, 650.0, 1.15, 0.004);
/// A section title in settings, a card title.
pub const HEAD_S: TextStyle = role(HEAD, 16.0, 650.0, 1.2, 0.006);

/// A synopsis.
pub const BODY_L: TextStyle = role(TEXT, 16.0, 400.0, 1.5, 0.0);
/// Everything else.
pub const BODY: TextStyle = role(TEXT, 14.0, 400.0, 1.4, 0.0);
/// `BODY` with weight: a name in a row, a button.
pub const STRONG: TextStyle = role(TEXT, 14.0, 650.0, 1.4, 0.0);
/// Help text and tile captions.
pub const SMALL: TextStyle = role(TEXT, 13.0, 400.0, 1.35, 0.0);
/// Metadata under a tile.
pub const CAPTION: TextStyle = role(TEXT, 12.0, 500.0, 1.3, 0.01);
/// Badges, key caps, counts.
pub const MICRO: TextStyle = role(TEXT, 11.0, 650.0, 1.2, 0.03);

/// A role with tabular figures.
pub const fn num(style: TextStyle) -> TextStyle {
    style.features(NUM)
}

/// Every role with its name, for the gallery.
#[cfg(any(debug_assertions, test))]
pub const ROLES: &[(&str, TextStyle)] = &[
    ("display-xl", DISPLAY_XL),
    ("display-l", DISPLAY_L),
    ("display-m", DISPLAY_M),
    ("display-s", DISPLAY_S),
    ("head-l", HEAD_L),
    ("head-m", HEAD_M),
    ("head-s", HEAD_S),
    ("body-l", BODY_L),
    ("body", BODY),
    ("strong", STRONG),
    ("small", SMALL),
    ("caption", CAPTION),
    ("micro", MICRO),
];
