//! Artwork tiles: poster, still and square. Square because you look at them: radius `R2`, no
//! border. Hover is a ring and a 2% scale, keyboard focus the focus ring.

use rune::{El, col, el, icon, row};

use super::caption::caption;
use super::mark::{Mark, seen};
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::picture::Picture;
use crate::ui::{icons, kit};

/// The shape of a tile's artwork.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 2:3, `.k-poster`. Films and series.
    Poster,
    /// 16:9, `.k-still`. Episodes and continue watching.
    Still,
    /// 1:1, `.k-square`. Albums, audiobooks, people.
    Square,
}

impl Shape {
    /// The height of the artwork at `width`.
    pub fn height(self, width: f32) -> f32 {
        match self {
            Shape::Poster => width * 1.5,
            Shape::Still => width * 9.0 / 16.0,
            Shape::Square => width,
        }
    }
}

/// A look the gallery and the boards draw without a pointer or a keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// As the tile is at rest. Hover and focus still work.
    #[default]
    Live,
    /// Drawn hovered: the ring and the 2% scale.
    Hovered,
    /// Drawn with keyboard focus: the focus ring.
    Focused,
}

/// The gap between the artwork's edge and the marks on it.
const INSET: f32 = 6.0;
/// The hover ring's width, outside the artwork.
const RING: f32 = 2.0;

/// An artwork tile with its optional caption. It is one press target: attach `.on_press(..)`
/// and a `.key(..)` to what `build` returns.
#[must_use]
pub struct Tile {
    picture: Picture,
    shape: Shape,
    width: f32,
    title: String,
    meta: Option<String>,
    progress: Option<f32>,
    mark: Option<Mark>,
    badges: Vec<String>,
    caption: bool,
    reveal: bool,
    pose: Pose,
}

impl Tile {
    /// A tile of `shape` showing `picture`. `title` is what the caption shows and what a screen
    /// reader says.
    pub fn new(shape: Shape, picture: Picture, title: &str) -> Self {
        Tile {
            picture,
            shape,
            width: match shape {
                Shape::Poster => 136.0,
                Shape::Still => 216.0,
                Shape::Square => 160.0,
            },
            title: title.to_owned(),
            meta: None,
            progress: None,
            mark: None,
            badges: Vec::new(),
            caption: true,
            reveal: false,
            pose: Pose::Live,
        }
    }

    pub fn poster(picture: Picture, title: &str) -> Self {
        Self::new(Shape::Poster, picture, title)
    }

    pub fn still(picture: Picture, title: &str) -> Self {
        Self::new(Shape::Still, picture, title)
    }

    pub fn square(picture: Picture, title: &str) -> Self {
        Self::new(Shape::Square, picture, title)
    }

    /// The width in points. The height follows from the shape.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The line under the title: a year, "S2 E7, 23 min left".
    pub fn meta(mut self, meta: impl Into<Option<String>>) -> Self {
        self.meta = meta.into();
        self
    }

    /// How much has been played, 0 to 1. Draws the bar along the bottom.
    pub fn progress(mut self, fraction: impl Into<Option<f32>>) -> Self {
        self.progress = fraction.into();
        self
    }

    pub fn mark(mut self, mark: impl Into<Option<Mark>>) -> Self {
        self.mark = mark.into();
        self
    }

    /// A technical badge in the top left corner, such as "4K".
    pub fn badge(mut self, label: &str) -> Self {
        self.badges.push(label.to_owned());
        self
    }

    /// Show the title and metadata under the artwork. On by default.
    pub fn caption(mut self, caption: bool) -> Self {
        self.caption = caption;
        self
    }

    /// On hover, lay a scrim over the lower part with a play button and the badges, as the
    /// library grid does. The corner badges hide while it shows.
    pub fn reveal(mut self, reveal: bool) -> Self {
        self.reveal = reveal;
        self
    }

    /// Draw a hover or focus look without input, for the gallery and the boards.
    pub fn pose(mut self, pose: Pose) -> Self {
        self.pose = pose;
        self
    }

    /// What a screen reader says: the title, the metadata, the mark and the progress.
    pub fn spoken(&self) -> String {
        let mut parts = vec![self.title.clone()];
        parts.extend(self.meta.clone());
        parts.extend(self.mark.as_ref().map(Mark::spoken));
        if let Some(p) = self.progress {
            parts.push(format!("{}% played", (p.clamp(0.0, 1.0) * 100.0).round()));
        }
        parts.join(", ")
    }

    pub fn build(self, t: &Theme) -> El {
        let w = self.width;
        let h = self.shape.height(w);
        let label = self.spoken();
        let hovered = self.pose == Pose::Hovered;

        // Badges and the mark sit in the top corners, so placeholder lettering moves down.
        let picture = if self.badges.is_empty() && self.mark.is_none() {
            self.picture.clone()
        } else {
            self.picture.clone().lettered_low()
        };
        let mut frame = el()
            .size(w, h)
            .radius(radius::R2)
            .fill(t.surface_2)
            .clip_rounded(radius::R2)
            .a11y_hidden()
            .child(picture.el(t, w, h).a11y_hidden());

        // The reveal scrim sits under the marks.
        if self.reveal {
            frame = frame.child(reveal(t, w, h, &self.badges, hovered));
        }
        if let Some(p) = self.progress {
            frame = frame.child(
                el().absolute(INSET, h - INSET - 3.0)
                    .w(w - 2.0 * INSET)
                    .child(kit::progress(t, p).a11y_hidden()),
            );
        }
        let lead_mark = self.mark.as_ref().filter(|m| m.leads());
        if !self.badges.is_empty() || lead_mark.is_some() {
            let mut corner = row().absolute(INSET, INSET).gap(4.0).items_center();
            if let Some(mark) = lead_mark {
                corner = corner.child(seen(t, mark));
            }
            let mut badges = row().gap(4.0).items_center();
            for b in &self.badges {
                badges = badges.child(over_art_badge(t, b));
            }
            if self.reveal {
                badges = badges.group_opacity(if hovered { 0.0 } else { 1.0 }, 0.0);
                badges = badges.group_motion(motion::SNAP, motion::SNAP);
            }
            corner = corner.child(badges);
            frame = frame.child(corner);
        }
        if let Some(mark) = self.mark.as_ref().filter(|m| !m.leads()) {
            // Absolute from the right: the pill's width depends on its content, so a row the
            // width of the tile pushes it to the end.
            frame = frame.child(
                row()
                    .absolute(0.0, INSET)
                    .w(w - INSET)
                    .justify_end()
                    .child(seen(t, mark)),
            );
        }

        // The hover ring sits outside the artwork, as CSS draws a spread shadow.
        let ring = el()
            .absolute(-RING, -RING)
            .size(w + 2.0 * RING, h + 2.0 * RING)
            .radius(radius::R2 + RING)
            .border(RING, t.fg)
            .a11y_hidden();
        let ring = if hovered {
            ring
        } else {
            ring.group_opacity(0.0, 1.0)
                .group_motion(motion::SETTLE, motion::SETTLE)
        };

        let mut art = el()
            .size(w, h)
            .radius(radius::R2)
            .child(frame)
            .child(ring)
            .focus_ring(2.0, 2.0, t.accent_text)
            .focus_ring_radius(radius::R2 + 4.0);
        art = if hovered {
            art.scale(1.02)
        } else {
            art.group_scale(1.02)
                .group_motion(motion::SETTLE, motion::SETTLE)
        };
        if self.pose == Pose::Focused {
            art = art.outline(2.0, 2.0, t.accent_text);
        }

        let mut tile = col()
            .w(w)
            .role("button")
            .label(label)
            .focusable(true)
            .hover_group_pointer()
            .press_scale(0.98)
            .child(art);
        if self.caption {
            tile = tile.child(caption(t, &self.title, self.meta.as_deref(), w));
        }
        tile
    }
}

/// A technical badge over artwork: `kit::Badge` in its over-artwork look, on the scrim.
pub fn over_art_badge(t: &Theme, label: &str) -> El {
    kit::Badge::new(label)
        .on_art(true)
        .build(t)
        .fill(t.scrim)
        .a11y_hidden()
}

/// The library's hover reveal: a scrim over the lower 60% with the play button and the badges.
fn reveal(t: &Theme, w: f32, h: f32, badges: &[String], shown: bool) -> El {
    let top = h * 0.4;
    let fade = |a: f32| t.ink.alpha(a);
    let mut body = col()
        .absolute(0.0, top)
        .size(w, h - top)
        .items_center()
        .justify_end()
        .gap(space::S3)
        .pb(10.0)
        .linear_gradient(
            0.0,
            [
                (0.0, fade(0.97)),
                (0.34, fade(0.94)),
                (0.62, fade(0.7)),
                (1.0, fade(0.0)),
            ],
        )
        .a11y_hidden()
        .child(
            row()
                .size(40.0, 40.0)
                .center()
                .radius(radius::FULL)
                .fill(t.accent)
                .child(icon(&icons::PLAY, 16.0).color(t.on_accent).ml(2.0)),
        );
    if !badges.is_empty() {
        body = body.child(
            row().gap(4.0).children(
                badges
                    .iter()
                    .map(|b| kit::Badge::new(b).on_art(true).build(t).a11y_hidden()),
            ),
        );
    }
    if shown {
        body
    } else {
        body.group_opacity(0.0, 1.0)
            .group_motion(motion::SNAP, motion::SNAP)
    }
}

/// A card, `.k-card`: a raised panel with a hairline edge, radius `R3`. It holds what a tile
/// cannot, such as a collection's text beside its artwork.
pub fn card(t: &Theme, body: El) -> El {
    el().radius(radius::R3)
        .fill(t.surface_1)
        .border(1.0, t.line)
        .clip_rounded(radius::R3)
        .child(body)
}
