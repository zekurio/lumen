//! The `kit-art` scene: placeholder pictures for titles from the boards, every scene, the
//! lettering, each scrim with and without grain, and the grain enlarged.

use rune::{Cx, El, col, el, text};

use crate::app::State;
use crate::theme::{Theme, tok::radius, tok::space};
use crate::ui::picture::Picture;
use crate::ui::{font, kit, screens};

use super::{grain, scrim};

/// Posters from `layouts.html` and `kit.html`.
const POSTERS: [&str; 12] = [
    "Salt Road",
    "Nachtzug",
    "Orbit Nine",
    "Glashaus",
    "Paper Tigers",
    "Kaltes Wasser",
    "Feldweg",
    "Marrow",
    "Seven Kilometres North",
    "Die Wache",
    "The Long Harvest",
    "Low Tide Club",
];

/// Stills with the scenes the boards force on them.
const STILLS: [(&str, Option<u8>); 12] = [
    ("Tidewater e7", Some(3)),
    ("Ember Station", Some(1)),
    ("The Quiet Mile", Some(0)),
    ("Die Wache", Some(3)),
    ("Low Tide Club", Some(0)),
    ("Ember Station", Some(4)),
    ("Tidewater 2x06", Some(3)),
    ("Tidewater 2x07", Some(1)),
    ("Tidewater 2x08", Some(4)),
    ("Tidewater harbour", Some(0)),
    ("The Breakwater", Some(3)),
    ("Copperhead Bay", None),
];

/// Squares, with lettering.
const SQUARES: [&str; 8] = [
    "Brine",
    "Kiln",
    "Second Sun",
    "Winterkorn",
    "Ashfall",
    "Static Garden",
    "Hollow Season",
    "Northbound",
];

const SCENES: [&str; 6] = [
    "0 dusk",
    "1 lit figure",
    "2 diagonal light",
    "3 hills in haze",
    "4 blinds",
    "5 disc",
];

/// A picture rounded and clipped as a tile does it, with what lies over it.
fn framed(t: &Theme, picture: &Picture, w: f32, h: f32, over: impl IntoIterator<Item = El>) -> El {
    el().size(w, h)
        .radius(radius::R2)
        .clip_rounded(radius::R2)
        .child(picture.el(t, w, h))
        .children(over)
}

/// A sample with its caption under it.
fn captioned(t: &Theme, body: El, caption: &str) -> El {
    col()
        .gap(space::S2)
        .child(body)
        .child(text(caption.to_owned()).font(font::CAPTION).color(t.fg_3))
}

/// A scrim over a bright picture, once alone and once with grain.
fn scrim_pair(
    t: &Theme,
    name: &str,
    size: [f32; 2],
    scrim_at: [f32; 4],
    make: fn(&Theme, f32, f32) -> El,
) -> El {
    let [w, h] = size;
    let [x, y, sw, sh] = scrim_at;
    let bright = Picture::still("Second Sun");
    let sample = |grained: bool| {
        let mut over = make(t, sw, sh);
        if grained {
            over = scrim::with_grain(over, sw, sh);
        }
        framed(t, &bright, w, h, [over.absolute(x, y)])
    };
    col()
        .gap(space::S2)
        .child(kit::samples([sample(false), sample(true)]).key(format!("scrim-{name}")))
        .child(
            text(format!("{name}, alone and with grain"))
                .font(font::CAPTION)
                .color(t.fg_3),
        )
}

/// Every variant of the artwork. The `kit-art` scene shows it.
pub fn gallery(_s: &State, t: &Theme, _cx: &mut Cx<State>) -> El {
    let posters = kit::samples(POSTERS.iter().map(|title| {
        captioned(
            t,
            framed(t, &Picture::poster(title), 136.0, 204.0, []),
            title,
        )
    }));

    let stills = kit::samples(STILLS.iter().map(|(seed, scene)| {
        let mut picture = Picture::still(seed);
        picture.scene = *scene;
        let caption = match scene {
            Some(n) => format!("{seed}, scene {n}"),
            None => (*seed).to_owned(),
        };
        captioned(t, framed(t, &picture, 288.0, 162.0, []), &caption)
    }));

    let squares = kit::samples(SQUARES.iter().map(|title| {
        captioned(
            t,
            framed(t, &Picture::poster(title), 136.0, 136.0, []),
            title,
        )
    }));

    let scenes = kit::samples((0u8..6).map(|n| {
        captioned(
            t,
            framed(t, &Picture::poster("Lumen").scene(n), 136.0, 204.0, [])
                .key(format!("scene-{n}")),
            SCENES[n as usize],
        )
    }));

    let lettering = kit::samples(
        [
            ("Feldweg", "Bottom"),
            ("Nachtzug", "Top"),
            ("Salt Road", "Bottom, dark"),
            ("Rust Belt Hymn", "Top, dark"),
        ]
        .map(|(title, caption)| {
            captioned(
                t,
                framed(t, &Picture::poster(title), 160.0, 240.0, []),
                caption,
            )
        }),
    );

    let board_pair = {
        let (w, h) = (600.0, 150.0);
        let pair = |grained: bool| {
            let mut over = scrim::sample(t, w, h);
            if grained {
                over = scrim::with_grain(over, w, h);
            }
            framed(
                t,
                &Picture::still("Tidewater").scene(0),
                w,
                h,
                [over.absolute(0.0, 0.0)],
            )
        };
        captioned(
            t,
            kit::samples([pair(false), pair(true)]),
            "The board's pair: Tidewater, scrim alone and with grain",
        )
    };

    let scrims = col()
        .gap(space::S5)
        .child(board_pair)
        .child(scrim_pair(
            t,
            "home hero",
            [560.0, 240.0],
            [0.0, 0.0, 560.0, 240.0],
            scrim::home_hero,
        ))
        .child(scrim_pair(
            t,
            "detail hero",
            [560.0, 240.0],
            [0.0, 0.0, 560.0, 240.0],
            scrim::detail_hero,
        ))
        .child(scrim_pair(
            t,
            "header",
            [560.0, 120.0],
            [0.0, 0.0, 560.0, 48.0],
            scrim::header,
        ))
        .child(scrim_pair(
            t,
            "tile bottom",
            [288.0, 162.0],
            [0.0, 162.0 * 0.4, 288.0, 162.0 * 0.6],
            scrim::tile_bottom,
        ))
        .child(scrim_pair(
            t,
            "player top",
            [560.0, 315.0],
            [0.0, 0.0, 560.0, 168.0],
            scrim::player_top,
        ))
        .child(scrim_pair(
            t,
            "player bottom",
            [560.0, 315.0],
            [0.0, 195.0, 560.0, 120.0],
            scrim::player_bottom,
        ))
        .child(scrim_pair(
            t,
            "sign in",
            [360.0, 240.0],
            [0.0, 0.0, 360.0, 240.0],
            scrim::sign_in,
        ))
        .child(scrim_pair(
            t,
            "theme preview",
            [280.0, 132.0],
            [0.0, 0.0, 280.0, 132.0],
            scrim::theme_preview,
        ));

    let square = || el().size(256.0, 256.0).clip_rounded(radius::R2);
    // A long dark ramp, the kind that bands without grain.
    let ramp = |grained: bool| {
        let mut ramp = square().linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [(0.0, t.ink), (1.0, t.ink.mix(t.on_ink, 0.1))],
        );
        if grained {
            ramp = ramp.child(grain::grain(256.0, 256.0));
        }
        ramp
    };
    let grain_samples = kit::samples([
        captioned(
            t,
            square()
                .fill(t.fg_4)
                .child(grain::enlarged(256.0, 256.0, 4.0))
                .key("grain-enlarged"),
            "Enlarged 4 times, full strength",
        ),
        captioned(
            t,
            square()
                .fill(t.fg_4)
                .child(grain::enlarged(256.0, 256.0, 1.0)),
            "Full strength",
        ),
        captioned(t, ramp(false), "Dark ramp alone"),
        captioned(t, ramp(true), "Dark ramp with grain"),
    ]);

    screens::gallery::page(
        t,
        kit::gallery_page(
            t,
            "Artwork",
            [
                kit::specimen(t, "Posters", posters),
                kit::specimen(t, "Stills", stills),
                kit::specimen(t, "Squares", squares),
                kit::specimen(t, "Scenes", scenes),
                kit::specimen(t, "Lettering", lettering),
                kit::specimen(t, "Scrims", scrims),
                kit::specimen(t, "Grain", grain_samples),
            ],
        ),
    )
}

/// The artwork gallery keeps no state.
pub fn gallery_setup(_s: &mut State) {}
