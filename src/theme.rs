//! Lumen's colours. Each variant has four seeds, the accent, the hue the greys lean towards, how much
//! of that hue they carry, and how dark the window is. [`derive`] turns the seeds into every
//! role in OKLCH, for dark and for light.
//!
//! Views take a `&Theme` and read roles from it. Nothing outside this module names a colour.

use rune::{Color, oklch};

mod appearance;
pub use appearance::{Appearance, ThemeChoice};
pub mod file;

/// Match the black bars encoded in video, independent of the theme.
pub const VIDEO_BLACK: Color = Color::BLACK;

/// The name Lumen gives the theme the user makes by changing a seed in Settings. A theme file
/// may not take it.
pub const OWN_THEME: &str = "My theme";

/// Sizes, radii, spacing and motion. The numbers the design kit fixes.
pub mod tok {
    /// "What you press is round, what you look at is square."
    pub mod radius {
        /// Badges and bars.
        pub const R1: f32 = 3.0;
        /// Artwork and inputs.
        pub const R2: f32 = 6.0;
        /// Menus and cards.
        pub const R3: f32 = 10.0;
        /// Dialogs and sheets.
        pub const R4: f32 = 16.0;
        /// Everything you press.
        pub const FULL: f32 = 999.0;
    }

    /// A 4 point grid.
    pub mod space {
        pub const S1: f32 = 4.0;
        pub const S2: f32 = 8.0;
        pub const S3: f32 = 12.0;
        pub const S4: f32 = 16.0;
        pub const S5: f32 = 24.0;
        pub const S6: f32 = 32.0;
        pub const S7: f32 = 48.0;
        pub const S8: f32 = 64.0;
    }

    pub mod size {
        /// The page margin for a window this wide: 32, or 24 below 960.
        pub fn margin(window_width: f32) -> f32 {
            page_margin(window_width < COMPACT_BELOW)
        }

        pub fn page_margin(compact: bool) -> f32 {
            if compact { MARGIN_COMPACT } else { MARGIN }
        }

        /// Control heights.
        pub const CONTROL_SM: f32 = 28.0;
        pub const CONTROL: f32 = 32.0;
        pub const CONTROL_LG: f32 = 40.0;
        pub const CONTROL_XL: f32 = 48.0;
        pub const SEARCH: f32 = 36.0;
        pub const AVATAR: f32 = SEARCH;
        /// The header is the navigation and the title bar.
        pub const HEADER: f32 = 56.0;
        /// Page margin, and the tighter one below [`COMPACT_BELOW`].
        pub const MARGIN: f32 = 32.0;
        pub const MARGIN_COMPACT: f32 = 24.0;
        /// The margin on a television, whose edges can be cut off and which has room to spare.
        pub const MARGIN_TV: f32 = 48.0;
        /// Below this window width the header folds and the margin tightens.
        pub const COMPACT_BELOW: f32 = 960.0;
        /// From this window width a detail title can use the largest display style.
        pub const WIDE_FROM: f32 = 1280.0;
    }

    pub mod motion {
        use rune::{Curve, Easing, WheelCurve};

        const EASE: Easing = Easing::cubic(0.2, 0.8, 0.2, 1.0);
        /// Start moving on the first frame and soften the speed peak of stacked notches.
        pub const WHEEL: WheelCurve = WheelCurve::CubicBezier(0.32, 0.06, 0.67, 1.0);
        /// Hover, press, a switch flipping.
        pub const SNAP: Curve = Curve::tween(0.12, EASE);
        /// A menu opening, a selection moving.
        pub const SETTLE: Curve = Curve::tween(0.20, EASE);
        /// A page or a sheet arriving. No view uses it yet.
        #[allow(dead_code)]
        pub const GLIDE: Curve = Curve::tween(0.32, EASE);
    }
}

/// Where the accent comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accent {
    /// The Silo server's `accent_color` from `/api/v2/theme/branding`, or [`WEIZEN`] with no
    /// server.
    Server,
    Fixed(Color),
}

/// Which hue the greys lean towards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NeutralHue {
    /// The accent's own hue.
    Accent,
    /// 0 to 360.
    Degrees(f32),
}

/// The four values a theme is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeds {
    pub accent: Accent,
    pub hue: NeutralHue,
    /// Chroma of the greys, 0 to [`TINT_MAX`].
    pub tint: f32,
    /// Lightness of the window background in dark mode, 0 to [`DEPTH_MAX`]. Light mode ignores
    /// it.
    pub depth: f32,
}

pub const TINT_MAX: f32 = 0.03;
pub const DEPTH_MAX: f32 = 0.25;

/// The launcher and the sun on the welcome screen share these colours.
pub fn projector_light() -> [Color; 3] {
    [
        Color::srgb(0xfff0b0),
        Color::srgb(0xffb84f),
        Color::srgb(0xfc6840),
    ]
}

/// The accent Lumen uses when no server names one. Wheat.
pub const WEIZEN: Lch = Lch::new(0.87, 0.105, 92.0);

impl Default for Seeds {
    /// The "Server" theme.
    fn default() -> Self {
        Seeds {
            accent: Accent::Server,
            hue: NeutralHue::Accent,
            tint: 0.008,
            depth: 0.15,
        }
    }
}

/// Dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Dark,
    Light,
}

/// What the Appearance setting stores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    System,
    Dark,
    Light,
}

impl Mode {
    pub fn dark(self, system_dark: bool) -> bool {
        match self {
            Mode::System => system_dark,
            Mode::Dark => true,
            Mode::Light => false,
        }
    }
}

/// A named collection of palettes. Files must contain at least one variant.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDef {
    pub name: String,
    pub metadata: ThemeMetadata,
    pub variants: Vec<Variant>,
}

/// Optional details shared by every variant in a theme file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeMetadata {
    pub author: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub name: String,
    pub scheme: Scheme,
    pub seeds: Seeds,
    /// Explicit role colours take precedence over derived values.
    pub pins: Vec<(String, Color)>,
}

impl Variant {
    fn new(name: &str, scheme: Scheme, seeds: Seeds) -> Self {
        Self {
            name: name.into(),
            scheme,
            seeds,
            pins: Vec::new(),
        }
    }

    pub fn dark(&self) -> bool {
        self.scheme == Scheme::Dark
    }
}

impl ThemeDef {
    pub fn new(name: &str, seeds: Seeds) -> Self {
        Self {
            name: name.into(),
            metadata: ThemeMetadata::default(),
            variants: vec![
                Variant::new("Light", Scheme::Light, seeds),
                Variant::new("Dark", Scheme::Dark, seeds),
            ],
        }
    }

    /// Keep a named selection through a file reorder. A missing variant
    /// falls back to the first palette for that mode, then the first palette.
    pub fn index(&self, dark: bool, preferred: &str) -> usize {
        let mut candidates = self
            .variants
            .iter()
            .enumerate()
            .filter(|(_, v)| v.dark() == dark);
        let Some((first, variant)) = candidates.next() else {
            return 0;
        };
        if preferred.is_empty() || variant.name == preferred {
            return first;
        }
        candidates
            .find(|(_, v)| v.name == preferred)
            .map_or(first, |(i, _)| i)
    }
}

/// Names used before presets were grouped into families.
pub fn legacy_variant(name: &str) -> Option<(&'static str, &'static str)> {
    [
        ("Nacht", "Nacht & Hafer", "Nacht"),
        ("Hafer", "Nacht & Hafer", "Hafer"),
        ("Catppuccin Latte", "Catppuccin", "Latte"),
        ("Catppuccin Frappé", "Catppuccin", "Frappé"),
        ("Catppuccin Macchiato", "Catppuccin", "Macchiato"),
        ("Catppuccin Mocha", "Catppuccin", "Mocha"),
        ("Tokyo Night", "Tokyo Night", "Night"),
        ("Tokyo Storm", "Tokyo Night", "Storm"),
        ("Tokyo Day", "Tokyo Night", "Day"),
    ]
    .into_iter()
    .find(|(old, _, _)| old.eq_ignore_ascii_case(name))
    .map(|(_, family, variant)| (family, variant))
}

/// Use the palette's accent and sample its base for the neutral ramp. All
/// four seeds remain editable, including when switching between modes.
fn palette(name: &str, accent: u32, base: u32, scheme: Scheme) -> Variant {
    let neutral = Lch::of(Color::srgb(base));
    Variant::new(
        name,
        scheme,
        Seeds {
            accent: Accent::Fixed(Color::srgb(accent)),
            hue: NeutralHue::Degrees(neutral.h.round()),
            tint: (neutral.c.min(TINT_MAX) * 1000.).round() / 1000.,
            depth: if scheme == Scheme::Dark {
                (neutral.l.min(DEPTH_MAX) * 1000.).round() / 1000.
            } else {
                0.2
            },
        },
    )
}

/// The built-in themes, "Server" first.
pub fn presets() -> Vec<ThemeDef> {
    let seeds = |l: f32, c: f32, h: f32, hue: f32, tint: f32, depth: f32| Seeds {
        accent: Accent::Fixed(Lch::new(l, c, h).color()),
        hue: NeutralHue::Degrees(hue),
        tint,
        depth,
    };
    vec![
        ThemeDef::new("Server", Seeds::default()),
        ThemeDef::new("Weizen", seeds(0.87, 0.105, 92.0, 75.0, 0.010, 0.15)),
        ThemeDef::new("Kornblume", seeds(0.70, 0.15, 268.0, 262.0, 0.012, 0.155)),
        ThemeDef::new("Mohn", seeds(0.68, 0.20, 28.0, 35.0, 0.008, 0.145)),
        ThemeDef::new("Distel", seeds(0.74, 0.13, 318.0, 305.0, 0.012, 0.16)),
        ThemeDef::new("Halm", seeds(0.80, 0.14, 138.0, 135.0, 0.010, 0.15)),
        ThemeDef {
            name: "Nacht & Hafer".into(),
            metadata: ThemeMetadata::default(),
            variants: vec![
                Variant::new(
                    "Hafer",
                    Scheme::Light,
                    seeds(0.50, 0.095, 62.0, 85.0, 0.012, 0.15),
                ),
                Variant::new("Nacht", Scheme::Dark, seeds(0.94, 0.0, 0.0, 0.0, 0.0, 0.0)),
            ],
        },
        ThemeDef {
            name: "Catppuccin".into(),
            metadata: ThemeMetadata::default(),
            variants: vec![
                palette("Latte", 0x8839ef, 0xeff1f5, Scheme::Light),
                palette("Frappé", 0xeebebe, 0x303446, Scheme::Dark),
                palette("Macchiato", 0x8aadf4, 0x24273a, Scheme::Dark),
                palette("Mocha", 0xcba6f7, 0x1e1e2e, Scheme::Dark),
            ],
        },
        ThemeDef {
            name: "Tokyo Night".into(),
            metadata: ThemeMetadata::default(),
            variants: vec![
                palette("Day", 0x2e7de9, 0xe1e2e7, Scheme::Light),
                palette("Night", 0x7aa2f7, 0x1a1b26, Scheme::Dark),
                palette("Storm", 0x7dcfff, 0x24283b, Scheme::Dark),
            ],
        },
    ]
}

/// A colour as OKLCH lightness, chroma and hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

impl Lch {
    pub const fn new(l: f32, c: f32, h: f32) -> Self {
        Lch { l, c, h }
    }

    pub fn of(color: Color) -> Self {
        let [l, a, b, _] = color.to_oklab();
        let c = a.hypot(b);
        // A grey has no hue. CSS reads it as 0.
        let h = if c < 1e-4 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        };
        Lch { l, c, h }
    }

    /// Clips to sRGB channel by channel, as browsers do. The design boards were approved that
    /// way.
    pub fn color(self) -> Color {
        oklch(self.l.clamp(0.0, 1.0), self.c.max(0.0), self.h)
    }

    /// Ink for a solid colour, including swatches that show the original, unadjusted seed.
    pub fn foreground(self) -> Color {
        Self::new(
            if self.l < 0.68 { 0.985 } else { 0.16 },
            self.c.min(0.02),
            self.h,
        )
        .color()
    }

    fn l(self, l: f32) -> Self {
        Lch { l, ..self }
    }

    /// CSS `color-mix(in oklch, self <share>, other)`: hue takes the shorter arc.
    fn mix(self, share: f32, other: Lch) -> Lch {
        let dh = (self.h - other.h + 540.0).rem_euclid(360.0) - 180.0;
        Lch {
            l: other.l + (self.l - other.l) * share,
            c: other.c + (self.c - other.c) * share,
            h: (other.h + dh * share).rem_euclid(360.0),
        }
    }
}

impl Theme {
    /// The page margin for a page this wide.
    pub fn margin(&self, width: f32) -> f32 {
        if self.tv {
            tok::size::MARGIN_TV
        } else {
            tok::size::margin(width)
        }
    }
}

macro_rules! roles {
    ($($(#[$doc:meta])* $field:ident $name:literal,)*) => {
        /// Every colour a view may use, resolved for one scheme.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Theme {
            pub dark: bool,
            /// The hue the greys lean towards, in degrees.
            pub hue: f32,
            /// Device pixels to a point, which says how large a picture is worth keeping.
            pub scale: f32,
            /// The window is on a television and driven by a remote. Set once a frame.
            pub tv: bool,
            $($(#[$doc])* pub $field: Color,)*
        }

        impl Theme {
            /// Role names as theme files spell them.
            pub const ROLES: &'static [&'static str] = &[$($name),*];

            /// The tests read a role by name.
            #[cfg(test)]
            pub fn role(&self, name: &str) -> Option<Color> {
                match name {
                    $($name => Some(self.$field),)*
                    _ => None,
                }
            }

            /// Sets a role by name. False when no role has that name.
            pub fn set_role(&mut self, name: &str, color: Color) -> bool {
                match name {
                    $($name => self.$field = color,)*
                    _ => return false,
                }
                true
            }

            /// Allocation-free hash of every resolved colour role, for memoised subtrees. The
            /// language counts too, because those subtrees hold text.
            pub fn fingerprint(&self) -> u64 {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                let mut h = DefaultHasher::new();
                crate::i18n::code().hash(&mut h);
                self.dark.hash(&mut h);
                self.hue.to_bits().hash(&mut h);
                self.scale.to_bits().hash(&mut h);
                self.tv.hash(&mut h);
                $(
                    self.$field.r.to_bits().hash(&mut h);
                    self.$field.g.to_bits().hash(&mut h);
                    self.$field.b.to_bits().hash(&mut h);
                    self.$field.a.to_bits().hash(&mut h);
                )*
                h.finish()
            }
        }
    };
}

roles! {
    /// Below the window: wells, the track of a slider.
    sunken "sunken",
    /// The window.
    bg "bg",
    /// Cards, menus, the solid header.
    surface_1 "surface-1",
    /// Buttons and raised controls.
    surface_2 "surface-2",
    /// Hovered buttons.
    surface_3 "surface-3",
    /// Text.
    fg "fg",
    /// Secondary text.
    fg_2 "fg-2",
    /// Help text and metadata.
    fg_3 "fg-3",
    /// Disabled text and placeholders.
    fg_4 "fg-4",
    /// Hairlines, and the hover wash on clear controls.
    line "line",
    /// Outlines of controls.
    line_2 "line-2",
    /// The accent as a fill.
    accent "accent",
    /// The accent fill, hovered.
    accent_hi "accent-hi",
    /// The accent fill, pressed.
    accent_lo "accent-lo",
    /// Text and icons on an accent fill.
    on_accent "on-accent",
    /// The accent as text on the window, and the focus ring.
    accent_text "accent-text",
    /// A quiet accent fill: the selected chip, the current row.
    accent_tint "accent-tint",
    /// The outline of something filled with `accent_tint`.
    accent_line "accent-line",
    /// Three beams of the Lumen mark, light to dark.
    beam_1 "beam-1",
    beam_2 "beam-2",
    beam_3 "beam-3",
    danger "danger",
    warn "warn",
    ok "ok",
    info "info",
    /// Over artwork the colours are fixed and always night. The scrim behind controls.
    ink "ink",
    /// Text and icons over artwork.
    on_ink "on-ink",
    /// Secondary text over artwork.
    on_ink_2 "on-ink-2",
    /// `ink` at 74%, to lay over a picture.
    scrim "scrim",
    /// The wide soft shadow under menus and dialogs.
    shadow_far "shadow-far",
    /// The tight shadow under menus and dialogs.
    shadow_near "shadow-near",
}

impl Theme {
    /// Resting fill and outline for fields and their companion buttons.
    pub fn field_colors(&self) -> (Color, Color) {
        (self.sunken, self.line_2)
    }

    /// The palette of a page's opening: its hero, the header over it and the first shelf. `bg`
    /// is what the backdrop fades into. A dark theme takes the night roles. A light one keeps
    /// its own, so the picture melts into the page instead of ending in a dark band.
    pub fn hero(&self) -> Theme {
        if !self.dark {
            return *self;
        }
        Theme {
            bg: self.ink,
            fg: self.on_ink,
            fg_2: self.on_ink_2,
            fg_3: self.on_ink_2,
            fg_4: self.on_ink.alpha(0.36),
            line: self.on_ink.alpha(0.14),
            line_2: self.on_ink.alpha(0.22),
            surface_1: self.on_ink.alpha(0.07),
            surface_2: self.on_ink.alpha(0.14),
            surface_3: self.on_ink.alpha(0.22),
            ..*self
        }
    }
}

/// The accent a theme resolves to. `server` is the connected server's accent, if any.
pub fn accent_of(seeds: &Seeds, server: Option<Color>) -> Color {
    match seeds.accent {
        Accent::Fixed(color) => color,
        Accent::Server => server.unwrap_or_else(|| WEIZEN.color()),
    }
}

/// The hue the greys of a theme lean towards.
pub fn hue_of(seeds: &Seeds, server: Option<Color>) -> f32 {
    match seeds.hue {
        NeutralHue::Degrees(hue) => hue.rem_euclid(360.0),
        NeutralHue::Accent => Lch::of(accent_of(seeds, server)).h,
    }
}

/// Resolves a theme for one scheme.
pub fn resolve(def: &Variant, dark: bool, server: Option<Color>) -> Theme {
    let seeds = &def.seeds;
    let mut theme = derive(
        accent_of(seeds, server),
        hue_of(seeds, server),
        seeds.tint,
        seeds.depth,
        dark,
    );
    for (role, color) in &def.pins {
        theme.set_role(role, *color);
    }
    theme
}

/// Every role from the four seeds. The formulas are the ones in `design/kit.css`.
pub fn derive(accent: Color, hue: f32, tint: f32, depth: f32, dark: bool) -> Theme {
    let tint = tint.clamp(0.0, TINT_MAX);
    let depth = depth.clamp(0.0, DEPTH_MAX);
    let seed = Lch::of(accent);
    let grey = |l: f32, k: f32| Lch::new(l, tint * k, hue);

    let (sunken, bg, surface_1, surface_2, surface_3) = if dark {
        (
            grey(depth - 0.03, 1.0),
            grey(depth, 1.0),
            grey(depth + 0.035, 1.1),
            grey(depth + 0.07, 1.2),
            grey(depth + 0.115, 1.3),
        )
    } else {
        (
            grey(0.945, 1.2),
            grey(0.972, 1.0),
            grey(0.992, 0.6),
            grey(0.955, 1.2),
            grey(0.925, 1.4),
        )
    };
    let (fg, fg_2, fg_3, fg_4) = if dark {
        (
            grey(0.955, 1.4),
            grey(0.80, 1.6),
            grey(0.645, 1.6),
            grey(0.50, 1.4),
        )
    } else {
        (
            grey(0.22, 2.0),
            grey(0.40, 2.0),
            grey(0.53, 1.8),
            grey(0.66, 1.6),
        )
    };

    // Hue and chroma are the user's. Lightness is fitted so the accent reads in both schemes.
    let fill = seed.l(if dark {
        seed.l.max(0.62)
    } else {
        seed.l.min(0.56)
    });
    let (hi, lo) = if dark { (0.045, 0.06) } else { (0.05, 0.05) };

    let accent_text = seed.l(if dark {
        seed.l.max(0.78)
    } else {
        seed.l.min(0.47)
    });
    let (tint_share, line_share) = if dark { (0.18, 0.45) } else { (0.14, 0.50) };
    let beam = |step: f32, floor: f32, turn: f32| {
        let l = if dark {
            (fill.l - step).max(floor)
        } else {
            fill.l - step
        };
        Lch::new(l, fill.c, fill.h - turn)
    };
    let (beam_2, beam_3) = if dark {
        (beam(0.14, 0.5, 14.0), beam(0.28, 0.4, 26.0))
    } else {
        (beam(0.12, 0.0, 14.0), beam(0.24, 0.0, 26.0))
    };

    let status = |l: f32, c: f32, h: f32| oklch(l, c, h);
    let (danger, warn, ok, info) = if dark {
        (
            status(0.72, 0.17, 25.0),
            status(0.80, 0.13, 72.0),
            status(0.77, 0.14, 150.0),
            status(0.75, 0.10, 240.0),
        )
    } else {
        (
            status(0.53, 0.19, 27.0),
            status(0.56, 0.13, 70.0),
            status(0.52, 0.13, 150.0),
            status(0.52, 0.12, 245.0),
        )
    };
    let ink = Lch::new(0.12, 0.008, hue).color();
    let on_ink = Lch::new(0.965, 0.012, hue).color();
    let (shadow_far, shadow_near) = if dark {
        (Color::BLACK.alpha(0.5), Color::BLACK.alpha(0.35))
    } else {
        let shade = Lch::new(0.2, 0.02, hue).color();
        (shade.alpha(0.18), shade.alpha(0.12))
    };

    Theme {
        dark,
        hue,
        scale: 1.0,
        tv: false,
        sunken: sunken.color(),
        bg: bg.color(),
        surface_1: surface_1.color(),
        surface_2: surface_2.color(),
        surface_3: surface_3.color(),
        fg: fg.color(),
        fg_2: fg_2.color(),
        fg_3: fg_3.color(),
        fg_4: fg_4.color(),
        line: fg.color().alpha(if dark { 0.09 } else { 0.11 }),
        line_2: fg.color().alpha(if dark { 0.18 } else { 0.22 }),
        accent: fill.color(),
        accent_hi: fill.l(fill.l + hi).color(),
        accent_lo: fill.l(fill.l - lo).color(),
        on_accent: fill.foreground(),
        accent_text: accent_text.color(),
        accent_tint: fill.mix(tint_share, surface_1).color(),
        accent_line: fill.mix(line_share, bg).color(),
        beam_1: fill.color(),
        beam_2: beam_2.color(),
        beam_3: beam_3.color(),
        danger,
        warn,
        ok,
        info,
        ink,
        on_ink,
        on_ink_2: on_ink.alpha(0.72),
        scrim: ink.alpha(0.74),
        shadow_far,
        shadow_near,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(color: Color) -> String {
        color.hex()[..7].to_owned()
    }

    /// The hex values a browser computes for `design/kit.css` with the test server's red.
    const DARK: &[(&str, &str)] = &[
        ("sunken", "#080505"),
        ("bg", "#0e0a09"),
        ("surface-1", "#161111"),
        ("surface-2", "#1f1918"),
        ("surface-3", "#2a2323"),
        ("fg", "#f8edec"),
        ("fg-2", "#c6bbba"),
        ("fg-3", "#958b8a"),
        ("fg-4", "#6a6160"),
        ("accent", "#ef4444"),
        ("accent-hi", "#ff5452"),
        ("accent-lo", "#d92c32"),
        ("on-accent", "#fff5f3"),
        ("accent-text", "#ff766f"),
        ("accent-tint", "#381c1a"),
        ("accent-line", "#6a2624"),
        ("danger", "#fd736d"),
        ("warn", "#f1af57"),
        ("ok", "#6ccd83"),
        ("info", "#70b6e7"),
        ("ink", "#080505"),
        ("on-ink", "#fbf1ef"),
    ];

    const LIGHT: &[(&str, &str)] = &[
        ("sunken", "#f3eaea"),
        ("bg", "#fbf4f3"),
        ("surface-1", "#fffbfb"),
        // Raised controls now take the neutral tint instead of the board's white.
        ("surface-2", "#f7eeed"),
        ("surface-3", "#eee3e2"),
        ("fg", "#221817"),
        ("fg-2", "#504543"),
        ("fg-3", "#746968"),
        ("fg-4", "#9a8f8e"),
        ("accent", "#d3242c"),
        ("accent-hi", "#e53a3c"),
        ("accent-lo", "#c1001c"),
        ("on-accent", "#fff5f3"),
        ("accent-text", "#b3000c"),
        ("accent-tint", "#fee0dd"),
        ("accent-line", "#f09790"),
        ("danger", "#c22826"),
        ("warn", "#a46400"),
        ("ok", "#1d7d3e"),
        ("info", "#196ea9"),
    ];

    fn server_red(dark: bool) -> Theme {
        // The kit sets the hue to 25 by hand. The accent's own hue is 25.3.
        derive(rune::hex("#ef4444").unwrap(), 25.0, 0.008, 0.15, dark)
    }

    fn close(got: &str, want: &str) -> bool {
        let channel = |s: &str, i: usize| i32::from_str_radix(&s[i..i + 2], 16).unwrap();
        [1, 3, 5]
            .into_iter()
            .all(|i| (channel(got, i) - channel(want, i)).abs() <= 1)
    }

    #[test]
    fn the_server_red_derives_the_colours_on_the_design_board() {
        for (dark, table) in [(true, DARK), (false, LIGHT)] {
            let theme = server_red(dark);
            for (role, want) in table {
                let got = hex(theme.role(role).unwrap());
                assert!(
                    close(&got, want),
                    "{role} in {}: got {got}, expected {want}",
                    if dark { "dark" } else { "light" }
                );
            }
        }
    }

    #[test]
    fn a_theme_without_a_server_falls_back_to_wheat() {
        let server = &presets()[0];
        assert_eq!(server.name, "Server");
        let def = &server.variants[1];
        assert_eq!(hex(resolve(def, true, None).accent), hex(WEIZEN.color()));
        let red = rune::hex("#ef4444").unwrap();
        assert_eq!(hex(resolve(def, true, Some(red)).accent), "#ef4444");
        assert!((hue_of(&def.seeds, Some(red)) - 25.3).abs() < 0.2);
    }

    #[test]
    fn a_hero_is_night_in_the_dark_and_the_page_itself_in_the_light() {
        let light = server_red(false);
        assert_eq!(light.hero(), light);
        let dark = server_red(true);
        assert_eq!((dark.hero().bg, dark.hero().fg), (dark.ink, dark.on_ink));
    }

    #[test]
    fn light_buttons_follow_the_neutral_hue_before_hover() {
        let buttons = |hue| derive(WEIZEN.color(), hue, 0.015, 0.15, false).surface_2;
        assert_ne!(buttons(75.), buttons(210.));
    }

    #[test]
    fn a_pin_wins_over_the_derived_role() {
        let mut def = presets().remove(1).variants.remove(1);
        let pin = rune::hex("#ff8a70").unwrap();
        def.pins.push(("danger".to_owned(), pin));
        def.pins.push(("no-such-role".to_owned(), pin));
        assert_eq!(resolve(&def, true, None).danger, pin);
    }

    #[test]
    fn text_on_the_accent_flips_with_its_lightness() {
        let wheat = derive(WEIZEN.color(), 75.0, 0.01, 0.15, true);
        assert!(
            Lch::of(wheat.on_accent).l < 0.3,
            "dark text on a light accent"
        );
        let red = server_red(true);
        assert!(
            Lch::of(red.on_accent).l > 0.9,
            "light text on a dark accent"
        );
    }

    #[test]
    fn every_role_has_a_name() {
        let theme = server_red(true);
        for role in Theme::ROLES {
            assert!(theme.role(role).is_some(), "{role}");
        }
        assert_eq!(Theme::ROLES.len(), 31);
    }
}
