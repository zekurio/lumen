//! The generator against values computed with `node` from `design/art.js`, and the
//! placeholder through a headless runtime.

use rune::{Cx, El, Env, Runtime, col};

use super::seed::{Plan, Rng, hash};
use super::*;
use crate::app::State;

/// `hash(key)` and the first three raw LCG states, from `art.js` under node.
const RAW: [(&str, u32, [u32; 3]); 7] = [
    (
        "korn",
        3_155_916_347,
        [1_186_100_830, 2_111_203_877, 1_815_745_856],
    ),
    (
        "Salt Road",
        3_865_643_121,
        [2_620_024_604, 560_420_811, 2_927_381_166],
    ),
    (
        "Nachtzug",
        654_861_117,
        [1_079_724_920, 1_071_356_023, 3_706_985_322],
    ),
    (
        "Die Mühle",
        2_751_195_945,
        [3_874_306_676, 823_731_011, 810_381_254],
    ),
    (
        "Tidewater",
        485_707_260,
        [1_131_958_571, 2_266_313_870, 2_907_779_733],
    ),
    (
        "",
        2_166_136_261,
        [2_583_458_912, 33_496_127, 3_184_229_522],
    ),
    (
        "🎬x",
        2_011_340_857,
        [1_146_670_148, 150_498_003, 439_841_302],
    ),
];

#[test]
fn hash_and_generator_match_art_js() {
    for (key, h, states) in RAW {
        assert_eq!(hash(key), h, "{key:?}");
        let mut r = Rng::new(h);
        for state in states {
            assert_eq!(r.next_u32(), state, "{key:?}");
        }
    }
}

/// Scene, hues, position, first angle, top and dark, from `art.js` under node, to 3 places.
#[allow(clippy::type_complexity)]
const PLANS: [(&str, u8, [f64; 6], bool, bool); 7] = [
    (
        "Salt Road",
        2,
        [219.608, 269.180, 316.444, 74.725, 25.078, 113.328],
        false,
        true,
    ),
    (
        "Glashaus",
        2,
        [104.350, 247.038, 267.132, 53.035, 35.630, 127.856],
        false,
        true,
    ),
    (
        "Marrow",
        2,
        [298.347, 359.973, 417.564, 66.330, 30.224, 123.261],
        false,
        true,
    ),
    (
        "Nachtzug",
        1,
        [90.501, 157.918, 212.442, 43.696, 33.660, 0.0],
        true,
        false,
    ),
    (
        "Feldweg",
        3,
        [190.754, 364.563, 407.284, 33.792, 35.829, 0.0],
        false,
        false,
    ),
    (
        "Die Wache",
        0,
        [340.251, 386.823, 442.880, 24.346, 33.690, 0.0],
        true,
        false,
    ),
    (
        "Orbit Nine",
        1,
        [7.210, 134.625, 157.060, 20.200, 40.591, 0.0],
        false,
        false,
    ),
];

#[test]
fn plans_match_the_boards() {
    for (key, kind, numbers, top, dark) in PLANS {
        let p = Plan::new(key, None);
        assert_eq!(p.kind, kind, "{key}");
        let got = [p.h1, p.h2, p.h3, p.x, p.y, p.angles[0]];
        for (g, want) in got.into_iter().zip(numbers) {
            assert!(
                (g - want).abs() < 5e-4,
                "{key}: {got:?} against {numbers:?}"
            );
        }
        assert_eq!((p.top, p.dark), (top, dark), "{key}");
    }
}

#[test]
fn a_forced_scene_draws_one_number_fewer() {
    // Forcing skips the draw for the scene, so the lettering draws from one state earlier.
    let free = Plan::new("Salt Road", None);
    let forced = Plan::new("Salt Road", Some(2));
    assert_eq!((free.h1, free.x, free.y), (forced.h1, forced.x, forced.y));
    assert_ne!(free.angles, forced.angles);
    assert_eq!(Plan::new("korn", Some(4)).kind, 4);
}

fn snapshot(view: fn(&State, &mut Cx<State>) -> El) -> Vec<(String, Option<String>, [f32; 4])> {
    let mut rt = Runtime::new(State::default(), view, (800.0, 600.0), Env::default());
    rt.frame(0.0);
    rt.elements()
        .into_iter()
        .map(|e| (e.path, e.text, e.rect))
        .collect()
}

fn salt_road(s: &State, _cx: &mut Cx<State>) -> El {
    let t = s.theme(true);
    col().child(placeholder(&t, &Picture::poster("Salt Road"), 136.0, 204.0).key("picture"))
}

fn every_scene(s: &State, _cx: &mut Cx<State>) -> El {
    let t = s.theme(true);
    col().children((0..6).map(|n| {
        placeholder(&t, &Picture::still("korn").scene(n), 160.0, 90.0).key(format!("scene-{n}"))
    }))
}

#[test]
fn the_same_seed_gives_the_same_tree() {
    let a = snapshot(salt_road);
    assert_eq!(a, snapshot(salt_road));
    assert!(
        a.iter()
            .any(|(_, text, _)| text.as_deref() == Some("Salt Road"))
    );
}

fn size_of(view: fn(&State, &mut Cx<State>) -> El, key: &str) -> [f32; 2] {
    let mut rt = Runtime::new(State::default(), view, (800.0, 600.0), Env::default());
    rt.frame(0.0);
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| [e.rect[2], e.rect[3]])
        .expect("the picture is laid out")
}

#[test]
fn placeholder_has_the_requested_size() {
    assert_eq!(size_of(salt_road, "picture"), [136.0, 204.0]);
    for n in 0..6 {
        assert_eq!(
            size_of(every_scene, &format!("scene-{n}")),
            [160.0, 90.0],
            "scene {n}"
        );
    }
}

#[test]
fn the_grain_tile_is_built_once_and_repeats() {
    assert!(std::ptr::eq(grain::pixels(), grain::pixels()));
    let n = 64;
    let a = grain::tile_rgba(n);
    assert_eq!(a, grain::tile_rgba(n));
    assert_eq!(a.len(), (n * n * 4) as usize);
    let alpha: Vec<u8> = a.chunks(4).map(|p| p[3]).collect();
    assert!(alpha.iter().any(|&x| x > 32), "the noise shows");
    assert!(
        a.chunks(4).any(|p| p[0] == 0) && a.chunks(4).any(|p| p[0] == 255),
        "it lifts and darkens"
    );
}
