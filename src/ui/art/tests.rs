//! The generator against values computed with `node` from `design/art.js`, and the
//! placeholder through a headless runtime.

use rune::{Env, Runtime, col};

use super::seed::{Plan, hash};
use super::*;
use crate::app::State;

#[test]
fn plans_match_the_boards() {
    // art.js hashes only the first UTF-16 unit of each code point.
    assert_eq!(hash("Die Mühle"), 2_751_195_945);
    assert_eq!(hash("🎬x"), 2_011_340_857);

    let plan = Plan::new("Salt Road", None);
    assert_eq!(plan.kind, 2);
    assert!(!plan.top && plan.dark);
    // Values from design/art.js rounded to three decimal places.
    let values = [plan.h1, plan.h2, plan.h3, plan.x, plan.y, plan.angles[0]];
    let expected = [219.608, 269.180, 316.444, 74.725, 25.078, 113.328];
    for (got, want) in values.into_iter().zip(expected) {
        assert!((got - want).abs() < 5e-4, "{got} against {want}");
    }
}

#[test]
fn a_forced_scene_draws_one_number_fewer() {
    // Forcing skips the draw for the scene, so the lettering draws from one state earlier.
    let free = Plan::new("Salt Road", None);
    let forced = Plan::new("Salt Road", Some(2));
    assert_eq!((free.h1, free.x, free.y), (forced.h1, forced.x, forced.y));
    assert_ne!(free.angles, forced.angles);
    assert_eq!(Plan::new("Lumen", Some(4)).kind, 4);
}

#[test]
fn placeholders_keep_their_size_and_poster_title() {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| {
            let t = s.theme(true);
            col()
                .child(placeholder(&t, &Picture::poster("Salt Road"), 136., 204.).key("poster"))
                .children((0..6).map(|n| {
                    let still = Picture::still("Lumen").scene(n);
                    placeholder(&t, &still, 160., 90.).key(format!("scene-{n}"))
                }))
        },
        (800., 800.),
        Env::default(),
    );
    rt.frame(0.);
    let size = |key: &str| {
        let [_, _, w, h] = rt.presented(key).unwrap().0;
        [w, h]
    };
    assert_eq!(size("poster"), [136., 204.]);
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.text.as_deref() == Some("Salt Road"))
    );
    for n in 0..6 {
        assert_eq!(size(&format!("scene-{n}")), [160., 90.], "scene {n}");
    }
}

#[test]
fn grain_has_visible_light_and_dark_pixels() {
    let tile = grain::tile_rgba(64);
    let pixels = tile.as_chunks::<4>().0;
    for shade in [0, 255] {
        assert!(pixels.iter().any(|p| p[0] == shade && p[3] > 32));
    }
}
