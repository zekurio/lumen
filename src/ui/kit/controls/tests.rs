//! The controls driven through a headless runtime on the gallery scene.

use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};

use crate::app::State;
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 3200.0);

fn runtime() -> Runtime<State> {
    let mut s = State::default().with_demo_server();
    s.debug_view = Some(super::gallery);
    super::gallery_setup(&mut s);
    let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
}

fn click(rt: &mut Runtime<State>, k: &str) {
    rt.click(k);
    rt.frame(1.0 / 60.0);
}

fn flag(rt: &Runtime<State>, k: &'static str) -> bool {
    rt.state.scratch.or(k, false)
}

fn index(rt: &Runtime<State>, k: &'static str) -> usize {
    rt.state.scratch.or(k, usize::MAX)
}

fn number(rt: &Runtime<State>, k: &'static str) -> f32 {
    rt.state.scratch.or(k, f32::NAN)
}

fn text_of(rt: &Runtime<State>, k: &'static str) -> String {
    rt.state.scratch.get::<TextEdit>(k).unwrap().text.clone()
}

#[test]
fn pressing_the_switch_flips_it() {
    let mut rt = runtime();
    assert!(flag(&rt, "controls.switch"));
    click(&mut rt, "switch");
    assert!(!flag(&rt, "controls.switch"));
    click(&mut rt, "switch");
    assert!(flag(&rt, "controls.switch"));
}

#[test]
fn a_disabled_switch_ignores_presses() {
    let mut rt = runtime();
    click(&mut rt, "switch-disabled");
    assert!(flag(&rt, "controls.switch"));
}

#[test]
fn pressing_a_chip_toggles_its_filter() {
    let mut rt = runtime();
    click(&mut rt, "chip-4k");
    let chips: [bool; 5] = rt.state.scratch.or("controls.chips", [false; 5]);
    assert!(chips[1]);
}

#[test]
fn pressing_a_segment_selects_it_and_arrows_move_the_selection() {
    let mut rt = runtime();
    assert_eq!(index(&rt, "controls.season"), 1);
    click(&mut rt, "seg-season-3");
    assert_eq!(index(&rt, "controls.season"), 3);
    key(&mut rt, Key::Left);
    assert_eq!(index(&rt, "controls.season"), 2);
    key(&mut rt, Key::Left);
    assert_eq!(index(&rt, "controls.season"), 1);
    key(&mut rt, Key::Right);
    assert_eq!(index(&rt, "controls.season"), 2);
}

#[test]
fn arrow_keys_home_and_end_move_the_slider() {
    let mut rt = runtime();
    // A press jumps to the pointer: the middle of the track.
    click(&mut rt, "slider");
    let middle = number(&rt, "controls.level");
    assert!((middle - 0.5).abs() < 0.02, "{middle}");
    key(&mut rt, Key::Right);
    let right = number(&rt, "controls.level");
    assert!((right - (middle + 0.05)).abs() < 1e-3, "{right}");
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    let left = number(&rt, "controls.level");
    assert!((left - (middle - 0.05)).abs() < 1e-3, "{left}");
    key(&mut rt, Key::Home);
    assert_eq!(number(&rt, "controls.level"), 0.0);
    key(&mut rt, Key::End);
    assert_eq!(number(&rt, "controls.level"), 1.0);
}

#[test]
fn dragging_the_slider_follows_the_pointer() {
    let mut rt = runtime();
    let info = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("slider"))
        .unwrap();
    let [x, y, w, h] = info.rect;
    let cy = y + h / 2.0;
    rt.pointer_down(x + w * 0.5, cy);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x + w * 0.7, cy);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x + w * 0.9, cy);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x + w * 0.9, cy);
    rt.frame(1.0 / 60.0);
    let v = number(&rt, "controls.level");
    assert!((v - 0.9).abs() < 0.02, "{v}");
}

#[test]
fn a_disabled_slider_ignores_keys() {
    let mut rt = runtime();
    let before = number(&rt, "controls.level");
    click(&mut rt, "slider-disabled");
    key(&mut rt, Key::End);
    assert_eq!(number(&rt, "controls.level"), before);
}

#[test]
fn typing_into_a_field_edits_its_text() {
    let mut rt = runtime();
    click(&mut rt, "field-search-input");
    for ch in ["d", "u", "n", "e"] {
        key(&mut rt, Key::Text(ch.into()));
    }
    assert_eq!(text_of(&rt, "controls.search"), "dune");
    assert!(
        rt.state
            .scratch
            .get::<TextEdit>("controls.search")
            .unwrap()
            .focused
    );
    key(&mut rt, Key::Backspace);
    assert_eq!(text_of(&rt, "controls.search"), "dun");
}

#[test]
fn a_disabled_field_ignores_typing() {
    let mut rt = runtime();
    click(&mut rt, "field-disabled-input");
    key(&mut rt, Key::Text("x".into()));
    assert_eq!(text_of(&rt, "controls.url"), "media.example.org");
}

#[test]
fn the_side_navigation_follows_the_arrow_keys() {
    let mut rt = runtime();
    click(&mut rt, "nav-2");
    assert_eq!(index(&rt, "controls.pane"), 2);
    key(&mut rt, Key::Down);
    assert_eq!(index(&rt, "controls.pane"), 3);
    key(&mut rt, Key::Up);
    key(&mut rt, Key::Up);
    assert_eq!(index(&rt, "controls.pane"), 1);
}

#[test]
fn pressing_a_theme_swatch_selects_it() {
    let mut rt = runtime();
    click(&mut rt, "swatch-2");
    assert_eq!(index(&rt, "controls.swatch"), 2);
}
