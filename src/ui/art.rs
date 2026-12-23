//! Artwork: placeholder pictures drawn from a title, scrims and film grain. Everything Lumen
//! paints where a picture goes, until real artwork arrives from a server.
//!
//! [`placeholder`] ports `paint` from `design/art.js`. The seed picks one of six scenes, three
//! hues and where the light sits, and the same seed always draws the same picture as on the
//! design boards. Each CSS background layer becomes one gradient on its own box, stacked in
//! paint order.

use std::f32::consts::PI;

use rune::{Color, El, TextCase, TextStyle, col, el, text};

use crate::theme::Theme;
use crate::ui::font;
use crate::ui::picture::Picture;

pub mod grain;
pub mod halftone;
pub mod scrim;
pub mod seed;

pub use grain::grain;
use seed::Plan;

/// `art.js`'s `o()`: an OKLCH colour with the hue wrapped into `0..360` and rounded to a tenth
/// of a degree, as the CSS it writes is.
fn o(l: f32, c: f32, h: f64) -> Color {
    let h = (h.rem_euclid(360.0) * 10.0).round() / 10.0;
    rune::oklch(l, c, h as f32)
}

/// `o()` with alpha.
fn oa(l: f32, c: f32, h: f64, a: f32) -> Color {
    o(l, c, h).alpha(a)
}

/// CSS degrees to the radians Rune's gradients take. Both measure from "to top", clockwise.
fn deg(d: f64) -> f32 {
    d.to_radians() as f32
}

/// The radius of a CSS `circle` with no size: centre to the farthest corner.
fn farthest_corner(w: f32, h: f32, cx: f32, cy: f32) -> f32 {
    let dx = cx.max(1.0 - cx) * w;
    let dy = cy.max(1.0 - cy) * h;
    dx.hypot(dy)
}

/// One background layer: a box the size of the picture, placed over the ones before it.
fn layer(w: f32, h: f32) -> El {
    el().size(w, h).absolute(0.0, 0.0)
}

/// The background layers of a plan, bottom first.
fn layers(p: &Plan, w: f32, h: f32) -> Vec<El> {
    let (x, y) = ((p.x / 100.0) as f32, (p.y / 100.0) as f32);
    let clear = Color::TRANSPARENT;
    match p.kind {
        // Dusk: a sun over a horizon.
        0 => {
            let sky = layer(w, h).linear_gradient(
                PI,
                [
                    (0.0, o(0.3, 0.09, p.h1)),
                    (0.58, o(0.6, 0.14, p.h2)),
                    (0.583, o(0.16, 0.04, p.h1)),
                    (1.0, o(0.09, 0.02, p.h1)),
                ],
            );
            let cy = y + 0.14;
            let sun = layer(w, h).radial_gradient(
                [x, cy],
                farthest_corner(w, h, x, cy),
                [
                    (0.0, o(0.9, 0.11, p.h2)),
                    (0.07, o(0.9, 0.11, p.h2)),
                    (0.075, oa(0.78, 0.15, p.h2, 0.5)),
                    (0.30, clear),
                ],
            );
            vec![sky, sun]
        }
        // A lit figure in the dark.
        1 => {
            let dark = layer(w, h)
                .linear_gradient(PI, [(0.0, o(0.14, 0.04, p.h1)), (1.0, o(0.08, 0.02, p.h1))]);
            let figure = layer(w, h).radial_gradient(
                [x, y + 0.16],
                [0.34 * w, 0.46 * h],
                [
                    (0.0, o(0.8, 0.12, p.h2)),
                    (0.55, o(0.42, 0.13, p.h1)),
                    (1.0, clear),
                ],
            );
            vec![dark, figure]
        }
        // Hard diagonal light.
        2 => {
            let (a, b, c) = (
                o(0.16, 0.05, p.h1),
                o(0.58, 0.16, p.h2),
                o(0.84, 0.09, p.h3),
            );
            vec![layer(w, h).linear_gradient(
                deg(p.angles[0]),
                [
                    (0.0, a),
                    (0.36, a),
                    (0.362, b),
                    (0.61, b),
                    (0.612, c),
                    (1.0, c),
                ],
            )]
        }
        // Hills in haze, the nearest last.
        3 => {
            let haze = layer(w, h)
                .linear_gradient(PI, [(0.0, o(0.5, 0.1, p.h2)), (1.0, o(0.82, 0.08, p.h3))]);
            let hill = |cx: f32, cy: f32, rx: f32, ry: f32, color: Color| {
                layer(w, h).radial_gradient(
                    [cx, cy],
                    [rx * w, ry * h],
                    [(0.0, color), (0.60, color), (0.604, clear)],
                )
            };
            vec![
                haze,
                hill(x, 1.0, 1.2, 0.44, o(0.4, 0.08, p.h2)),
                hill(x + 0.3, 1.08, 1.1, 0.52, o(0.24, 0.06, p.h1)),
                hill(x - 0.2, 1.12, 1.3, 0.62, o(0.12, 0.03, p.h1)),
            ]
        }
        // Window blinds: slats in front of a warm light.
        4 => {
            let light = layer(w, h).linear_gradient(
                deg(p.angles[1]),
                [(0.0, o(0.75, 0.13, p.h2)), (0.7, o(0.3, 0.1, p.h1))],
            );
            // `repeating-linear-gradient(transparent 0 9%, slat 9% 12%)`: a slat every 12% of
            // the gradient line. Rune has no repeating gradient and 16 stops to a layer, so
            // two layers carry four slats each.
            let slat = oa(0.1, 0.03, p.h1, 0.75);
            let slats = |first: usize| {
                let stops: Vec<(f32, Color)> = (first..first + 4)
                    .flat_map(|k| {
                        let start = 0.12 * k as f32 + 0.09;
                        let end = start + 0.03;
                        [(start, clear), (start, slat), (end, slat), (end, clear)]
                    })
                    .filter(|(at, _)| *at <= 1.0)
                    .collect();
                layer(w, h).linear_gradient(deg(p.angles[0]), stops)
            };
            vec![light, slats(0), slats(4)]
        }
        // One big disc.
        _ => {
            let field = layer(w, h).linear_gradient(
                deg(p.angles[0]),
                [(0.0, o(0.7, 0.14, p.h2)), (1.0, o(0.86, 0.1, p.h3))],
            );
            let cy = y + 0.10;
            let disc = layer(w, h).radial_gradient(
                [x, cy],
                farthest_corner(w, h, x, cy),
                [
                    (0.0, o(0.22, 0.07, p.h1)),
                    (0.26, o(0.22, 0.07, p.h1)),
                    (0.263, clear),
                ],
            );
            vec![field, disc]
        }
    }
}

/// The lettering a poster carries, `.art-title`: display type at 17% of the width, in
/// capitals, inset 8% from the sides and 9% from the bottom, or from the top.
fn lettering(p: &Plan, title: &str, w: f32, h: f32) -> El {
    let size = 0.17 * w;
    let style = TextStyle::new(size, 800.0)
        .family(font::DISPLAY)
        .lh(size * 0.88)
        .tracking(size * 0.005);
    let ink = if p.dark {
        rune::oklch(0.14, 0.02, 60.0)
    } else {
        rune::oklch(0.97, 0.02, 90.0)
    };
    let words = text(title.to_owned())
        .font(style)
        .text_case(TextCase::Uppercase)
        .color(ink)
        .wrap()
        .w(0.84 * w);
    let frame = col()
        .size(w, h)
        .absolute(0.0, 0.0)
        .px(0.08 * w)
        .py(0.09 * w)
        .child(words);
    if p.top {
        frame.justify_start()
    } else {
        frame.justify_end()
    }
}

/// A placeholder picture `w` by `h` points, drawn from the picture's seed. `picture.scene`
/// forces one of the six scenes and `picture.title` sets lettering into it, as a poster
/// carries its title. The caller rounds and clips it.
pub fn placeholder(_t: &Theme, picture: &Picture, w: f32, h: f32) -> El {
    let plan = Plan::new(&picture.seed, picture.scene);
    let plan = if picture.low { plan.low() } else { plan };
    let mut picture_el = el().size(w, h).children(layers(&plan, w, h)).a11y_hidden();
    if let Some(title) = &picture.title {
        let title = if title.is_empty() {
            &picture.seed
        } else {
            title
        };
        // Only the lettering. A tile puts its buttons in the picture, and they take presses.
        picture_el = picture_el.child(lettering(&plan, title, w, h).inert());
    }
    picture_el
}

#[cfg(any(debug_assertions, test))]
mod gallery;
#[cfg(any(debug_assertions, test))]
pub use gallery::{gallery, gallery_setup};

#[cfg(test)]
mod tests;
