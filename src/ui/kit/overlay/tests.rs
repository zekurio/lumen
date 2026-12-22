use rune::{Env, Key, KeyEvent, Mods, Runtime, Tx};

use super::gallery::{open, picked, toasts};
use super::*;
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 1600.0);

fn runtime() -> Runtime<State> {
    let mut s = State::default().with_demo_server();
    gallery_setup(&mut s);
    s.debug_view = Some(gallery);
    let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.05);
}

fn click(rt: &mut Runtime<State>, k: &str) {
    rt.click(k);
    rt.frame(0.05);
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

fn shown(rt: &Runtime<State>, k: &str) -> bool {
    rt.find(k).is_some()
}

#[test]
fn a_press_opens_the_menu_and_escape_returns_focus_to_its_button() {
    let mut rt = runtime();
    click(&mut rt, "sort-trigger");
    assert!(open(&mut rt.state).is("sort"));
    assert!(shown(&rt, "sort-menu"));
    // Focus moved in, onto the current choice.
    assert_eq!(focused(&rt).as_deref(), Some("sort-item-added"));
    key(&mut rt, Key::Escape);
    rt.frame(0.5);
    assert_eq!(open(&mut rt.state).menu, None);
    assert!(!shown(&rt, "sort-menu"));
    assert_eq!(focused(&rt).as_deref(), Some("sort-trigger"));
}

#[test]
fn arrows_skip_separators_headings_and_disabled_items() {
    let mut rt = runtime();
    click(&mut rt, "more-trigger");
    // play, watched, watchlist, sep, heading, series, download (disabled), sep, forget
    assert_eq!(open(&mut rt.state).highlight, Some(0));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    assert_eq!(open(&mut rt.state).highlight, Some(2));
    key(&mut rt, Key::Down);
    assert_eq!(
        open(&mut rt.state).highlight,
        Some(5),
        "past the separator and heading"
    );
    key(&mut rt, Key::Down);
    assert_eq!(
        open(&mut rt.state).highlight,
        Some(8),
        "past the disabled item"
    );
    assert_eq!(focused(&rt).as_deref(), Some("more-item-forget"));
    key(&mut rt, Key::Down);
    assert_eq!(open(&mut rt.state).highlight, Some(0), "wraps");
    key(&mut rt, Key::End);
    assert_eq!(open(&mut rt.state).highlight, Some(8));
    key(&mut rt, Key::Home);
    assert_eq!(open(&mut rt.state).highlight, Some(0));
    key(&mut rt, Key::Text("s".into()));
    assert_eq!(
        open(&mut rt.state).highlight,
        Some(5),
        "typing jumps to Series"
    );
}

#[test]
fn enter_picks_the_highlighted_item() {
    let mut rt = runtime();
    click(&mut rt, "sort-trigger");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(picked(&rt.state), "title");
    assert_eq!(open(&mut rt.state).menu, None);
    rt.frame(0.5);
    assert_eq!(focused(&rt).as_deref(), Some("sort-trigger"));
}

#[test]
fn a_press_on_an_item_picks_it() {
    let mut rt = runtime();
    click(&mut rt, "more-trigger");
    click(&mut rt, "more-item-watchlist");
    assert_eq!(picked(&rt.state), "watchlist");
    assert_eq!(open(&mut rt.state).menu, None);
}

#[test]
fn a_press_outside_closes_the_menu() {
    let mut rt = runtime();
    click(&mut rt, "sort-trigger");
    assert!(open(&mut rt.state).is("sort"));
    rt.pointer_down(1200.0, 1500.0);
    rt.pointer_up(1200.0, 1500.0);
    rt.frame(0.05);
    assert_eq!(open(&mut rt.state).menu, None);
    assert_eq!(picked(&rt.state), "nothing yet");
}

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    toasts(s).poll(clock, tx)
}

#[test]
fn a_toast_leaves_after_its_time_and_the_next_one_follows() {
    let mut rt = runtime();
    rt.poll = Some(poll);
    click(&mut rt, "toast-trigger");
    click(&mut rt, "toast-error-trigger");
    assert!(shown(&rt, "toast"));
    assert_eq!(toasts(&mut rt.state).waiting(), 1);
    // Four seconds on the clock, one frame at a time.
    for _ in 0..40 {
        rt.frame(0.1);
    }
    assert_eq!(
        toasts(&mut rt.state).current().map(|t| t.message.as_str()),
        Some("The server did not answer. Check the address in Settings.")
    );
    for _ in 0..41 {
        rt.frame(0.1);
    }
    assert!(toasts(&mut rt.state).current().is_none());
    rt.frame(0.5);
    assert!(!shown(&rt, "toast"));
}

#[test]
fn a_toast_action_reports_its_id_and_closes_the_toast() {
    let mut rt = runtime();
    rt.poll = Some(poll);
    click(&mut rt, "toast-trigger");
    rt.frame(0.5);
    click(&mut rt, "toast-action");
    assert_eq!(picked(&rt.state), "undo-watchlist");
    assert!(toasts(&mut rt.state).current().is_none());
}

#[test]
fn the_dialog_holds_focus_and_escape_returns_it() {
    let mut rt = runtime();
    click(&mut rt, "dialog-trigger");
    assert!(shown(&rt, "confirm"));
    assert_eq!(focused(&rt).as_deref(), Some("dialog-cancel"));
    key(&mut rt, Key::Escape);
    rt.frame(0.5);
    assert!(!shown(&rt, "confirm"));
    assert_eq!(focused(&rt).as_deref(), Some("dialog-trigger"));
}
