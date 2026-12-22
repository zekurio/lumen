//! The progress bar under a tile or across a row. The played part is the accent, also over
//! artwork: it is the one themed colour allowed on a picture.

use rune::{Color, El, el};

use crate::theme::{Theme, tok::radius, tok::space};
use crate::ui::kit;

/// The rail over artwork, whatever the theme.
fn pane() -> Color {
    Color::WHITE.alpha(0.26)
}

/// A 3 point bar, `fraction` of it played. It fills the width it is given.
pub fn progress(t: &Theme, fraction: f32) -> El {
    track(t, fraction, 3., pane())
}

/// The same bar beside the words on a hero.
pub fn on_hero(t: &Theme, fraction: f32) -> El {
    track(t, fraction, 3., hero_rail(t))
}

/// The more prominent position indicator next to the time remaining on Home.
pub fn timeline(t: &Theme, fraction: f32) -> El {
    track(t, fraction, 5., hero_rail(t))
}

/// White would vanish on the pale ground of a light hero.
fn hero_rail(t: &Theme) -> Color {
    if t.dark { pane() } else { t.line_2 }
}

fn track(t: &Theme, fraction: f32, height: f32, rail: Color) -> El {
    let fraction = fraction.clamp(0.0, 1.0);
    el().h(height)
        .w_full()
        .radius(radius::FULL)
        .fill(rail)
        .clip_rounded(radius::FULL)
        .role("progressbar")
        .range_value(f64::from(fraction), 0.0, 1.0)
        .child(
            el().h(height)
                .w_frac(fraction)
                .radius(radius::FULL)
                .fill(t.accent)
                .a11y_hidden(),
        )
}

#[cfg(any(debug_assertions, test))]
pub fn gallery(t: &Theme) -> El {
    let bar = |fraction: f32| {
        el().w(160.0)
            .padding(space::S3)
            .radius(radius::R2)
            .fill(t.ink)
            .child(progress(t, fraction))
    };
    kit::specimen(
        t,
        "Progress",
        kit::samples([bar(0.0), bar(0.35).key("progress-35"), bar(0.8), bar(1.0)]),
    )
}
