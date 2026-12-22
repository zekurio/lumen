//! Scrims: the gradients laid over artwork so text and controls on it read. Each one is
//! named after where it is used and carries the stops from `design/src/layouts.html` and
//! `design/kit.css`. The ones on a hero fade into [`Theme::hero`]'s ground, which is the page's
//! own colour in a light theme. The rest take the fixed night roles in every theme.
//!
//! Every scrim is an overlay `w` by `h` points that ignores the pointer and is hidden from
//! assistive technology. Place it over the picture with `.absolute(..)`. Lay
//! [`with_grain`] on the large ones.

use std::f32::consts::{FRAC_PI_2, PI};

use rune::{Color, El, el};

use crate::theme::Theme;

use super::grain::grain;

/// CSS `to top`.
const UP: f32 = 0.0;
/// CSS `to right`.
const RIGHT: f32 = FRAC_PI_2;
/// CSS `to bottom`, the default.
const DOWN: f32 = PI;

/// A layer of a scrim: one gradient over the whole box.
fn layer(w: f32, h: f32, angle: f32, stops: &[(f32, Color)]) -> El {
    el().size(w, h).linear_gradient(angle, stops)
}

/// Gradients stacked in paint order, the first at the bottom. CSS lists them the other way.
fn stack(w: f32, h: f32, layers: impl IntoIterator<Item = (f32, Vec<(f32, Color)>)>) -> El {
    let mut layers = layers.into_iter();
    let (angle, stops) = layers.next().expect("a scrim has a layer");
    layer(w, h, angle, &stops)
        .children(layers.map(|(angle, stops)| layer(w, h, angle, &stops).absolute(0.0, 0.0)))
        .inert()
        .a11y_hidden()
}

/// Opacities of a light theme's ground, as `(position, alpha)`. White over a dark picture turns
/// grey long before black over a bright one stops reading, so these hold longer under the words
/// than the night stops and ease out at both ends.
mod light {
    /// From the left, on every hero.
    pub const SIDE: &[(f32, f32)] = &[
        (0.0, 0.94),
        (0.28, 0.86),
        (0.44, 0.66),
        (0.58, 0.36),
        (0.72, 0.10),
        (0.84, 0.0),
    ];
    /// From the bottom, on Home.
    pub const HOME: &[(f32, f32)] = &[
        (0.0, 1.0),
        (0.10, 0.88),
        (0.24, 0.56),
        (0.40, 0.22),
        (0.58, 0.0),
    ];
    /// From the bottom, on a detail page. The first part is opaque, as in the night stops.
    pub const DETAIL: &[(f32, f32)] = &[
        (0.0, 1.0),
        (0.08, 1.0),
        (0.20, 0.80),
        (0.34, 0.46),
        (0.50, 0.16),
        (0.66, 0.0),
    ];
    /// From the top, under the header.
    pub const HEADER: &[(f32, f32)] = &[(0.0, 0.90), (0.45, 0.74), (0.72, 0.32), (1.0, 0.0)];
}

/// `stops` in the page's own colour.
fn wash(t: &Theme, stops: &[(f32, f32)]) -> Vec<(f32, Color)> {
    stops.iter().map(|&(at, a)| (at, t.bg.alpha(a))).collect()
}

/// Lays film grain over a scrim. Use it on the large ones: heroes and the player.
pub fn with_grain(scrim: El, w: f32, h: f32) -> El {
    scrim.child(grain(w, h).absolute(0.0, 0.0))
}

/// Over the backdrop on Home: shaded from the left for the title, and from the bottom for the
/// shelves that start under it. `.sh-scrim`.
pub fn home_hero(t: &Theme, w: f32, h: f32) -> El {
    if !t.dark {
        let layers = [(UP, wash(t, light::HOME)), (RIGHT, wash(t, light::SIDE))];
        return stack(w, h, layers);
    }
    let ink = |a: f32| t.ink.alpha(a);
    stack(
        w,
        h,
        [
            (UP, vec![(0.0, t.ink), (0.14, ink(0.72)), (0.56, ink(0.0))]),
            (
                RIGHT,
                vec![(0.0, ink(0.9)), (0.30, ink(0.6)), (0.68, ink(0.0))],
            ),
        ],
    )
}

/// End the picture and side shade inside the opaque bottom of the fade. At fractional
/// scroll offsets a shared edge lets one row of the picture show through the fade.
pub const DETAIL_INSET: f32 = 2.;

/// Over the backdrop of a detail page. `.sc-hero-scrim`.
pub fn detail_hero(t: &Theme, w: f32, h: f32) -> El {
    let ink = |a: f32| t.ink.alpha(a);
    let (side, up) = if t.dark {
        (
            vec![(0., ink(0.86)), (0.34, ink(0.55)), (0.62, ink(0.))],
            vec![
                (0., t.bg),
                (0.08, t.ink),
                (0.32, ink(0.62)),
                (0.64, ink(0.)),
            ],
        )
    } else {
        (wash(t, light::SIDE), wash(t, light::DETAIL))
    };
    let shade = layer(w, h - DETAIL_INSET, RIGHT, &side);
    let fade = layer(w, h, UP, &up);
    shade.child(fade.absolute(0., 0.)).inert().a11y_hidden()
}

/// Under the header where it lies over a hero. `.k-header.over-art`.
pub fn header(t: &Theme, w: f32, h: f32) -> El {
    if !t.dark {
        return stack(w, h, [(DOWN, wash(t, light::HEADER))]);
    }
    stack(
        w,
        h,
        // Hold the shade through the control centres, then let it fall
        // away below the bar. A white part of a poster can sit under any icon.
        [(
            DOWN,
            vec![
                (0., t.ink.alpha(0.80)),
                (0.32, t.ink.alpha(0.64)),
                (1., t.ink.alpha(0.)),
            ],
        )],
    )
}

/// Over the lower part of a tile, under the play button and badges a hovered tile reveals.
/// The board lays it over the bottom 60% of the picture. `.sc-reveal`.
pub fn tile_bottom(t: &Theme, w: f32, h: f32) -> El {
    let ink = |a: f32| t.ink.alpha(a);
    stack(
        w,
        h,
        [(
            UP,
            vec![
                (0.0, ink(0.97)),
                (0.34, ink(0.94)),
                (0.62, ink(0.7)),
                (1.0, ink(0.0)),
            ],
        )],
    )
}

/// Along the top of the player, under the back button and the title. 168 points tall on the
/// board. `.sc-ptop`.
pub fn player_top(t: &Theme, w: f32, h: f32) -> El {
    let ink = |a: f32| t.ink.alpha(a);
    stack(
        w,
        h,
        [(
            DOWN,
            vec![
                (0.0, ink(0.85)),
                (0.38, ink(0.42)),
                (0.70, ink(0.12)),
                (1.0, ink(0.0)),
            ],
        )],
    )
}

/// Along the bottom of the player, under the seek bar and the transport. `.player .bar`.
pub fn player_bottom(t: &Theme, w: f32, h: f32) -> El {
    stack(
        w,
        h,
        [(
            DOWN,
            vec![(0.0, t.ink.alpha(0.0)), (1.0, t.ink.alpha(0.88))],
        )],
    )
}

/// Over the picture beside the sign-in form, under the server's name. `.si-art .scrim`.
pub fn sign_in(t: &Theme, w: f32, h: f32) -> El {
    let ink = |a: f32| t.ink.alpha(a);
    stack(
        w,
        h,
        [(UP, vec![(0.0, t.ink), (0.42, ink(0.55)), (1.0, ink(0.2))])],
    )
}

/// Over the small hero in a theme's preview card in Settings. Its bottom melts into the
/// window background as the detail hero does. `.sc-mini .mhero .scr`.
pub fn theme_preview(t: &Theme, w: f32, h: f32) -> El {
    let ground = t.hero().bg;
    stack(
        w,
        h,
        [(
            UP,
            vec![
                (0.0, t.bg),
                (0.40, ground.alpha(0.75)),
                (0.85, ground.alpha(0.0)),
            ],
        )],
    )
}

/// The scrim the kit board compares with and without grain: dark from the left and from the
/// bottom. `.grainpair .scrim`.
#[cfg(any(debug_assertions, test))]
pub fn sample(t: &Theme, w: f32, h: f32) -> El {
    let ink = |a: f32| t.ink.alpha(a);
    stack(
        w,
        h,
        [
            (UP, vec![(0.0, t.ink), (0.60, ink(0.0))]),
            (
                RIGHT,
                vec![
                    (0.0, t.ink),
                    (0.35, ink(0.86)),
                    (0.75, ink(0.2)),
                    (1.0, ink(0.0)),
                ],
            ),
        ],
    )
}
