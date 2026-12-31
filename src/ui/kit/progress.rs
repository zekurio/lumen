//! The progress bar under a tile or across a row. The played part is the accent, also over
//! artwork: it is the one themed colour allowed on a picture.

use rune::{Color, Cycle, DotCycle, DotCycleDot, El, el};

use crate::theme::{Theme, tok::radius};

/// One ring with a clockwise pulse. Rune holds the dots still under reduced motion.
pub fn loader(t: &Theme, size: f32) -> El {
    const fn dot(x: f32, y: f32, index: u8) -> DotCycleDot {
        DotCycleDot {
            x: x - 1.5,
            y: y - 1.5,
            size: 3.,
            radius: 1.5,
            still: 1.,
            cycle: Some(Cycle {
                period: 1.,
                phase: index as f32 / 8.,
                stops: &[(0., 1.), (0.65, 0.2), (0.875, 0.2), (1., 1.)],
                still: 1.,
                fps: 30.,
            }),
        }
    }

    const DOTS: &[DotCycleDot] = &[
        dot(8., 2., 0),
        dot(12.24, 3.76, 1),
        dot(14., 8., 2),
        dot(12.24, 12.24, 3),
        dot(8., 14., 4),
        dot(3.76, 12.24, 5),
        dot(2., 8., 6),
        dot(3.76, 3.76, 7),
    ];

    el().size(size, size)
        .role("progressbar")
        .label(crate::i18n::tr("common.loading"))
        .dot_cycle(DotCycle {
            view: 16.,
            color: t.accent_text,
            fps: 30.,
            essential: false,
            dots: DOTS,
        })
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::State;
    use rune::{Cx, Env, Runtime};

    #[test]
    fn the_loader_only_animates_when_motion_is_enabled() {
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            loader(&s.theme(cx.system_dark()), 16.)
        }
        for reduced in [false, true] {
            let mut rt = Runtime::new(State::default(), view, (32., 32.), Env::default());
            rt.set_system_reduced_motion(reduced);
            rt.frame(0.);
            assert_eq!(rt.wake_deadline().is_some(), !reduced);
        }
    }
}
