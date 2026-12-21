//! A Silo image, with a deterministic fallback while it loads or if it is missing.

use rune::{El, SurfaceFit, el};

use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// What the placeholder is drawn from. Usually the title.
    pub seed: String,
    pub remote: Option<crate::backend::Image>,
    /// A title set into the picture, as a poster carries one.
    pub title: Option<String>,
    /// One of the six placeholder scenes, 0 to 5. `None` picks one from the seed.
    pub scene: Option<u8>,
    /// The placeholder sets its lettering at the bottom, clear of what sits in the top corners.
    pub low: bool,
}

impl Picture {
    /// A poster: the placeholder carries the title.
    pub fn poster(title: &str) -> Self {
        Picture {
            seed: title.to_owned(),
            title: Some(title.to_owned()),
            remote: None,
            scene: None,
            low: false,
        }
    }

    /// A still or a backdrop: no lettering.
    pub fn still(seed: &str) -> Self {
        Picture {
            seed: seed.to_owned(),
            title: None,
            remote: None,
            scene: None,
            low: false,
        }
    }

    #[cfg(any(debug_assertions, test))]
    pub fn scene(mut self, scene: u8) -> Self {
        self.scene = Some(scene);
        self
    }

    /// Keeps the placeholder's lettering out of the top corners, where a tile puts its badges
    /// and its watched mark. A picture from a server carries no lettering of ours.
    pub fn lettered_low(mut self) -> Self {
        self.low = true;
        self
    }

    /// The hue the picture leans to, in degrees. A page tinted with its artwork borrows it.
    /// A remote poster carries its own hue once it has been decoded. A
    /// neutral poster leaves the theme's colours unchanged.
    pub fn hue(&self) -> Option<f32> {
        if let Some(remote) = &self.remote {
            return remote.hue();
        }
        Some(
            crate::ui::art::seed::Plan::new(&self.seed, self.scene)
                .h1
                .rem_euclid(360.0) as f32,
        )
    }

    /// The picture, `w` by `h` points. The caller rounds and clips it.
    pub fn el(&self, t: &Theme, w: f32, h: f32) -> El {
        let fallback = || crate::ui::art::placeholder(t, self, w, h);
        let Some(pixels) = self.remote.as_ref().and_then(|image| image.pixels()) else {
            return fallback();
        };
        if let Some(rect) = self
            .remote
            .as_ref()
            .and_then(|image| image.sheet_rect(w, h))
        {
            return el().size(w, h).fill(t.ink).pixels_wrap(
                &pixels,
                rect,
                rune::PixelsWrap::Extend,
            );
        }
        let image = el().size(w, h).pixels_fit(&pixels, SurfaceFit::Fill);
        if pixels.size().0 > 0 {
            image
        } else {
            el().size(w, h)
                .child(fallback())
                .child(image.absolute(0., 0.))
        }
    }
}
