//! A shelf, `.k-shelf`: a heading row over a row of tiles that scrolls sideways. The row lines
//! up with the page margin and bleeds to the window edge.

use std::rc::Rc;

use rune::{El, Tx, col, row, spacer, text};

use crate::app::State;
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{font, icons, kit};

/// What a shelf's "See all" does.
pub type Action = Rc<dyn Fn(&mut State, &mut Tx)>;

/// Room around the tiles inside the scrolling row, so the hover ring, the 2% scale and the
/// focus ring are not clipped by the viewport.
const BLEED: f32 = 6.0;

/// A titled, sideways scrolling row of tiles.
#[must_use]
pub struct Shelf {
    key: String,
    title: String,
    see_all: Option<Action>,
    tiles: Vec<El>,
    compact: bool,
}

impl Shelf {
    /// A shelf keyed `key`. The key names the scrolling row, so it must be unique on the page:
    /// the arrows page the row through it and `Tx::scroll_to_x(format!("{key}-row"), ..)` moves it.
    pub fn new(key: &str, title: &str) -> Self {
        Shelf {
            key: key.to_owned(),
            title: title.to_owned(),
            see_all: None,
            tiles: Vec::new(),
            compact: false,
        }
    }

    /// The tiles, each built and keyed by the caller. Give every tile a key unique in the shelf.
    pub fn tiles(mut self, tiles: impl IntoIterator<Item = El>) -> Self {
        self.tiles.extend(tiles);
        self
    }

    /// Shows "See all" at the end of the heading row.
    pub fn see_all(mut self, action: impl Fn(&mut State, &mut Tx) + 'static) -> Self {
        self.see_all = Some(Rc::new(action));
        self
    }

    /// Below 960 points wide: the 24 point margin, a smaller heading and 12 point gaps.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// The key of the scrolling row.
    pub fn row_key(key: &str) -> String {
        format!("{key}-row")
    }

    pub fn build(self, t: &Theme) -> El {
        let margin = if self.compact {
            size::MARGIN_COMPACT
        } else {
            size::MARGIN
        };
        let (gap, head_gap, head_font) = if self.compact {
            (space::S3, space::S2, font::HEAD_S)
        } else {
            (space::S4, space::S3, font::HEAD_M)
        };
        let row_key = Self::row_key(&self.key);

        let mut head = row()
            .w_full()
            .px(margin)
            .gap(space::S3)
            .items_center()
            .child(
                text(self.title.clone())
                    .font(head_font)
                    .color(t.fg)
                    .role("heading")
                    .shrink(),
            )
            .child(spacer());
        if let Some(action) = self.see_all.clone() {
            head = head.child(
                see_all(t)
                    .key(format!("{}-see-all", self.key))
                    .label(format!("See all {}", self.title.to_lowercase()))
                    .on_press(move |s: &mut State, tx: &mut Tx| action(s, tx)),
            );
        }
        if !self.tiles.is_empty() {
            head = head.child(
                row()
                    .gap(2.0)
                    .child(arrow(t, &self.key, &row_key, -1, margin))
                    .child(arrow(t, &self.key, &row_key, 1, margin)),
            );
        }

        // The row scrolls inside a viewport as wide as the shelf. Its padding puts the first
        // tile on the page margin and lets the last one scroll clear of the window edge.
        let tiles = row()
            .key(format!("{}-tiles", self.key))
            .role("group")
            .label(self.title.clone())
            .gap(gap)
            .items_start()
            .px(margin)
            .py(BLEED)
            .focus_group()
            .children(self.tiles);
        let strip = col()
            .key(row_key)
            .w_full()
            .scroll_x()
            .scroll_x_wheel(true)
            .scroll_margin(margin)
            .child(tiles);

        col()
            .key(self.key)
            .w_full()
            .child(head.mb(head_gap - BLEED))
            .child(strip)
    }
}

/// "See all": quiet text that you press, so it is round under the pointer.
fn see_all(t: &Theme) -> El {
    let style = rune::TextStyle::new(13.0, 500.0)
        .family(font::TEXT)
        .lh(13.0);
    let el = row()
        .h(size::CONTROL_SM)
        .px(10.0)
        .center()
        .radius(radius::FULL)
        .role("link")
        .focusable(true)
        .hover_group()
        .hover_fill(t.line)
        .press_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .child(
            text("See all")
                .font(style)
                .color(t.fg_3)
                .group_color(t.fg)
                .a11y_hidden(),
        );
    kit::focus_ring(el, t)
}

/// A paging arrow. It moves the row by its visible width less one margin, so the tile cut at
/// the edge comes back whole on the next page.
fn arrow(t: &Theme, shelf: &str, row_key: &str, dir: i8, margin: f32) -> El {
    let (glyph, name, label) = if dir < 0 {
        (&icons::CHEVRON_LEFT, "prev", "Scroll back")
    } else {
        (&icons::CHEVRON_RIGHT, "next", "Scroll on")
    };
    let row_key = row_key.to_owned();
    kit::IconButton::new(glyph, label)
        .sm()
        .build(t)
        .key(format!("{shelf}-{name}"))
        .on_press(move |_: &mut State, tx: &mut Tx| {
            let target = row_key.clone();
            tx.read_scroll_offset(row_key.clone(), move |_: &mut State, pos, tx| {
                let Some(pos) = pos else { return };
                let page = (pos.viewport[0] - margin).max(margin);
                let x = (pos.offset[0] + f32::from(dir) * page).clamp(0.0, pos.max[0].max(0.0));
                tx.scroll_to(target, x, 0.0);
            });
        })
}
