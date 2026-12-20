//! Let Rune shape titles in the user's language. Long titles get a second
//! line without changing the type size or the grid's row height.

use rune::{El, TextStyle, col, text};

use crate::theme::{Theme, tok::space};
use crate::ui::font;

const TITLE_LINE: f32 = 20.;
const SUB_LINE: f32 = 18.;
const TOP: f32 = space::S2;
pub const HEIGHT: f32 = TOP + 2. * TITLE_LINE + SUB_LINE;

pub fn caption(t: &Theme, title: &str, meta: Option<&str>, width: f32) -> El {
    let title = text(title.to_owned())
        .key("caption-title")
        .font(TextStyle::new(17., 600.).family(font::HEAD).lh(TITLE_LINE))
        .color(t.fg)
        .w(width)
        .max_lines(2)
        .help_when_truncated(title.to_owned())
        .a11y_hidden();
    let mut body = col().w(width).pt(TOP).child(title);
    if let Some(meta) = meta {
        body = body.child(
            text(meta.to_owned())
                .font(font::num(font::BODY.lh(SUB_LINE)))
                .color(t.fg_3)
                .w(width)
                .truncate()
                .a11y_hidden(),
        );
    }
    body
}

/// Keep the entire still for the episode frame. The title, episode and
/// remaining time also form part of the detail target.
pub fn queue(t: &Theme, title: &str, meta: Option<&str>, status: &str, width: f32) -> El {
    let line = |value: &str, style: TextStyle, color| {
        text(value.to_owned())
            .font(style)
            .color(color)
            .w_full()
            .truncate()
            .help_when_truncated(value.to_owned())
            .a11y_hidden()
    };
    let mut body = col().w(width).pt(space::S2).child(line(
        title,
        TextStyle::new(16., 600.).family(font::TEXT).lh(21.),
        t.fg,
    ));
    for value in [meta.unwrap_or_default(), status]
        .into_iter()
        .filter(|v| !v.is_empty())
    {
        body = body.child(line(value, font::num(font::BODY.lh(18.)), t.fg_3));
    }
    body
}
