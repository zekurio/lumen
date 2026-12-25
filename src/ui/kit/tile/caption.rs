//! Let Rune shape titles in the user's language. Long titles get a second
//! line without changing the type size or the grid's row height.

use rune::{El, TextStyle, text};

use crate::theme::{Theme, tok::space};
use crate::ui::font;

const TITLE_LINE: f32 = 20.;
const SUB_LINE: f32 = 18.;
const TOP: f32 = space::S2;

/// Where the caption starts. Under the remote a tile and its ring reach further down.
fn top(t: &Theme) -> f32 {
    if t.tv { space::S4 } else { TOP }
}

/// Up to two title lines and a line for metadata.
pub fn height(t: &Theme) -> f32 {
    top(t) + 2. * TITLE_LINE + SUB_LINE
}

/// The lines under the artwork, for the tile to stack below it.
pub fn caption(t: &Theme, title: &str, meta: Option<&str>, width: f32) -> Vec<El> {
    let title = text(title.to_owned())
        .key("caption-title")
        .font(TextStyle::new(17., 600.).family(font::HEAD).lh(TITLE_LINE))
        .color(t.fg)
        .w(width)
        .max_lines(2)
        .mt(top(t))
        .help_when_truncated(title.to_owned())
        .a11y_hidden();
    let meta = meta.map(|meta| {
        text(meta.to_owned())
            .font(font::num(font::BODY.lh(SUB_LINE)))
            .color(t.fg_3)
            .w(width)
            .truncate()
            .a11y_hidden()
    });
    std::iter::once(title).chain(meta).collect()
}

/// Keep the entire still for the episode frame. The title, episode and
/// remaining time also form part of the detail target.
pub fn queue(t: &Theme, title: &str, meta: Option<&str>, status: &str, width: f32) -> Vec<El> {
    let line = |value: &str, style: TextStyle, color| {
        text(value.to_owned())
            .font(style)
            .color(color)
            .w(width)
            .truncate()
            .help_when_truncated(value.to_owned())
            .a11y_hidden()
    };
    let title = line(
        title,
        TextStyle::new(16., 600.).family(font::TEXT).lh(21.),
        t.fg,
    );
    let mut lines = vec![title.mt(top(t))];
    for value in [meta.unwrap_or_default(), status]
        .into_iter()
        .filter(|v| !v.is_empty())
    {
        lines.push(line(value, font::num(font::BODY.lh(18.)), t.fg_3));
    }
    lines
}
