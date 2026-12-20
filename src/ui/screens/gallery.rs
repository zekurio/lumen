//! Debug pages that show the design kit as the app draws it: colours, type, icons and every
//! component. The debug scenes in `main.rs` open them and `tests/render.sh` renders them.

use rune::{Cx, El, ScrollSpec, col, el, icon, row, text};

use crate::app::State;
use crate::theme::{Theme, tok::radius, tok::space};
use crate::ui::{font, icons, kit};

/// Wraps a gallery page so it scrolls in a window and renders whole at a tall `--size`.
pub fn page(t: &Theme, body: El) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(t.bg)
        .scroll(ScrollSpec::default())
        .child(body)
}

/// Colours, type and icons.
pub fn tokens(_s: &State, t: &Theme, _cx: &mut Cx<State>) -> El {
    let swatch = |name: &str| {
        let color = t.role(name).unwrap_or_default();
        col()
            .key(format!("role-{name}"))
            .w(132.0)
            .gap(space::S1)
            .child(
                el().h(48.0)
                    .w_full()
                    .radius(radius::R2)
                    .fill(color)
                    .border(1.0, t.line),
            )
            .child(text(name.to_owned()).font(font::CAPTION).color(t.fg_2))
            .child(
                text(color.hex())
                    .font(font::num(font::CAPTION))
                    .color(t.fg_4),
            )
    };
    let colours = row()
        .gap(space::S3)
        .flex_wrap()
        .children(Theme::ROLES.iter().map(|name| swatch(name)));
    let type_roles = col()
        .gap(space::S3)
        .children(font::ROLES.iter().map(|(name, style)| {
            row()
                .gap(space::S4)
                .items_center()
                .child(
                    text((*name).to_owned())
                        .font(font::CAPTION)
                        .color(t.fg_4)
                        .w(88.0),
                )
                .child(
                    text("Tidewater 2024")
                        .key(format!("type-{name}"))
                        .font(*style)
                        .color(t.fg),
                )
        }));
    let glyphs = row()
        .gap(space::S3)
        .flex_wrap()
        .children(icons::ALL.iter().map(|i| {
            col()
                .w(72.0)
                .gap(space::S1)
                .items_center()
                .child(icon(*i, 24.0).color(t.fg))
                .child(text(i.name).font(font::MICRO).color(t.fg_4))
        }));
    page(
        t,
        kit::gallery_page(
            t,
            "Colours, type, icons",
            [
                kit::specimen(t, "Roles", colours),
                kit::specimen(t, "Type", type_roles),
                kit::specimen(t, "Icons", glyphs),
            ],
        ),
    )
}

/// The foundation components.
pub fn kit(_s: &State, t: &Theme, _cx: &mut Cx<State>) -> El {
    page(t, kit::gallery(t))
}
