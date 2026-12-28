//! Type roles. One family in three widths: Sofia Sans for text, Condensed for headings, Extra
//! Condensed for display titles. All three are variable on weight, 100 to 900.
//!
//! Set a role with `text("Tidewater").font(font::DISPLAY_L)`. Titles step down a size when they
//! don't fit. They never truncate.
//!
//! Every size, weight and family is chosen here. A view takes a role, and where it needs a
//! variant one of [`strong`], [`medium`], [`quiet`], [`num`] and [`condensed`]. It may set the
//! line height with `.lh(..)` to fit a layout. A test at the end keeps it that way.

use rune::{Family, TextStyle};

/// The font files Lumen ships. `AppSpec::fonts` takes this.
pub static FILES: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/SofiaSans[wght].ttf"),
    include_bytes!("../../assets/fonts/SofiaSansCondensed[wght].ttf"),
    include_bytes!("../../assets/fonts/SofiaSansExtraCondensed[wght].ttf"),
];

/// Sans and mono family names for `AppSpec::families`.
pub const FAMILIES: (&str, &str) = ("Sofia Sans", "ui-monospace");

const TEXT: Family = Family::Sans;
const HEAD: Family = Family::Named("Sofia Sans Condensed");
const DISPLAY: Family = Family::Named("Sofia Sans Extra Condensed");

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

/// The title of a film, a series or an episode, under its picture or in a row.
pub const TILE: TextStyle = role(TEXT, 16.0, 600.0, 1.3, 0.0);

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

/// What a control says, on one line as tall as the type. By the control's size, from key caps
/// and hints at 12 to buttons across a room at 18.
pub const LABEL_XS: TextStyle = role(TEXT, 12.0, 500.0, 1.0, 0.0);
pub const LABEL_S: TextStyle = role(TEXT, 13.0, 500.0, 1.0, 0.0);
pub const LABEL_M: TextStyle = role(TEXT, 14.0, 500.0, 1.0, 0.0);
pub const LABEL_L: TextStyle = role(TEXT, 16.0, 500.0, 1.0, 0.0);
pub const LABEL_XL: TextStyle = role(TEXT, 18.0, 500.0, 1.0, 0.0);

/// A technical badge such as "4K", and the same across a room.
pub const BADGE: TextStyle = role(HEAD, 11.0, 700.0, 1.0, 0.04);
pub const BADGE_TV: TextStyle = role(HEAD, 14.0, 700.0, 1.0, 0.04);

const fn weight(style: TextStyle, weight: f32) -> TextStyle {
    TextStyle { weight, ..style }
}

/// A role that stands out: a button, what is selected, the part of a line that matters.
pub const fn strong(style: TextStyle) -> TextStyle {
    weight(style, 650.0)
}

/// A role between plain and [`strong`].
pub const fn medium(style: TextStyle) -> TextStyle {
    weight(style, 500.0)
}

/// A role as plain text.
pub const fn quiet(style: TextStyle) -> TextStyle {
    weight(style, 400.0)
}

/// A role on a line as tall as its type, for one line that is centred in something.
pub const fn tight(style: TextStyle) -> TextStyle {
    TextStyle {
        line_height: style.size,
        ..style
    }
}

/// A role in the width of the headings, where the usual one does not fit.
pub const fn condensed(style: TextStyle) -> TextStyle {
    TextStyle {
        family: HEAD,
        ..style
    }
}

/// A role for a code that is read out or typed off the screen.
pub const fn code(style: TextStyle) -> TextStyle {
    num(TextStyle {
        tracking: style.size * 0.04,
        ..style
    })
}

/// The name beside the mark, `size` points tall.
pub fn wordmark(size: f32) -> TextStyle {
    role(TEXT, size, 760.0, 1.0, -0.04).lh(size)
}

/// The title a placeholder poster carries, which grows with the poster.
pub fn lettering(size: f32) -> TextStyle {
    role(DISPLAY, size, 800.0, 0.88, 0.005).lh(size * 0.88)
}

/// Seconds inside a seek arrow. Three digits need the narrowest face.
pub fn seek_seconds(seconds: u8, tv: bool) -> TextStyle {
    let family = if seconds >= 100 { DISPLAY } else { HEAD };
    let size = if tv { 11. } else { 10. };
    role(family, size, 750., 1., 0.)
}

/// The initials in a circle `side` points across.
pub fn initials(side: f32) -> TextStyle {
    let size = (side * 0.36).max(STRONG.size);
    role(TEXT, size, 650.0, 1.0, 0.0).lh(size)
}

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
    ("tile", TILE),
    ("body-l", BODY_L),
    ("body", BODY),
    ("strong", STRONG),
    ("small", SMALL),
    ("caption", CAPTION),
    ("micro", MICRO),
    ("label-xs", LABEL_XS),
    ("label-s", LABEL_S),
    ("label-m", LABEL_M),
    ("label-l", LABEL_L),
    ("label-xl", LABEL_XL),
    ("badge", BADGE),
    ("badge-tv", BADGE_TV),
];

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// Whatever centres a line then centres its capitals, without a nudge in every view.
    #[test]
    fn the_fonts_have_their_capitals_in_the_middle_of_the_line() {
        for font in super::FILES {
            let number = |at: usize| i16::from_be_bytes([font[at], font[at + 1]]);
            let table = |tag: &[u8]| {
                let record = font[12..].chunks(16).find(|r| r.starts_with(tag)).unwrap();
                u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize
            };
            let (hhea, os2) = (table(b"hhea"), table(b"OS/2"));
            let capital = number(os2 + 88);
            for at in [hhea + 4, os2 + 68] {
                let middle = number(at) + number(at + 2);
                assert!(
                    (middle - capital).abs() <= 1,
                    "run scripts/center-fonts.py after replacing a font"
                );
            }
        }
    }

    #[test]
    fn views_take_their_type_from_the_roles() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut paths = Vec::new();
        sources(&root, &mut paths);
        let mut own = Vec::new();
        for path in paths.iter().filter(|path| !path.ends_with("ui/font.rs")) {
            let source = std::fs::read_to_string(path).unwrap();
            for (i, line) in source.lines().enumerate() {
                let makes = line.contains("TextStyle::new(")
                    || (line.contains("TextStyle {") && !line.contains("-> "))
                    || line.contains(".tracking(")
                    || line.contains(".family(");
                if makes {
                    own.push(format!("{}:{}", path.display(), i + 1));
                }
            }
        }
        assert!(own.is_empty(), "use a role of ui::font in {own:#?}");
    }
}
