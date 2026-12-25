//! Artwork tiles: poster, still and square. Square because you look at them: radius `R3`, no
//! border. Hover is a hairline and a slight scale, keyboard focus the focus ring.

use rune::{Anim, El, TextStyle, col, el, icon, row, text};

use super::caption;
use super::grid::Lane;
use super::mark::{Mark, seen};
use crate::i18n::trf;
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::picture::Picture;
use crate::ui::{font, icons, kit};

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
    /// The height of the artwork at `width`, in whole points. Rows of tiles stack into tall
    /// pages, and a row at a fractional height never settles: Rune would place it again and
    /// repaint the page on every frame of a scroll.
    pub fn height(self, width: f32) -> f32 {
        match self {
            Shape::Poster => width * 1.5,
            Shape::Still => width * 9.0 / 16.0,
            Shape::Square => width,
        }
        .round()
    }
}

/// A look the gallery and the boards draw without a pointer or a keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// As the tile is at rest. Hover and focus still work.
    #[default]
    Live,
    /// Drawn hovered: the ring and a slight scale.
    Hovered,
    /// Drawn with keyboard focus: the focus ring.
    Focused,
}

/// The gap between the artwork's edge and the marks on it.
const INSET: f32 = 8.;
/// The hover ring's width, outside the artwork.
const RING: f32 = 1.0;
/// How far each side of the artwork moves out under the pointer. In whole points, so the grown
/// edges are as sharp as the ones at rest.
const GROW: f32 = 2.0;
/// How much larger a tile gets under the remote. Its shelf leaves this much room, see `Shelf`.
const TV_GROW: f32 = 1.05;
/// The play button in the middle of the artwork.
const PLAY: f32 = 44.;

enum Caption {
    Below,
    Queue(String),
    Hidden,
}

/// An artwork tile with its optional caption. Attach `.on_press(..)`
/// and a `.key(..)` to what `build` returns.
#[must_use]
pub struct Tile {
    picture: Picture,
    shape: Shape,
    width: f32,
    height: f32,
    title: String,
    meta: Option<String>,
    progress: Option<f32>,
    mark: Option<Mark>,
    badges: Vec<String>,
    caption: Caption,
    reveal: Option<El>,
    more: Option<(String, El)>,
    pose: Pose,
}

impl Tile {
    /// A tile of `shape` showing `picture`. `title` is what the caption shows and what a screen
    /// reader says.
    pub fn new(shape: Shape, picture: Picture, title: &str) -> Self {
        let width = match shape {
            Shape::Poster => super::POSTER_W,
            Shape::Still => 216.0,
            Shape::Square => 160.0,
        };
        Tile {
            picture,
            shape,
            width,
            height: shape.height(width),
            title: title.to_owned(),
            meta: None,
            progress: None,
            mark: None,
            badges: Vec::new(),
            caption: Caption::Below,
            reveal: None,
            more: None,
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
        self.height = self.shape.height(width);
        self
    }

    /// Tile `i` of a row. The row's tiles differ by up to a point in width and share a height.
    pub fn lane(mut self, lane: Lane, i: usize) -> Self {
        self.width = lane.width(i);
        self.height = self.shape.height(lane.tile);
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
        self.caption = if caption {
            Caption::Below
        } else {
            Caption::Hidden
        };
        self
    }

    /// Show the episode line and its status below a landscape image.
    pub fn queue(mut self, status: String) -> Self {
        self.caption = Caption::Queue(status);
        self
    }

    /// A separate play button in the centre of hovered artwork.
    pub fn reveal(mut self, play: El) -> Self {
        self.reveal = Some(play);
        self
    }

    /// Other actions sit in the bottom right corner of the artwork.
    /// Anchor the dropdown to the artwork, excluding the caption and button inset.
    pub fn more(mut self, artwork_key: String, button: El) -> Self {
        self.more = Some((artwork_key, button));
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
        if let Caption::Queue(status) = &self.caption
            && !status.is_empty()
        {
            parts.push(status.clone());
        }
        parts.extend(self.mark.as_ref().map(Mark::spoken));
        if let Some(p) = self.progress {
            parts.push(trf!(
                "tile.played",
                percent = (p.clamp(0.0, 1.0) * 100.0).round(),
            ));
        }
        parts.join(", ")
    }

    pub fn build(self, t: &Theme) -> El {
        let w = self.width;
        let h = self.height;
        let label = self.spoken();
        let hovered = self.pose == Pose::Hovered;

        // Badges and the mark sit in the top corners, so placeholder lettering moves down.
        let picture = if self.badges.is_empty() && self.mark.is_none() {
            self.picture.clone()
        } else {
            self.picture.clone().lettered_low()
        };
        let mut frame = picture
            .el(t, w, h)
            .radius(radius::R3)
            .clip_rounded(radius::R3)
            .a11y_hidden();

        let (anchor, more) = self.more.unzip();
        if let Some(key) = anchor {
            frame = frame.key(key);
        }
        // A remote cannot reach a button inside a tile, so there it has none.
        if !t.tv && (self.reveal.is_some() || more.is_some()) {
            frame = frame.children(reveal(t, w, h, hovered, self.reveal, more));
        }
        if let Some(p) = self.progress {
            frame = frame.child(
                el().absolute(INSET, h - INSET - 3.0)
                    .w(w - 2.0 * INSET)
                    .child(kit::progress(t, p).a11y_hidden()),
            );
        }
        if !self.badges.is_empty() {
            frame = frame.child(
                col()
                    .absolute(INSET, INSET)
                    .items_start()
                    .gap(2.)
                    .children(self.badges.iter().map(|b| over_art_badge(t, b))),
            );
        }
        if let Some(mark) = self.mark.as_ref().filter(|m| m.leads()) {
            frame = frame.child(seen(t, mark).absolute(INSET, INSET));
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
            .radius(radius::R3 + RING)
            .border(RING, t.fg.alpha(0.35))
            .a11y_hidden();
        let ring = if hovered {
            Some(ring)
        } else if t.tv {
            None
        } else {
            Some(ring.group_opacity(0.0, 1.0))
        };

        let (width, gap) = kit::ring(t);
        let mut art = el()
            .size(w, h)
            .radius(radius::R3)
            .child(frame)
            .children(ring)
            .focus_ring(width, gap, t.accent_text)
            .focus_ring_radius(radius::R3 + width + gap);
        // Rune rounds each edge to a pixel by itself, and lets go of the rounding while a scale
        // moves. Growing by a few pixels, the picture would drift off its centre and settle again
        // a moment after it stopped. A tile lies on whole points, so it is sharp without the
        // rounding. On a display with a fractional scale it isn't, and keeps it.
        art = art.pixel_snap(t.scale.fract() != 0.0);
        let grown = if t.tv { TV_GROW } else { 1.0 + 2.0 * GROW / w };
        art = if hovered {
            art.scale(grown)
        } else {
            art.group_scale(grown)
        };
        if self.pose == Pose::Focused {
            art = art.outline(2.0, 2.0, t.accent_text);
        }

        let tile = col()
            .w(w)
            .role("button")
            .label(label)
            .focusable(true)
            .hover_motion(motion::SETTLE, motion::SETTLE)
            .press_scale(0.98)
            .child(art);
        // At a desk the keyboard's focus is a ring alone, because the buttons a pointer
        // brings up are not its to press.
        let tile = if t.tv {
            tile.hover_group()
        } else {
            tile.hover_group_pointer()
        };
        match self.caption {
            Caption::Below => {
                tile.children(caption::caption(t, &self.title, self.meta.as_deref(), w))
            }
            Caption::Queue(status) => tile.children(caption::queue(
                t,
                &self.title,
                self.meta.as_deref(),
                &status,
                w,
            )),
            Caption::Hidden => tile,
        }
    }
}

/// A technical badge over artwork: `kit::Badge` in its over-artwork look, on the scrim.
pub fn over_art_badge(t: &Theme, label: &str) -> El {
    row()
        .h(if t.tv { 21. } else { 17. })
        .px(6.)
        .max_w(96.)
        .center()
        .radius(radius::FULL)
        .fill(t.ink.alpha(0.72))
        .border(1., t.on_ink.alpha(0.2))
        .child(
            text(label.to_owned())
                .font(TextStyle {
                    tracking: 0.65,
                    ..TextStyle::new(if t.tv { 14. } else { 11. }, 600.)
                        .family(font::TEXT)
                        .lh(if t.tv { 17. } else { 14. })
                })
                .color(t.on_ink)
                .truncate()
                .shrink()
                .min_w(0.),
        )
        .a11y_hidden()
}

/// The play affordance inside a larger press target. The target still
/// handles keyboard focus and the rest of the artwork opens the item.
pub fn play_button(t: &Theme, small: bool) -> El {
    let (glyph, side) = if small {
        (&icons::PLAY_36, 36.)
    } else {
        (&icons::PLAY_44, PLAY)
    };
    icon(glyph, side)
        .color(t.on_accent)
        .radius(radius::FULL)
        .fill(t.accent)
        .shadow(2., 8., t.ink.alpha(0.35))
        .hover_scale(1.08)
        .press_scale(0.96)
        .hover_motion(motion::SNAP, motion::SNAP)
}

/// Opens the other actions, in the corner of the artwork.
pub fn more_button(t: &Theme) -> El {
    icon(&icons::MORE_34, 34.)
        .color(t.on_ink)
        .radius(radius::R3)
        .fill(t.ink.alpha(0.64))
        .hover_fill(t.ink.alpha(0.90))
        .hover_motion(motion::SNAP, motion::SNAP)
}

/// The artwork stays visible behind both controls. Only the buttons
/// themselves act on a press. The rest falls through to the tile.
///
/// These fade with the tile's own hover. A curve of their own, `group_motion`, would have Rune
/// look at every tile on the page in every frame of a scroll.
fn reveal(
    t: &Theme,
    w: f32,
    h: f32,
    shown: bool,
    play: Option<El>,
    more: Option<El>,
) -> impl Iterator<Item = El> {
    let shade = el()
        .absolute(0., 0.)
        .size(w, h)
        .linear_gradient(
            0.,
            [
                (0., t.ink.alpha(0.44)),
                (0.32, t.ink.alpha(0.08)),
                (1., t.ink.alpha(0.04)),
            ],
        )
        .a11y_hidden();
    let play = play.map(|b| b.absolute(((w - PLAY) / 2.).round(), ((h - PLAY) / 2.).round()));
    let more = more.map(|b| b.absolute(w - 46., h - 48.));
    std::iter::once(shade)
        .chain(play)
        .chain(more)
        .map(move |el| if shown { el } else { el.group_opacity(0., 1.) })
}

/// Shows `el` while its hover group is hovered, with no fade. Fading something with children
/// draws them to a layer of their own, and one layer in a page makes Rune repaint the whole
/// page for as long as it scrolls. The pointer meets a tile on nearly every wheel notch, so
/// the fade would cost most of the scroll. Something without children can fade.
pub fn on_hover(el: El) -> El {
    el.group_opacity(0., 1.)
        .group_motion(Anim::INSTANT, Anim::INSTANT)
}

/// The look of a picture whose card is under the remote: it grows and gets the ring, and the
/// words below stay as they are. The card is the hover group.
pub fn on_remote(picture: El, t: &Theme) -> El {
    let (width, gap) = kit::ring(t);
    // On the picture itself its rounded corners would cut the ring off.
    col()
        .items_start()
        .radius(radius::R3)
        .child(picture)
        .focus_ring(width, gap, t.accent_text)
        .focus_ring_radius(radius::R3 + width + gap)
        .group_scale(TV_GROW)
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

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    const SHAPES: [(Shape, f32); 2] = [(Shape::Poster, 189.), (Shape::Still, 395.)];

    fn view(&(shape, w): &(Shape, f32), _: &mut rune::Cx<(Shape, f32)>) -> El {
        let t = crate::theme::derive(rune::hex("#ef4444").unwrap(), 25., 0.008, 0.15, true);
        el().size(800., 600.).child(
            el().absolute(41., 40.).child(
                Tile::new(shape, Picture::still("Die Wache"), "Die Wache")
                    .width(w)
                    .caption(false)
                    .build(&t)
                    .key("tile"),
            ),
        )
    }

    /// The edges of the picture as each frame draws them, as the pointer enters and leaves.
    fn hovered(shape: Shape, w: f32, scale: f32) -> Vec<[f32; 4]> {
        let env = Env {
            scale,
            ..Env::default()
        };
        let mut rt = Runtime::new((shape, w), view, (800., 600.), env);
        (0..80)
            .map(|frame| {
                match frame {
                    10 => rt.pointer_move(60., 60.),
                    45 => rt.pointer_move(790., 590.),
                    _ => {}
                }
                rt.frame(1. / 60.);
                let drawn = rt.instances().iter();
                let [x, y, dx, dy] = drawn
                    .map(|i| i.rect)
                    .find(|r| r[2] >= w * scale)
                    .expect("the picture is drawn");
                [x, y, x + dx, y + dy]
            })
            .collect()
    }

    #[test]
    fn a_picture_grows_and_shrinks_about_a_centre_that_stays_put() {
        for scale in [1., 2.] {
            for (shape, w) in SHAPES {
                let frames = hovered(shape, w, scale);
                let rest = frames[5];
                assert_eq!(rest.map(f32::fract), [0.; 4], "sharp at rest");
                for f in &frames {
                    for a in 0..2 {
                        let off = (f[a] + f[a + 2] - rest[a] - rest[a + 2]) / 2.;
                        assert!(
                            off.abs() < 0.02,
                            "{shape:?} at {scale}: {f:?}, rest {rest:?}"
                        );
                    }
                }
                // Out and back once each, with no second move once it has arrived.
                let widths: Vec<f32> = frames.iter().map(|f| f[2] - f[0]).collect();
                let grow = |w: &[f32]| w.windows(2).all(|w| w[1] >= w[0] - 0.01);
                assert!(grow(&widths[..45]), "{widths:?}");
                assert!(grow(
                    &widths[45..].iter().rev().copied().collect::<Vec<_>>()
                ));
                let full = widths[44] - widths[5];
                assert!((full - 2. * GROW * scale).abs() < 0.05, "grew by {full}");
                assert_eq!(widths[79], widths[5]);
            }
        }
    }
}
