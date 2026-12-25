//! The marks that sit on a tile: the seen pill in a corner and the bar along the bottom.

use rune::{El, icon, row, text};

use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{
    font, icons,
    kit::request::{self, Tone},
};

/// What a tile says about having been seen. A watched item carries a check, a series its
/// unplayed count, and a word such as "Next up" sits in the same pill. There is no unplayed dot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Played to the end. A check in the top right corner.
    Watched,
    /// A series with this many unplayed episodes. An accent pill in the top right corner.
    Unplayed(u32),
    /// A word label such as "Next up", in the top left corner.
    Label(String),
    /// How a request for this title stands, with the words a screen reader says for it.
    Request(Tone, String),
}

impl Mark {
    /// A word label.
    pub fn label(word: &str) -> Self {
        Mark::Label(word.to_owned())
    }

    /// What a screen reader says for the mark.
    pub fn spoken(&self) -> String {
        match self {
            Mark::Watched => tr("tile.watched").to_owned(),
            Mark::Unplayed(1) => tr("tile.unplayed_one").to_owned(),
            Mark::Unplayed(n) => trf!("tile.unplayed", count = n),
            Mark::Label(word) | Mark::Request(_, word) => word.clone(),
        }
    }

    /// Whether the mark goes in the top left corner rather than the top right.
    pub fn leads(&self) -> bool {
        matches!(self, Mark::Label(_))
    }
}

/// The mark in a tile's corner, 24 points high, on the scrim or on the accent for a count. A
/// disc holds only an icon. Words and counts are square, because they are not to be pressed.
/// It reads the night roles, because it always sits on a picture.
pub fn seen(t: &Theme, mark: &Mark) -> El {
    let style = font::num(font::strong(font::LABEL_S));
    let pill = row()
        .h(24.)
        .min_w(24.)
        .center()
        .radius(radius::R2)
        .a11y_hidden();
    match mark {
        Mark::Watched => pill
            .w(24.)
            .radius(radius::FULL)
            .fill(t.accent)
            .child(icon(&icons::CHECK, 16.).color(t.on_accent)),
        Mark::Unplayed(n) => pill
            .px(6.)
            .fill(t.accent)
            .child(text(n.to_string()).font(style).color(t.on_accent)),
        Mark::Label(word) => pill
            .px(space::S2)
            .fill(t.scrim)
            .child(text(word.clone()).font(style).color(t.on_ink)),
        Mark::Request(tone, _) => request::disc(t, *tone, 24.),
    }
}
