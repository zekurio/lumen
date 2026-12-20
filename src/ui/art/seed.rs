//! The generator behind the placeholder pictures, ported bit for bit from `design/art.js`.
//!
//! A title hashes with 32-bit FNV-1a, and the hash seeds a 32-bit LCG. The generator draws the
//! numbers in the order the JavaScript does, so a title picks the same scene, hues and
//! positions as on the design boards.

/// FNV-1a over the title, as `art.js` reads it: one step per code point, with the first UTF-16
/// unit of that code point.
pub fn hash(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    let mut units = [0u16; 2];
    for c in s.chars() {
        let unit = c.encode_utf16(&mut units)[0];
        h ^= u32::from(unit);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

/// The LCG `art.js` draws from. Each step yields a number in `0.0..1.0`.
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }

    /// The next raw state.
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
    }

    /// The next number in `0.0..1.0`, exact in `f64` as in JavaScript.
    pub fn unit(&mut self) -> f64 {
        f64::from(self.next_u32()) / 4_294_967_296.0
    }
}

/// Every number a placeholder is drawn from.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The scene, 0 to 5. A forced scene above 5 draws the disc, as in `art.js`.
    pub kind: u8,
    /// Three hues in degrees, not yet wrapped into `0..360`.
    pub h1: f64,
    pub h2: f64,
    pub h3: f64,
    /// Where the light sits, in percent of the width and the height.
    pub x: f64,
    pub y: f64,
    /// Gradient angles in degrees. The diagonal scene and the disc use the first, the blinds
    /// use both: the slats, then the light behind them.
    pub angles: [f64; 2],
    /// The lettering sits at the top instead of the bottom.
    pub top: bool,
    /// The lettering is dark, on the two bright scenes only.
    pub dark: bool,
}

impl Plan {
    /// Draws a plan from `seed`. `scene` forces a scene and then draws one number fewer, as
    /// `art.js` does with `data-scene`.
    pub fn new(seed: &str, scene: Option<u8>) -> Self {
        let mut r = Rng::new(hash(seed));
        let h1 = r.unit() * 360.0;
        let h2 = h1 + 30.0 + r.unit() * 150.0;
        let h3 = h2 + 20.0 + r.unit() * 40.0;
        let x = 20.0 + r.unit() * 60.0;
        let y = 22.0 + r.unit() * 30.0;
        // `Math.floor(r() * 6)` is 0 to 5, so the cast never truncates.
        let kind = scene.unwrap_or_else(|| (r.unit() * 6.0).floor() as u8);
        let mut angles = [0.0; 2];
        match kind {
            0 | 1 | 3 => {}
            2 => angles[0] = 112.0 + r.unit() * 20.0,
            4 => {
                angles[0] = 90.0 + r.unit() * 10.0;
                angles[1] = 150.0 + r.unit() * 40.0;
            }
            _ => angles[0] = 170.0 + r.unit() * 30.0,
        }
        let light = kind == 2 || kind == 5;
        let top = r.unit() > 0.6;
        let dark = light && r.unit() > 0.5;
        // The diagonal runs from a dark top corner to a bright bottom one, so its lettering
        // takes the ink that reads where it sits. `art.js` leaves this to the draw.
        let dark = if kind == 2 { !top } else { dark };
        Plan {
            kind,
            h1,
            h2,
            h3,
            x,
            y,
            angles,
            top,
            dark,
        }
    }

    /// The same plan with its lettering at the bottom, in the ink that reads there.
    pub fn low(mut self) -> Self {
        self.top = false;
        if self.kind == 2 {
            self.dark = true;
        }
        self
    }
}
