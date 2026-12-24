//! A shelf, `.k-shelf`: a heading row over a row of tiles that scrolls sideways. Every page
//! starts and ends at the same margins as the heading.

use std::rc::Rc;

use rune::{Cx, El, ScrollSnapAlign, ScrollSnapType, Tx, col, row, spacer, text};

use crate::app::State;
use crate::i18n::{mid_sentence, tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{font, icons, kit};

/// What a shelf's "See all" does.
pub type Action = Rc<dyn Fn(&mut State, &mut Tx)>;

/// Room around the tiles inside the scrolling row, so the hover ring, the grown artwork and the
/// focus ring are not clipped by the viewport.
const BLEED: f32 = 6.0;

/// A titled, sideways scrolling row of tiles.
#[must_use]
pub struct Shelf {
    key: String,
    title: String,
    controls: Option<El>,
    see_all: Option<Action>,
    tiles: Vec<El>,
    compact: bool,
    paging: (bool, bool),
}

impl Shelf {
    /// A shelf keyed `key`. The key names the scrolling row, so it must be unique on the page:
    /// the arrows page the row through it and `Tx::scroll_to_x(format!("{key}-row"), ..)` moves it.
    pub fn new(key: &str, title: &str) -> Self {
        Shelf {
            key: key.to_owned(),
            title: title.to_owned(),
            controls: None,
            see_all: None,
            tiles: Vec::new(),
            compact: false,
            paging: (true, true),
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

    /// Paging is useful only when the row extends past the page margin.
    pub fn paging(mut self, directions: (bool, bool)) -> Self {
        self.paging = directions;
        self
    }

    /// Optional controls after the title, such as a season selector.
    pub fn controls(mut self, controls: El) -> Self {
        self.controls = Some(controls);
        self
    }

    /// Observe just the two edges. Scrolling through the middle of a
    /// long row does not invalidate its tiles on every frame.
    pub fn directions(
        s: &State,
        cx: &Cx<State>,
        first: &str,
        count: usize,
        tile_w: f32,
    ) -> (bool, bool) {
        if s.tv_mode() {
            return (false, false);
        }
        let width = cx.window_width();
        let margin = size::margin(width);
        let gap = if width < size::COMPACT_BELOW {
            space::S3
        } else {
            space::S4
        };
        let overflow = count as f32 * (tile_w + gap) - gap - (width - 2. * margin);
        if overflow < 0.5 {
            return (false, false);
        }
        cx.window_layout_with(first, move |rect| {
            let x = margin - rect[0];
            (x > 0.5, x < overflow - 0.5)
        })
        .unwrap_or((false, true))
    }

    /// The key of the scrolling row.
    pub fn row_key(key: &str) -> String {
        format!("{key}-row")
    }

    pub fn build(self, t: &Theme) -> El {
        let margin = size::page_margin(self.compact);
        let (gap, head_gap, head_font) = if self.compact {
            (space::S3, space::S2, font::HEAD_M)
        } else {
            (space::S4, space::S3, font::HEAD_L)
        };
        let row_key = Self::row_key(&self.key);

        let mut head = row()
            .w_full()
            .px(margin)
            .min_h(size::CONTROL)
            .gap(space::S3)
            .items_center()
            .child(
                text(self.title.clone())
                    .font(head_font)
                    .color(t.fg)
                    .role("heading")
                    .shrink(),
            )
            .children(self.controls)
            .child(spacer());
        if let Some(action) = self.see_all.clone() {
            head = head.child(
                see_all(t)
                    .key(format!("{}-see-all", self.key))
                    .label(trf!("tile.see_all_of", title = mid_sentence(&self.title)))
                    .on_press(move |s: &mut State, tx: &mut Tx| action(s, tx)),
            );
        }
        let (back, forward) = self.paging;
        if (back || forward) && !self.tiles.is_empty() {
            head = head.child(
                row()
                    .gap(space::S1)
                    .child(arrow(t, &self.key, &row_key, -1, gap, back))
                    .child(arrow(t, &self.key, &row_key, 1, gap, forward)),
            );
        }

        // Clip the neighbouring page in the gutter, with just enough room
        // around both edges for the focus outline and hover scale.
        let tiles = row()
            .key(format!("{}-tiles", self.key))
            .role("group")
            .label(self.title.clone())
            .gap(gap)
            .items_start()
            .padding(BLEED)
            .focus_group()
            .focus_group_axis(rune::FocusGroupAxis::Horizontal)
            .focus_group_wrap(false)
            .children(
                self.tiles
                    .into_iter()
                    .map(|tile| tile.scroll_snap_align(ScrollSnapAlign::Start)),
            );
        let strip = col()
            .key(row_key)
            .w_full()
            .scroll_x()
            .clip_x()
            // Without this the row keeps a painted margin of its own, sized by the sliver in view.
            // A row entering the page then runs out of it every few frames.
            .growth(super::settled())
            .scroll_margin(BLEED)
            .scroll_snap_type(ScrollSnapType::x_mandatory())
            .scroll_padding_sides([0., BLEED, 0., BLEED])
            .child(tiles);

        col()
            .key(self.key)
            .w_full()
            .child(head.mb(head_gap - BLEED))
            .child(col().w_full().px(margin - BLEED).child(strip))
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
            text(tr("tile.see_all"))
                .font(style)
                .color(t.fg_3)
                .group_color(t.fg)
                .a11y_hidden(),
        );
    kit::focus_ring(el, t)
}

/// A page spans the visible cards plus the gap to the first card on the next page.
fn arrow(t: &Theme, shelf: &str, row_key: &str, dir: i8, gap: f32, enabled: bool) -> El {
    let (glyph, name, label) = if dir < 0 {
        (&icons::CHEVRON_LEFT, "prev", tr("tile.scroll_back"))
    } else {
        (&icons::CHEVRON_RIGHT, "next", tr("tile.scroll_on"))
    };
    let row_key = row_key.to_owned();
    let button = kit::IconButton::new(glyph, label)
        .tonal(true)
        .disabled(!enabled)
        .build(t)
        .key(format!("{shelf}-{name}"))
        .focusable(false);
    if !enabled {
        return button;
    }
    button.on_press(move |_: &mut State, tx: &mut Tx| {
        let target = row_key.clone();
        tx.read_scroll_offset(row_key.clone(), move |_: &mut State, pos, tx| {
            let Some(pos) = pos else { return };
            let page = (pos.viewport[0] - 2. * BLEED + gap).max(gap);
            let x = (pos.offset[0] + f32::from(dir) * page).clamp(0.0, pos.max[0].max(0.0));
            tx.scroll_to(target, x, 0.0);
        });
    })
}
