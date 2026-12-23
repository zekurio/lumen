//! Three ribbons of projector light printed on a 45° dot screen.

use std::sync::LazyLock;

use rune::{El, Pixels, SurfaceFit, el};

use crate::theme::{self, Theme};

#[derive(Clone, Copy)]
enum Sheet {
    Night,
    Paper,
    Banner,
}

static NIGHT: LazyLock<Pixels> = LazyLock::new(|| Sheet::Night.surface());
static PAPER: LazyLock<Pixels> = LazyLock::new(|| Sheet::Paper.surface());
static BANNER: LazyLock<Pixels> = LazyLock::new(|| Sheet::Banner.surface());

/// Publish into the mounted surfaces while Rune opens its window.
pub fn prepare() {
    LazyLock::force(&NIGHT);
    LazyLock::force(&PAPER);
}

pub fn backdrop(t: &Theme) -> El {
    el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
        .a11y_hidden()
        .fill(t.bg)
        .pixels_fit(if t.dark { &NIGHT } else { &PAPER }, SurfaceFit::Fill)
}

/// About always uses the night inks, even on a light settings page.
pub fn banner(t: &Theme, width: f32, height: f32) -> El {
    el().absolute(0., 0.)
        .size(width, height)
        .a11y_hidden()
        .fill(t.ink)
        .pixels_fit(&BANNER, SurfaceFit::Fill)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Sheet {
    fn size(self) -> (usize, usize) {
        match self {
            Self::Banner => (1196, 356),
            _ => (1596, 896),
        }
    }

    fn surface(self) -> Pixels {
        let pixels = Pixels::new();
        let target = pixels.clone();
        let print = move || {
            let (w, h) = self.size();
            target.replace(w as u32, h as u32, self.print());
        };
        if rune::is_headless() {
            print();
        } else {
            std::thread::spawn(print);
        }
        pixels
    }

    fn print(self) -> Vec<u8> {
        let (w, h) = self.size();
        let mut rgba = vec![0; w * h * 4];
        let [cream, amber, coral] = theme::projector_light();
        let (inks, opacity) = match self {
            Self::Night => ([cream, amber, coral], 0.38),
            Self::Banner => ([cream, amber, coral], 0.74),
            // Give the highlights enough weight to print on ivory.
            Self::Paper => ([amber, amber.mix(coral, 0.48), coral], 0.59),
        };
        let dots = inks.map(|ink| {
            let rgb = ink.premul_srgb(1.).map(|v| (v * 255.).round() as u8);
            [0.55, 0.9, 1.3, 1.75, 2.2, 2.75].map(|r| stamp(rgb, opacity, r))
        });

        // Stagger adjacent rows by half a pitch. Even the largest stamps
        // meet only at their transparent corners.
        for (line, y) in (3..=h - 3).step_by(5).enumerate() {
            let v = y as f32 / h as f32;
            for x in (3 + line % 2 * 5..=w - 3).step_by(10) {
                let u = x as f32 / w as f32;
                let (depth, fade) = match self {
                    Self::Banner => (0.32 + v * 0.52, smooth((u - 0.26) / 0.53)),
                    _ => (v, smooth((v - 0.16) / 0.55)),
                };
                if fade == 0. {
                    continue;
                }
                let (ink, tone) = beams(u, depth);
                let level = ((fade * tone).round() as usize).min(dots[ink].len());
                if level == 0 {
                    continue;
                }
                for (row, src) in dots[ink][level - 1].iter().enumerate() {
                    let i = ((y - 3 + row) * w + x - 3) * 4;
                    rgba[i..i + 24].copy_from_slice(src);
                }
            }
        }
        rgba
    }
}

/// Rasterize each size once, sampling coverage at pixel centres.
fn stamp([r, g, b, _]: [u8; 4], opacity: f32, radius: f32) -> [[u8; 24]; 6] {
    std::array::from_fn(|y| {
        let mut row = [0; 24];
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let distance = (x as f32 - 2.5).hypot(y as f32 - 2.5);
            let coverage = (radius + 0.5 - distance).clamp(0., 1.);
            pixel.copy_from_slice(&[r, g, b, (coverage * opacity * 255.) as u8]);
        }
        row
    })
}

/// Broad parallel beams share a horizon. Two finer ripples break up the
/// contours so quantisation leaves short runs of dots instead of stripes.
fn beams(u: f32, depth: f32) -> (usize, f32) {
    let horizon = 0.65 - 0.31 * u + 0.085 * (6.6 * u - 1.2).sin();
    let d = depth - horizon;
    let ripple = (u * 13. + depth * 32.).sin() * 0.016 + (u * 8. - depth * 18.).cos() * 0.022;
    let ridge = |offset: f32, width: f32| smooth(1. - (d - offset + ripple).abs() / width);
    let gold = ridge(0., 0.16);
    let orange = ridge(0.185, 0.17);
    let red = ridge(0.37, 0.205);
    let ink = if d < 0.09 {
        0
    } else if d < 0.28 {
        1
    } else {
        2
    };
    let tone = 1.45
        + 3.7 * gold.max(orange).max(red)
        + 0.56 * (u * 19. + depth * 157.).sin()
        + 0.38 * (u * 32. - depth * 96.).cos();

    (ink, tone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_leaves_the_sky_clear_in_both_modes() {
        for sheet in [Sheet::Night, Sheet::Paper] {
            let (w, h) = sheet.size();
            let rgba = sheet.print();
            assert_eq!(rgba.len(), w * h * 4);
            let (sky, field) = rgba.split_at(w * (h / 5) * 4);
            assert!(sky.iter().all(|&b| b == 0));
            assert!(field.as_chunks::<4>().0.iter().any(|p| p[3] > 80));
        }
    }

    #[test]
    fn banner_leaves_room_for_the_lockup() {
        let (w, _) = Sheet::Banner.size();
        let rgba = Sheet::Banner.print();
        for row in rgba.chunks_exact(w * 4) {
            assert!(row[..w].iter().all(|&b| b == 0));
        }
        assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 150));
    }
}
