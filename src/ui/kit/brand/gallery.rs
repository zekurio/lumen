//! Lumen marks, type and credits at their native sizes.

use rune::{Color, Cx, El, col, row, text};

use super::{billing, loader, lockup_on_art, mark, wordmark};
use crate::app::State;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::{font, kit, screens};

const SIZES: [f32; 7] = [16.0, 20.0, 24.0, 32.0, 48.0, 72.0, 128.0];

fn credits() -> impl Iterator<Item = (&'static str, String)> {
    [
        ("Directed by", "Mara Lindqvist"),
        ("Starring", "Leila Haddad, Tomasz Oren, Per Aaltonen"),
        ("Written by", "Jonas Feld"),
        ("Camera", "Anneke Ruys"),
        ("Music by", "Ilse Brandt"),
        ("Edited by", "Sanne Vliet"),
    ]
    .into_iter()
    .map(|(role, names)| (role, names.to_owned()))
}

/// A sample over its caption.
fn captioned(t: &Theme, caption: &str, body: El) -> El {
    col()
        .gap(space::S2)
        .items_center()
        .child(body)
        .child(text(caption.to_owned()).font(font::CAPTION).color(t.fg_3))
}

/// A row of samples on a panel of `fill`.
fn panel(fill: Color, items: impl IntoIterator<Item = El>) -> El {
    row()
        .gap(space::S5)
        .padding(space::S5)
        .radius(radius::R3)
        .fill(fill)
        .items_end()
        .flex_wrap()
        .children(items)
}

/// Every variant and state of what this module builds. The `kit-brand` scene shows it.
pub fn gallery(_s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let sizes = panel(
        t.surface_1,
        SIZES.map(|size| captioned(t, &format!("{size:.0} pt"), mark(t, size))),
    );
    let words = panel(
        t.surface_1,
        [18., 22., 32., 48.].map(|size| wordmark(t, size)),
    );
    let identities = panel(t.ink, [28., 42., 64.].map(|size| lockup_on_art(t, size)));
    let loading = panel(t.surface_1, [16., 28., 32.].map(|size| loader(t, cx, size)));
    screens::gallery::page(
        t,
        kit::gallery_page(
            t,
            crate::NAME,
            [
                kit::specimen(t, "Welcome", identities),
                kit::specimen(t, "Window mark", sizes),
                kit::specimen(t, "Wordmark", words),
                kit::specimen(t, "Loading", loading),
                kit::specimen(t, "Credits", billing(t, credits(), false)),
            ],
        ),
    )
}
