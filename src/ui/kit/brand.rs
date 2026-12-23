//! A 28-unit radius disc, centred at (32, 32), split by two parallel gaps.
//! The three bands share a view box so the loader can pulse them independently.

use rune::{Color, Cx, Cycle, El, Icon, TextStyle, el, icon, row, text};

use crate::theme::{self, Theme, tok::space};
use crate::ui::font;

static BEAMS: [Icon; 3] = [
    Icon::svg(
        "lumen-beam-1",
        r##"<svg viewBox="0 0 64 64"><path fill="currentColor" d="M4.003 32.428A28 28 0 0 1 52.569 13.002Z"/></svg>"##,
    ),
    Icon::svg(
        "lumen-beam-2",
        r##"<svg viewBox="0 0 64 64"><path fill="currentColor" d="M4.337 36.334L55.020 16.060A28 28 0 0 1 59.663 27.666L8.980 47.940A28 28 0 0 1 4.337 36.334Z"/></svg>"##,
    ),
    Icon::svg(
        "lumen-beam-3",
        r##"<svg viewBox="0 0 64 64"><path fill="currentColor" d="M59.997 31.572A28 28 0 0 1 11.431 50.998Z"/></svg>"##,
    ),
];

fn rays(tones: [Color; 3], size: f32) -> impl Iterator<Item = El> {
    BEAMS.iter().zip(tones).map(move |(beam, tone)| {
        icon(beam, size)
            .color(tone)
            .absolute(0., 0.)
            .test_id("light-beam")
            .a11y_hidden()
    })
}

fn mark_in(tones: [Color; 3], size: f32) -> El {
    el().size(size, size)
        .role("image")
        .label(crate::NAME)
        .children(rays(tones, size))
}

pub fn mark(t: &Theme, size: f32) -> El {
    mark_in([t.beam_1, t.beam_2, t.beam_3], size)
}

fn word(ink: Color, size: f32) -> El {
    text(crate::NAME)
        .font(
            TextStyle::new(size, 760.)
                .family(font::TEXT)
                .lh(size)
                .tracking(-0.04 * size),
        )
        .color(ink)
        // Centre the visible cap height against the disc.
        .offset(0., size * 0.025)
}

pub fn wordmark(t: &Theme, size: f32) -> El {
    word(t.fg, size)
}

/// Default projector-light mark beside the wordmark in the active theme's ink.
pub fn lockup(t: &Theme, size: f32) -> El {
    row()
        .h(size)
        .items_center()
        .gap(size * 0.22)
        .role("image")
        .label(crate::NAME)
        .child(mark_in(theme::projector_light(), size).a11y_hidden())
        .child(word(t.fg, size * 0.96).a11y_hidden())
}

/// Use the launcher colours on the dark About banner.
pub fn lockup_on_art(t: &Theme, size: f32) -> El {
    row()
        .h(size)
        .items_center()
        .gap(size * 0.18)
        .role("image")
        .label(crate::NAME)
        .child(mark_in(theme::projector_light(), size).a11y_hidden())
        .child(word(t.on_ink, size * 1.08).a11y_hidden())
}

/// Pulse each beam in turn, or keep the complete mark still at full strength.
pub fn loader<S>(t: &Theme, cx: &Cx<S>, size: f32) -> El {
    let still = cx.is_reduced_motion();
    el().size(size, size)
        .role("progressbar")
        .label(crate::i18n::tr("common.loading"))
        .children(
            rays([t.beam_1, t.beam_2, t.beam_3], size)
                .enumerate()
                .map(|(i, beam)| {
                    if still {
                        beam
                    } else {
                        beam.cycle(Cycle {
                            period: 1.2,
                            phase: i as f32 / 3.,
                            stops: &[(0., 0.4), (0.12, 1.), (0.42, 0.4), (1., 0.4)],
                            still: 1.,
                            fps: 30.,
                        })
                    }
                }),
        )
}

/// Keep the cast and crew in their original spelling. A wrapping line of
/// names starts under the first name, leaving the job column easy to scan.
pub fn billing(
    t: &Theme,
    credits: impl IntoIterator<Item = (&'static str, String)>,
    on_art: bool,
) -> El {
    let (label, ink) = if on_art {
        (t.on_ink_2, t.on_ink)
    } else {
        (t.fg_3, t.fg)
    };
    let style = TextStyle::new(15., 500.).family(font::TEXT).lh(22.);
    rune::col()
        .w_full()
        .gap(space::S1)
        .children(credits.into_iter().map(|(job, names)| {
            row()
                .w_full()
                .items_start()
                .gap(space::S3)
                .child(text(job).w(108.).font(style).color(label))
                .child(
                    text(names)
                        .font(style)
                        .color(ink)
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .wrap(),
                )
        }))
}

#[cfg(any(debug_assertions, test))]
mod gallery;

#[cfg(any(debug_assertions, test))]
pub use gallery::gallery;

#[cfg(test)]
mod tests;
