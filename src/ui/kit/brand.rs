//! The mark: the ear in the theme's three tones, the wordmark, the grain, the loader and the
//! billing block.
//!
//! The ear is six tilted pills, a right column and its mirror half a row lower, on the 64 unit
//! grid of `design/logo/final/build.py`. Each pill is its own icon on one shared viewBox, so
//! every pill takes its own colour and the whole ear rasterises as crisp vectors at any size.
//! Below 24 points the ear switches to the small cut: four thicker pills in the lightest and
//! darkest tone.

use rune::{Color, Cx, Cycle, El, Icon, TextStyle, el, icon, row, text};

use crate::theme::{Theme, tok::radius};
use crate::ui::{font, icons};

/// The pill's tilt from horizontal, in degrees.
pub const TILT: f32 = 38.0;

/// The size from which the ear draws all six pills. Smaller ears take the small cut.
pub const FULL_FROM: f32 = 24.0;

/// The square of the 64 unit grid that holds the ear: centred on 32, as tall as the full cut.
const VIEW: f32 = 46.5;

macro_rules! pill {
    ($name:literal, $rect:literal) => {
        Icon::svg(
            $name,
            concat!(
                r#"<svg viewBox="8.75 8.75 46.5 46.5"><rect "#,
                $rect,
                r#" fill="currentColor"/></svg>"#
            ),
        )
    };
}

/// The full cut, top to bottom, right pill before its mirror. Geometry from `fragments.json`.
static FULL: [Icon; 6] = [
    pill!(
        "ear-1r",
        r#"x="30.68" y="14.25" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 17.75)""#
    ),
    pill!(
        "ear-1l",
        r#"x="13.32" y="19.95" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 23.45)""#
    ),
    pill!(
        "ear-2r",
        r#"x="30.68" y="25.65" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 29.15)""#
    ),
    pill!(
        "ear-2l",
        r#"x="13.32" y="31.35" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 34.85)""#
    ),
    pill!(
        "ear-3r",
        r#"x="30.68" y="37.05" width="20" height="7" rx="3.5" transform="rotate(-38 40.68 40.55)""#
    ),
    pill!(
        "ear-3l",
        r#"x="13.32" y="42.75" width="20" height="7" rx="3.5" transform="rotate(-142 23.32 46.25)""#
    ),
];

/// The small cut: two rows of thicker pills.
static SMALL: [Icon; 4] = [
    pill!(
        "ear-s1r",
        r#"x="30.87" y="15.38" width="22" height="10" rx="5" transform="rotate(-38 41.87 20.38)""#
    ),
    pill!(
        "ear-s1l",
        r#"x="11.13" y="23.12" width="22" height="10" rx="5" transform="rotate(-142 22.13 28.12)""#
    ),
    pill!(
        "ear-s2r",
        r#"x="30.87" y="30.88" width="22" height="10" rx="5" transform="rotate(-38 41.87 35.88)""#
    ),
    pill!(
        "ear-s2l",
        r#"x="11.13" y="38.62" width="22" height="10" rx="5" transform="rotate(-142 22.13 43.62)""#
    ),
];

/// Which drawing of the ear a size takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Six pills in three tones.
    Full,
    /// Four thicker pills in the first and third tone.
    Small,
}

impl Cut {
    /// The cut the logo board gives an ear `size` points tall.
    pub fn of(size: f32) -> Cut {
        if size >= FULL_FROM {
            Cut::Full
        } else {
            Cut::Small
        }
    }
}

/// The app icon's fixed tones, light to dark: Weizen, Karamell, Rinde. Only for places that
/// show the app icon itself. Everywhere else the ear follows the theme.
pub fn wheat() -> [Color; 3] {
    [
        Color::srgb(0xE6B866),
        Color::srgb(0xC4803A),
        Color::srgb(0x8C5024),
    ]
}

/// The ear in three given tones, light to dark, in a `size` by `size` box.
fn ear_in(tones: [Color; 3], size: f32) -> El {
    ear_cut(tones, size, Cut::of(size))
}

/// The ear in a given cut, whatever the size would pick.
fn ear_cut(tones: [Color; 3], size: f32, cut: Cut) -> El {
    let pill = |i: &'static Icon, c: Color| {
        icon(i, size)
            .color(c)
            .absolute(0.0, 0.0)
            .test_id("ear-pill")
    };
    let pills: Vec<El> = match cut {
        Cut::Full => FULL
            .iter()
            .enumerate()
            .map(|(n, i)| pill(i, tones[n / 2]))
            .collect(),
        Cut::Small => SMALL
            .iter()
            .enumerate()
            .map(|(n, i)| pill(i, tones[if n < 2 { 0 } else { 2 }]))
            .collect(),
    };
    el().size(size, size)
        .role("image")
        .label("korn")
        .children(pills)
}

/// korn's ear in the theme's three tones, `size` points square. The header, the start page and
/// anything that stands for the app inside it use this one.
pub fn ear(t: &Theme, size: f32) -> El {
    ear_in([t.ear_1, t.ear_2, t.ear_3], size)
}

/// The ear in one colour: the tray, a symbolic icon, a place where three tones would be noise.
pub fn ear_mono(color: Color, size: f32) -> El {
    ear_in([color; 3], size)
}

/// The ear in the app icon's fixed wheat tones, for places that show the app icon, such as an
/// about page.
pub fn ear_wheat(size: f32) -> El {
    ear_in(wheat(), size)
}

/// Units of the 64 grid per point for an ear `size` points square.
fn unit(size: f32) -> f32 {
    size / VIEW
}

/// The wordmark's type at `size` points: Extra Condensed 800, tracked as `build.py` sets it.
/// The logo's outlines are set from the advance widths alone, so kerning is off.
fn word_style(size: f32) -> TextStyle {
    TextStyle::new(size, 800.0)
        .family(font::DISPLAY)
        .lh(size)
        .tracking(size * 0.014)
        .features("'kern' 0")
}

/// "korn" set as the logo sets it, `size` points to the em. `.k-wordmark` is 22.
pub fn wordmark(t: &Theme, size: f32) -> El {
    text("korn").font(word_style(size)).color(t.fg)
}

/// The ear and the wordmark side by side, with the logo board's spacing. `size` is the ear's.
pub fn lockup(t: &Theme, size: f32) -> El {
    lockup_of(ear(t, size), t.fg, size)
}

/// The lockup in one colour, for the tray and anywhere the tones cannot be used.
pub fn lockup_mono(color: Color, size: f32) -> El {
    lockup_of(ear_mono(color, size), color, size)
}

fn lockup_of(ear: El, ink: Color, size: f32) -> El {
    // In `korn-lockup.svg` the type is 64 units to the em, its pen starts 10.75 units right of
    // the ear's box and its baseline sits 44.75 units below the box's top. The font's ascent is
    // 0.9 em and its descent 0.3, so a line box one em tall puts the baseline 0.8 em down.
    let u = unit(size);
    let em = 64.0 * u;
    row()
        .h(size)
        .items_start()
        .role("image")
        .label("korn")
        .child(ear.a11y_hidden())
        .child(
            text("korn")
                .font(word_style(em))
                .color(ink)
                .ml(10.75 * u)
                .offset(0.0, 44.75 * u - 0.8 * em)
                .a11y_hidden(),
        )
}

/// One grain drawn with Rune's shapes: a rounded box turned 38 degrees.
fn grain_shape(color: Color, size: f32) -> El {
    // The proportions of `icons::KERNEL`: 19 by 9 on a 24 grid.
    let (l, h) = (size * 19.0 / 24.0, size * 9.0 / 24.0);
    el().size(size, size).child(
        el().size(l, h)
            .radius(radius::FULL)
            .fill(color)
            .rotate(-TILT.to_radians())
            .absolute((size - l) / 2.0, (size - h) / 2.0),
    )
}

/// The single tilted pill, `size` points square: the watched mark on a tile and the loader.
/// Drawn from `icons::KERNEL`, which is crisper than a turned box at 8 to 14 points.
pub fn grain(color: Color, size: f32) -> El {
    icon(&icons::KERNEL, size).color(color)
}

/// How long the loader takes for all three grains to light once, in seconds.
pub const LOADER_PERIOD: f32 = 1.2;

/// One grain's opacity through a loader period: dim, a quick rise, a slower fall.
const LOADER_STOPS: &[(f32, f32)] = &[(0.0, 0.4), (0.12, 1.0), (0.42, 0.4), (1.0, 0.4)];

/// The loading mark: three grains in the ear's tones that light up in turn. `size` is one
/// grain's. With reduced motion the grains stand still at full strength.
pub fn loader<S>(t: &Theme, cx: &Cx<S>, size: f32) -> El {
    let still = cx.is_reduced_motion();
    let tones = [t.ear_1, t.ear_2, t.ear_3];
    row()
        .gap(2.0)
        .role("progressbar")
        .label("Loading")
        .children(tones.into_iter().enumerate().map(|(n, c)| {
            let g = grain(c, size).test_id("loader-grain");
            if still {
                g
            } else {
                g.cycle(Cycle {
                    period: LOADER_PERIOD,
                    phase: n as f32 / 3.0,
                    stops: LOADER_STOPS,
                    still: 1.0,
                    fps: 30.0,
                })
            }
        }))
}

const BILLING_LEADING: f32 = 1.12;

fn billing_style(size: f32, weight: f32, tracking_em: f32) -> TextStyle {
    TextStyle::new(size, weight)
        .family(font::DISPLAY)
        .lh(size * BILLING_LEADING)
        .tracking(size * tracking_em)
        .features("'case' 1")
}

/// A film poster's billing block: credits in condensed capitals, each job small and its names
/// larger, wrapping as a paragraph. Give it `(job, name)` pairs in billing order. A job with
/// several names repeats in the pairs and prints once. `on_art` sets it in the night colours
/// for a place over artwork. It is the one place korn sets capitals.
pub fn billing(t: &Theme, credits: &[(&str, &str)], on_art: bool) -> El {
    let (job_ink, name_ink) = if on_art {
        (t.on_ink_2, t.on_ink)
    } else {
        (t.fg_3, t.fg)
    };
    let job_style = billing_style(12.0, 400.0, 0.05);
    let name_style = billing_style(20.0, 600.0, 0.012);
    // A job and its names stay on one line, as the spans of `.k-billing` have no break
    // between them. The block wraps between jobs.
    let mut groups: Vec<El> = Vec::new();
    let mut last_job = None;
    for &(job, name) in credits {
        if last_job != Some(job) {
            groups.push(
                row().items_baseline().child(
                    text(job.to_uppercase())
                        .font(job_style)
                        .color(job_ink)
                        .label(job)
                        .mr(12.0 * 0.35),
                ),
            );
            last_job = Some(job);
        }
        let name = text(name.to_uppercase())
            .font(name_style)
            .color(name_ink)
            .label(name)
            .mr(20.0 * 0.7);
        if let Some(group) = groups.pop() {
            groups.push(group.child(name));
        }
    }
    row().w_full().flex_wrap().items_baseline().children(groups)
}

#[cfg(any(debug_assertions, test))]
mod gallery;

#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(test)]
mod tests;
