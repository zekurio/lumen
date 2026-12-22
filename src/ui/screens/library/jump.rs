//! The jump bar: "#" and A to Z down the right edge of a library sorted by title. Pressing a
//! letter scrolls to the first title filed under it.

use rune::{El, TextStyle, Tx, col, memo, row, text};

use super::{Kept, tile_key};
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::model::{Id, SortBy};
use crate::theme::{Theme, tok::radius};
use crate::ui::{font, kit};

/// The room the grid leaves at its right edge for the bar: 16 to the tiles, 20 for the
/// letters and 12 to the window.
pub const GUTTER: f32 = 48.0;
/// The bar's own width and its distance from the window's edge.
const WIDTH: f32 = 20.0;
const EDGE: f32 = 12.0;
/// The window height the 27 letters need under the header and the toolbar.
const TALL_FROM: f32 = 540.0;
const LETTERS: &str = "#ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Whether the library shows the bar: it is sorted by title, which is the only order the
/// letters follow, and the window is tall enough for all of them.
pub fn shows(kept: &Kept, window_height: f32) -> bool {
    kept.query.sort == SortBy::Title && window_height >= TALL_FROM
}

/// The key of the letter's button.
pub fn letter_key(letter: char) -> String {
    format!("library-jump-{letter}")
}

/// The bar for the shown items, in their order, laid over the right edge of an area `width`
/// points wide. A letter with no title under it is dimmed and takes no press.
pub fn bar(t: &Theme, targets: &[Option<Id>; 27], ids_hash: u64, width: f32) -> El {
    let version = (t.fingerprint(), ids_hash, width.to_bits());
    memo("library-jump", version, || {
        let style = TextStyle::new(11.0, 600.0).family(font::TEXT).lh(11.0);
        let mut bar = col()
            .key("library-jump")
            .absolute(width - EDGE - WIDTH, 0.0)
            .w(WIDTH)
            .h_full()
            .pt(4.0)
            .pb(16.0)
            .justify_between()
            .items_center()
            .role("group")
            .label(tr("Jump to a letter"));
        for (idx, letter) in LETTERS.chars().enumerate() {
            let first = targets[idx].clone();
            let cell = row().w(WIDTH).h(13.0).center().radius(radius::R1);
            bar = bar.child(match first {
                Some(id) => kit::focus_ring(
                    cell.key(letter_key(letter))
                        .role("button")
                        .label(trf!("Jump to {letter}", letter))
                        .focusable(true)
                        .hover_group()
                        .hover_fill(t.surface_2)
                        .child(
                            text(letter.to_string())
                                .font(style)
                                .color(t.fg_3)
                                .group_color(t.fg)
                                .a11y_hidden(),
                        )
                        .on_press(move |_: &mut State, tx: &mut Tx| {
                            let key = tile_key(&id);
                            tx.scroll_into_view(key.clone());
                            tx.focus_when_shown(key, false);
                        }),
                    t,
                ),
                None => cell.a11y_hidden().child(
                    text(letter.to_string())
                        .font(style)
                        .color(t.fg_4)
                        .opacity(0.5),
                ),
            });
        }
        bar
    })
}
