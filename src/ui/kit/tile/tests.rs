use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::gallery::PRESSED;
use super::*;
use crate::app::State;
use crate::ui;

fn runtime(size: (f32, f32)) -> Runtime<State> {
    let mut s = State::default().with_demo_server();
    s.debug_view = Some(gallery);
    gallery_setup(&mut s);
    let mut rt = Runtime::new(s, ui::view, size, Env::default());
    for f in ui::font::FILES {
        rt.add_font(*f);
    }
    rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
    rt.frame(0.0);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

fn pressed(rt: &Runtime<State>) -> String {
    rt.state.scratch.or(PRESSED, String::new())
}

#[test]
fn artwork_is_a_whole_number_of_points_tall() {
    for shape in [Shape::Poster, Shape::Still, Shape::Square] {
        for w in [136.0, 169.142_86, 343.7] {
            assert_eq!(shape.height(w).fract(), 0.0, "{w} wide");
        }
    }
}

#[test]
fn pressing_a_tile_calls_its_handler() {
    let mut rt = runtime((1280.0, 4000.0));
    rt.click("tile-rest");
    rt.frame(0.0);
    assert_eq!(pressed(&rt), "Salt Road");
    rt.click("grid-2");
    rt.frame(0.0);
    assert_eq!(pressed(&rt), "grid");
}

#[test]
fn a_tile_says_what_it_is() {
    let rt = runtime((1280.0, 4000.0));
    let info = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tile-progress"))
        .expect("tile");
    assert_eq!(info.role, "button");
    assert_eq!(info.label.as_deref(), Some("Nachtzug, 46% played"));
}

fn scroll_x(rt: &Runtime<State>, key: &str) -> f32 {
    // The first tile's left edge moves left as the row scrolls.
    rt.presented(key).expect("tile").0[0]
}

#[test]
fn a_shelf_arrow_pages_by_the_visible_width() {
    // Four 132-point posters with 12-point gaps fit at the minimum width.
    let mut rt = runtime((640.0, 4000.0));
    let before = scroll_x(&rt, "film-0");
    rt.click("shelf-recent-next");
    settle(&mut rt);
    let after = scroll_x(&rt, "film-0");
    let moved = before - after;
    assert!(
        (moved - 4. * (132. + 12.)).abs() < 2.,
        "moved {moved}, before {before}, after {after}"
    );
    rt.click("shelf-recent-prev");
    settle(&mut rt);
    assert!((scroll_x(&rt, "film-0") - before).abs() < 1.0);
}

#[test]
fn arrow_keys_move_focus_along_a_shelf() {
    let mut rt = runtime((1280.0, 4000.0));
    rt.focus_by_role_in("shelf-recent-tiles", "button", "Salt Road, 2024");
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("film-0"));
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("film-1"));
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    rt.key(KeyEvent {
        key: Key::Left,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.presented_focus_key(), Some("film-1"));
}

#[test]
fn long_titles_wrap_to_two_lines_at_the_same_readable_size() {
    let rt = runtime((1280., 4000.));
    let height = |title: &str| {
        let el = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("caption-title") && e.text.as_deref() == Some(title))
            .expect("caption is built");
        assert_eq!(el.text_style.unwrap().size, 17.);
        el.rect[3]
    };
    let single = height("Brine");
    assert_eq!(height("The Long Harvest of Copperhead Bay"), 2. * single);
    assert_eq!(
        height("An Unexpected Journey Across the Lost Islands of the Southern Seas"),
        2. * single
    );
}

#[test]
fn metadata_fits_under_a_wrapped_title_in_a_virtual_row() {
    let rt = runtime((1280., 4000.));
    let tile = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("caption-3"))
        .unwrap();
    let limit = Shape::Poster.height(POSTER_W) + grid::CAPTION_H;
    assert!(
        (tile.rect[3] - limit).abs() < 0.1,
        "height {} should be {limit}",
        tile.rect[3]
    );
}
