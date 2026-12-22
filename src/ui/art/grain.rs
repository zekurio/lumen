//! Film grain: a small tile of noise, repeated over a large dark scrim to hide the banding of
//! its gradient.
//!
//! `art.js` builds its tile with an SVG turbulence filter and lays it on with
//! `mix-blend-mode: overlay`. Rune runs neither, so Lumen builds the tile here, once, from a
//! fixed seed. Each texel is white or black with an alpha that follows the noise, so it lifts
//! or darkens what lies under it as the overlay blend does.

use std::sync::LazyLock;

use rune::{El, Pixels, el};

/// Texels along each side of the tile.
const TEXELS: u32 = 256;
/// The tile's side in points. Two texels to a point, so a texel is one device pixel at 2×.
pub const TILE: f32 = 128.0;
/// The opacity `.k-grain` lays the tile on with.
pub const OPACITY: f32 = 0.16;
/// The noise reaches this alpha at its strongest, before [`OPACITY`].
const GAIN: f32 = 0.25;

/// The tile, built on first use and shared after that.
static PIXELS: LazyLock<Pixels> =
    LazyLock::new(|| Pixels::from_rgba(TEXELS, TEXELS, tile_rgba(TEXELS)));

/// Mixes an integer into 32 well spread bits.
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// White noise in `-1.0..1.0` at a lattice point, wrapped to `period` so the tile repeats.
fn lattice(x: u32, y: u32, period: u32, octave: u32) -> f32 {
    let i = (y % period) * period + (x % period);
    let bits = mix(i ^ mix(octave.wrapping_add(0x6b6f_726e)));
    (bits >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

/// Value noise with `cell` texels between lattice points, smoothly interpolated.
fn octave(x: u32, y: u32, n: u32, cell: u32, octave: u32) -> f32 {
    let period = n / cell;
    let (cx, cy) = (x / cell, y / cell);
    let fx = (x % cell) as f32 / cell as f32;
    let fy = (y % cell) as f32 / cell as f32;
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (smooth(fx), smooth(fy));
    let a = lattice(cx, cy, period, octave);
    let b = lattice(cx + 1, cy, period, octave);
    let c = lattice(cx, cy + 1, period, octave);
    let d = lattice(cx + 1, cy + 1, period, octave);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// The tile as straight-alpha RGBA, `n` texels square. Fine noise over a coarser octave, as
/// two octaves of fractal noise are.
pub fn tile_rgba(n: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let v = 0.65 * octave(x, y, n, 1, 0) + 0.35 * octave(x, y, n, 2, 1);
            let alpha = (v.abs() * GAIN).min(1.0);
            let shade = if v > 0.0 { 255 } else { 0 };
            rgba.extend_from_slice(&[shade, shade, shade, (alpha * 255.0).round() as u8]);
        }
    }
    rgba
}

/// The shared tile, for the test that checks it is built once.
#[cfg(test)]
pub fn pixels() -> &'static Pixels {
    &PIXELS
}

/// Film grain `w` by `h` points, at the kit's opacity. Lay it over a large dark scrim, never
/// over flat UI surfaces or a light theme's hero, where it looks like dirt. It ignores the pointer and is hidden from assistive technology.
pub fn grain(w: f32, h: f32) -> El {
    el().size(w, h)
        .pixels_tile(&PIXELS, [TILE, TILE])
        .opacity(OPACITY)
        .inert()
        .a11y_hidden()
}

/// The grain at full strength, each texel drawn `zoom` times larger and crisp, so its texture
/// can be judged. For the gallery.
#[cfg(any(debug_assertions, test))]
pub fn enlarged(w: f32, h: f32, zoom: f32) -> El {
    el().size(w, h)
        .pixels_tile(&PIXELS, [TILE * zoom, TILE * zoom])
        .image_filter(rune::ImageFilter::Nearest)
        .inert()
        .a11y_hidden()
}
