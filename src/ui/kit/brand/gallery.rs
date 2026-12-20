//! The `kit-brand` scene: every size and colour of the ear, the wordmark, the grain, the loader
//! and the billing block, in the order the logo board shows them.

use rune::{Color, Cx, El, col, el, icon, row, text};

use super::{
    Cut, billing, ear, ear_cut, ear_mono, ear_wheat, grain, grain_shape, loader, lockup,
    lockup_mono, wordmark,
};
use crate::app::State;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::picture::Picture;
use crate::ui::{font, icons, kit, screens};

const SIZES: [f32; 7] = [16.0, 20.0, 24.0, 32.0, 48.0, 72.0, 128.0];

/// The credits the typography board sets, plus two more to make eight.
pub const CREDITS: &[(&str, &str)] = &[
    ("a film by", "Mara Lindqvist"),
    ("starring", "Leila Haddad"),
    ("starring", "Tomasz Oren"),
    ("starring", "Per Aaltonen"),
    ("written by", "Jonas Feld"),
    ("director of photography", "Anneke Ruys"),
    ("music by", "Ilse Brandt"),
    ("edited by", "Sanne Vliet"),
];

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
    let sizes = |fill: Color| {
        panel(
            fill,
            SIZES
                .iter()
                .map(|&s| captioned(t, &format!("{s}"), ear(t, s).key(format!("ear-{s}")))),
        )
    };
    let colours = panel(
        t.bg,
        [
            captioned(t, "theme, 48", ear(t, 48.0)),
            captioned(t, "one colour, 48", ear_mono(t.fg, 48.0)),
            captioned(t, "one colour, 20", ear_mono(t.fg, 20.0)),
            captioned(t, "wheat, 48", ear_wheat(48.0)),
            captioned(t, "wheat, 20", ear_wheat(20.0)),
            captioned(
                t,
                "app icon",
                el().size(64.0, 64.0)
                    .radius(15.0)
                    .linear_gradient(
                        std::f32::consts::PI,
                        [(0.0, Color::srgb(0xFFF7EA)), (1.0, Color::srgb(0xEEDCBE))],
                    )
                    .items_center()
                    .justify_center()
                    .child(ear_wheat(44.0)),
            ),
        ],
    );
    // The small cut beside the full cut at the same size, forced either way.
    let cuts = panel(
        t.surface_1,
        [
            captioned(t, "16 full", forced(t, 16.0, true)),
            captioned(t, "16 small", forced(t, 16.0, false)),
            captioned(t, "24 full", forced(t, 24.0, true)),
            captioned(t, "24 small", forced(t, 24.0, false)),
        ],
    );
    let words = panel(
        t.bg,
        [22.0, 32.0, 64.0].map(|s| captioned(t, &format!("wordmark {s}"), wordmark(t, s))),
    );
    let lockups = panel(
        t.bg,
        [24.0, 32.0, 48.0].map(|s| {
            captioned(
                t,
                &format!("lockup {s}"),
                lockup(t, s).key(format!("lockup-{s}")),
            )
        }),
    );
    let lockup_mono = panel(
        t.surface_1,
        [captioned(
            t,
            "lockup, one colour",
            lockup_mono(t.fg, 48.0).key("lockup-mono"),
        )],
    );
    let grains = panel(
        t.bg,
        (8..=14).map(|s| {
            let s = s as f32;
            captioned(
                t,
                &format!("{s}"),
                col()
                    .gap(space::S2)
                    .items_center()
                    .child(grain(t.fg, s))
                    .child(grain_shape(t.fg, s))
                    .child(grain(t.accent, s)),
            )
        }),
    );
    let watched = row()
        .gap(space::S5)
        .items_center()
        .child(captioned(
            t,
            "watched",
            el().size(120.0, 72.0)
                .clip_rounded(radius::R2)
                .child(Picture::still("Feldweg").scene(2).el(t, 120.0, 72.0))
                .child(
                    el().size(20.0, 20.0)
                        .radius(radius::FULL)
                        .fill(t.scrim)
                        .items_center()
                        .justify_center()
                        .absolute(94.0, 6.0)
                        .child(grain(t.on_ink, 12.0)),
                ),
        ))
        .child(captioned(t, "loading", loader(t, cx, 16.0).key("loader")))
        .child(captioned(t, "loading, 12", loader(t, cx, 12.0)))
        .child(captioned(
            t,
            "header ear",
            icon(&icons::EAR_MONO, 24.0).color(t.fg),
        ));
    let over_art = el()
        .w(720.0)
        .h(200.0)
        .clip_rounded(radius::R2)
        .child(Picture::still("Tidewater").scene(0).el(t, 720.0, 200.0))
        .child(
            col()
                .size(720.0, 200.0)
                .absolute(0.0, 0.0)
                .padding(space::S5)
                .justify_end()
                .linear_gradient(0.0, [(0.0, t.ink.alpha(0.9)), (1.0, t.ink.alpha(0.1))])
                .child(billing(t, CREDITS, true)),
        );
    let bill = col()
        .gap(space::S5)
        .child(col().w(600.0).child(billing(t, CREDITS, false)))
        .child(over_art);

    screens::gallery::page(
        t,
        kit::gallery_page(
            t,
            "Brand",
            [
                kit::specimen(t, "The ear, on the window", sizes(t.bg)),
                kit::specimen(t, "The ear, on surface 1", sizes(t.surface_1)),
                kit::specimen(t, "Theme, one colour and wheat", colours),
                kit::specimen(t, "Full and small cut", cuts),
                kit::specimen(t, "Wordmark", words),
                kit::specimen(t, "Lockup", lockups),
                kit::specimen(t, "Lockup, one colour", lockup_mono),
                kit::specimen(
                    t,
                    "Grain: kernel icon, turned box, accent",
                    grains.key("grains"),
                ),
                kit::specimen(t, "Where the grain appears", watched),
                kit::specimen(t, "Billing block", bill),
            ],
        ),
    )
}

/// An ear of `size` in a given cut, whatever the size would pick.
fn forced(t: &Theme, size: f32, full: bool) -> El {
    let cut = if full { Cut::Full } else { Cut::Small };
    ear_cut([t.ear_1, t.ear_2, t.ear_3], size, cut)
}

/// Fills `s.scratch` with what the gallery's samples need before the first frame.
pub fn gallery_setup(_s: &mut State) {}
