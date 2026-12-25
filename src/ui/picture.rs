//! A Silo image, with a deterministic fallback if it is missing and a flat tile while it loads.

use rune::{Color, El, SurfaceFit, el};

use crate::app::State;
use crate::model::{ImageRef, PictureRef};
use crate::theme::Theme;

impl State {
    pub fn avatar<'a>(
        &self,
        profile: &'a crate::model::Profile,
    ) -> super::kit::controls::Avatar<'a> {
        let pixels = profile
            .avatar
            .as_ref()
            .and_then(|image| self.image(image)?.pixels());
        super::kit::controls::Avatar::new(&profile.initials(), &profile.name).pixels(pixels)
    }

    pub fn image(&self, image: &ImageRef) -> Option<crate::backend::Image> {
        Some(self.artwork.as_ref()?.image(image.address()))
    }

    pub fn still(&self, source: &PictureRef) -> Picture {
        Picture {
            remote: source.remote.as_ref().and_then(|image| self.image(image)),
            #[cfg(any(debug_assertions, test))]
            scene: source.scene,
            ..Picture::still(&source.seed)
        }
    }

    pub fn poster(&self, source: &PictureRef) -> Picture {
        Picture {
            title: Some(source.seed.clone()),
            ..self.still(source)
        }
    }
}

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
    #[cfg(test)]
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

    #[cfg(test)]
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

    /// The remote picture as it is kept to be drawn `w` by `h` points. A card's is cut down to
    /// the pixels it covers, in steps so that a window being resized doesn't load it over and
    /// over. A hero keeps the whole picture.
    fn sized(&self, t: &Theme, w: f32, h: f32) -> Option<crate::backend::Image> {
        const STEP: f32 = 160.0;
        const CARD: f32 = 960.0;
        let side = (w.max(h) * t.scale / STEP).ceil().max(1.0) * STEP;
        let image = self.remote.as_ref()?;
        Some(if side > CARD {
            image.clone()
        } else {
            image.at_most(side as u32)
        })
    }

    /// Asks for the picture ahead of what is off screen. Draw it at the same size.
    pub fn prioritize(&self, t: &Theme, w: f32, h: f32) {
        if let Some(image) = self.sized(t, w, h) {
            image.prioritize();
        }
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
        self.el_on(t, w, h, t.surface_1)
    }

    /// A logo, whole and centred within `w` by `h` points. `None` without one, or when
    /// it did not arrive.
    pub fn logo(&self, t: &Theme, w: f32, h: f32) -> Option<El> {
        let image = self.sized(t, w, h)?;
        // This also asks again for one that failed a while ago.
        let pixels = image.pixels()?;
        if image.broken() {
            return None;
        }
        Some(el().size(w, h).pixels_fit(&pixels, SurfaceFit::Fit))
    }

    /// The picture on `ground`, which shows until a remote one arrives. The drawn placeholder
    /// is for a title with no picture: under one that is on its way, a page of them flashes
    /// by each time a library opens.
    pub fn el_on(&self, t: &Theme, w: f32, h: f32, ground: Color) -> El {
        let image = self.sized(t, w, h).filter(|image| !image.failed());
        let Some(pixels) = image.as_ref().and_then(|image| image.pixels()) else {
            return crate::ui::art::placeholder(t, self, w, h);
        };
        if let Some(rect) = image.and_then(|image| image.sheet_rect(w, h)) {
            return el().size(w, h).fill(t.ink).pixels_wrap(
                &pixels,
                rect,
                rune::PixelsWrap::Extend,
            );
        }
        el().size(w, h)
            .fill(ground)
            .pixels_fit(&pixels, SurfaceFit::Fill)
    }
}
