//! Settings driven through a headless runtime.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::app::{Route, SettingsPane, State};
use crate::theme::{self, Accent, Mode};
use crate::ui;

const SIZE: (f32, f32) = (1280.0, 1600.0);

fn runtime_at(size: (f32, f32)) -> Runtime<State> {
    let mut s = State::demo();
    s.go(Route::Settings(SettingsPane::Appearance));
    super::appearance::sync_hex(&mut s);
    let mut rt = Runtime::new(s, ui::view, size, Env::default());
    rt.frame(0.0);
    rt
}

fn runtime() -> Runtime<State> {
    runtime_at(SIZE)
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

fn type_text(rt: &mut Runtime<State>, text: &str) {
    for ch in text.chars() {
        key(rt, Key::Text(ch.to_string()));
    }
}

fn has(rt: &Runtime<State>, k: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(k))
}

fn clear_hex(rt: &mut Runtime<State>) {
    click(rt, "settings-hex-input");
    key(rt, Key::End);
    for _ in 0..12 {
        key(rt, Key::Backspace);
    }
}

#[test]
fn picking_a_swatch_switches_the_theme() {
    let mut rt = runtime();
    assert_eq!(rt.state.appearance.theme.name, "Server");
    let i = rt
        .state
        .themes
        .iter()
        .position(|d| d.name == "Kornblume")
        .unwrap();
    click(&mut rt, &format!("settings-swatch-{i}"));
    assert_eq!(rt.state.appearance.theme, rt.state.themes[i]);
}

#[test]
fn the_mode_control_sets_the_mode() {
    let mut rt = runtime();
    click(&mut rt, "settings-mode-2");
    assert_eq!(rt.state.appearance.mode, Mode::Light);
    click(&mut rt, "settings-mode-1");
    assert_eq!(rt.state.appearance.mode, Mode::Dark);
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.appearance.mode, Mode::System);
}

#[test]
fn moving_the_tint_slider_changes_the_background() {
    let mut rt = runtime();
    let before = rt.state.theme(true).bg;
    click(&mut rt, "settings-tint");
    key(&mut rt, Key::End);
    assert_eq!(rt.state.appearance.theme.seeds.tint, theme::TINT_MAX);
    assert_ne!(rt.state.theme(true).bg, before);
    assert_eq!(rt.state.appearance.theme.name, super::appearance::CUSTOM);
    // The arrow keys step it.
    key(&mut rt, Key::Left);
    assert!(rt.state.appearance.theme.seeds.tint < theme::TINT_MAX);
}

#[test]
fn a_wrong_hex_value_leaves_the_accent_and_says_why() {
    let mut rt = runtime();
    clear_hex(&mut rt);
    type_text(&mut rt, "#12zz45");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.appearance.theme.seeds.accent, Accent::Server);
    assert!(rt.state.screens.settings.hex_error.is_some());
    assert!(has(&rt, "settings-hex-error"));
}

#[test]
fn a_right_hex_value_sets_the_accent() {
    let mut rt = runtime();
    clear_hex(&mut rt);
    type_text(&mut rt, "#3b82f6");
    key(&mut rt, Key::Enter);
    let want = rune::hex("#3b82f6").unwrap();
    assert_eq!(rt.state.appearance.theme.seeds.accent, Accent::Fixed(want));
    assert!(rt.state.screens.settings.hex_error.is_none());
    assert!(!has(&rt, "settings-hex-error"));
}

#[test]
fn reset_returns_to_the_preset() {
    let mut rt = runtime();
    let i = rt
        .state
        .themes
        .iter()
        .position(|d| d.name == "Halm")
        .unwrap();
    click(&mut rt, &format!("settings-swatch-{i}"));
    click(&mut rt, "settings-depth");
    key(&mut rt, Key::Home);
    assert_ne!(rt.state.appearance.theme, rt.state.themes[i]);
    assert!(has(&rt, "settings-reset"));
    click(&mut rt, "settings-reset");
    assert_eq!(rt.state.appearance.theme, rt.state.themes[i]);
    rt.frame(1.0);
    assert!(!has(&rt, "settings-reset"));
}

#[test]
fn picking_a_pane_keeps_the_history() {
    let mut rt = runtime();
    let depth = rt.state.history.len();
    click(&mut rt, "settings-nav-7");
    assert_eq!(rt.state.route, Route::Settings(SettingsPane::About));
    click(&mut rt, "settings-nav-1");
    assert_eq!(rt.state.route, Route::Settings(SettingsPane::Playback));
    assert_eq!(rt.state.history.len(), depth);
}

#[test]
fn the_folded_pane_menu_opens_a_pane() {
    let mut rt = runtime_at((640.0, 360.0));
    let depth = rt.state.history.len();
    click(&mut rt, super::PANE_TRIGGER);
    assert!(rt.state.menus.is(super::PANE_MENU));
    click(&mut rt, "settings-panes-item-7");
    assert_eq!(rt.state.route, Route::Settings(SettingsPane::About));
    assert_eq!(rt.state.history.len(), depth);
}

#[test]
fn copying_the_theme_code_round_trips() {
    let mut rt = runtime();
    click(&mut rt, "settings-tint");
    key(&mut rt, Key::Right);
    click(&mut rt, "settings-copy");
    let copied = rt.take_copy_request().expect("a copy");
    let parsed = theme::file::parse(&copied).expect("it parses");
    assert_eq!(parsed, rt.state.appearance.theme);
    assert!(rt.state.toasts.current().is_some());
}

#[test]
fn the_switches_flip_their_settings() {
    let mut rt = runtime();
    let (art, grain) = (
        rt.state.appearance.tint_with_artwork,
        rt.state.appearance.grain,
    );
    click(&mut rt, "settings-switch-artwork");
    click(&mut rt, "settings-switch-grain");
    assert_eq!(rt.state.appearance.tint_with_artwork, !art);
    assert_eq!(rt.state.appearance.grain, !grain);
}

#[test]
fn the_picker_sets_a_fixed_accent() {
    let mut rt = runtime();
    click(&mut rt, "settings-accent-well");
    assert!(rt.state.screens.settings.picker);
    click(&mut rt, "settings-picker-well-1");
    assert!(matches!(
        rt.state.appearance.theme.seeds.accent,
        Accent::Fixed(_)
    ));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.screens.settings.picker);
    click(&mut rt, "settings-follow-server");
    assert_eq!(rt.state.appearance.theme.name, "Server");
}

#[test]
fn settings_work_without_a_server() {
    let mut s = State::demo();
    s.leave_server();
    s.go(Route::Settings(SettingsPane::Appearance));
    let mut rt = Runtime::new(s, ui::view, SIZE, Env::default());
    rt.frame(0.0);
    assert!(has(&rt, "settings-swatch-0"));
    click(&mut rt, "settings-nav-7");
    assert!(has(&rt, "settings-about-server"));
}

#[test]
fn playback_choices_drive_the_next_request() {
    let mut rt = runtime();
    click(&mut rt, "settings-nav-1");
    assert!(rt.state.connection.playback.next_episode);
    click(&mut rt, "settings-autoplay");
    click(&mut rt, "settings-skip");
    assert!(!rt.state.connection.playback.next_episode);
    assert!(rt.state.connection.playback.skip_intro);
    click(&mut rt, "settings-quality-trigger");
    click(&mut rt, "settings-quality-item-2");
    assert_eq!(rt.state.connection.playback.quality, "1080p");
    click(&mut rt, "settings-nav-2");
    click(&mut rt, "settings-size-2");
    assert_eq!(rt.state.connection.playback.subtitle_scale, 1.25);
    click(&mut rt, "settings-sub-language-trigger");
    click(&mut rt, "settings-sub-language-item-3");
    assert_eq!(rt.state.connection.playback.subtitle_language, "de");
    for key in ["font", "color", "edge"] {
        click(&mut rt, &format!("settings-sub-{key}-trigger"));
        click(&mut rt, &format!("settings-sub-{key}-item-1"));
    }
    let style = &rt.state.connection.playback.subtitle_style;
    assert_eq!(style.font, "serif");
    assert_eq!(style.color, "yellow");
    assert_eq!(style.edge, "shadow");
    click(&mut rt, "settings-nav-3");
    click(&mut rt, "settings-audio-language-trigger");
    click(&mut rt, "settings-audio-language-item-1");
    assert_eq!(rt.state.connection.playback.audio_language, "en");
    click(&mut rt, "settings-nav-5");
    click(&mut rt, "settings-sign-out");
    assert_eq!(rt.state.route, Route::SignIn);
    assert!(rt.state.catalog.items().is_empty());
}
