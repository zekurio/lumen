//! Text links. Only the words change, even when the press target has padding.

use std::ops::Range;

use rune::{Anim, Cursor, El, Link, LinkPaint, TextStyle, el, row, text};

use crate::theme::{Theme, tok::radius};

/// One destination within a line of prose. Rune follows the glyphs across line breaks.
pub fn inline(t: &Theme, range: Range<usize>, key: &str) -> Link {
    let active = LinkPaint::new()
        .color(t.accent_text)
        .underline(t.accent_text);
    Link::new(range, key).hover(active)
}

/// A single label. The whole target takes the press, but the line stops at the last letter.
pub fn label(t: &Theme, words: &'static str, style: TextStyle) -> El {
    let bottom = ((style.line_height - style.size) * 0.5 - 1.).max(0.);
    let line = el()
        .pin(Some(0.), None, Some(0.), Some(bottom))
        .h(1.)
        .fill(t.accent_text)
        .group_opacity(0., 1.);
    let label = el()
        .a11y_hidden()
        .child(
            text(words)
                .font(style)
                .color(t.fg)
                .group_color(t.accent_text),
        )
        .child(line);
    let link = row()
        .center()
        .role("link")
        .label(words)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .radius(radius::R1)
        .hover_group()
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
        .child(label);
    super::focus_ring(link, t)
}
