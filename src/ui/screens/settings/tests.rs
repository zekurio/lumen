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
    assert_eq!(rt.state.active_choice().theme.name, "Server");
    let i = rt
        .state
        .themes
        .iter()
        .position(|d| d.name == "Kornblume")
        .unwrap();
    click(&mut rt, &format!("settings-swatch-{i}"));
    assert_eq!(rt.state.active_choice().theme, rt.state.themes[i]);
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
    assert_eq!(super::appearance::seeds(&rt.state).tint, theme::TINT_MAX);
    assert_ne!(rt.state.theme(true).bg, before);
    assert_eq!(
        rt.state.active_choice().theme.name,
        super::appearance::CUSTOM
    );
    // The arrow keys step it.
    key(&mut rt, Key::Left);
    assert!(super::appearance::seeds(&rt.state).tint < theme::TINT_MAX);
}

#[test]
fn a_wrong_hex_value_leaves_the_accent_and_says_why() {
    let mut rt = runtime();
    clear_hex(&mut rt);
    type_text(&mut rt, "#12zz45");
    key(&mut rt, Key::Enter);
    assert_eq!(super::appearance::seeds(&rt.state).accent, Accent::Server);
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
    assert_eq!(
        super::appearance::seeds(&rt.state).accent,
        Accent::Fixed(want)
    );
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
    assert_ne!(rt.state.active_choice().theme, rt.state.themes[i]);
    assert!(has(&rt, "settings-reset"));
    click(&mut rt, "settings-reset");
    assert_eq!(rt.state.active_choice().theme, rt.state.themes[i]);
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
    assert_eq!(parsed, rt.state.active_choice().theme);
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
fn the_language_switches_the_open_page() {
    let mut rt = runtime();
    let shows = |rt: &Runtime<State>, words: &str| {
        let mut elements = rt.elements().into_iter();
        elements.any(|e| e.text.as_deref() == Some(words))
    };
    assert!(shows(&rt, "Copy theme code"));
    click(&mut rt, "settings-language-2");
    assert_eq!(rt.state.connection.language, "de");
    assert!(shows(&rt, "Design-Code kopieren"));
    click(&mut rt, "settings-language-1");
    assert_eq!(rt.state.connection.language, "en");
    assert!(shows(&rt, "Copy theme code"));
}

#[test]
fn the_picker_sets_a_fixed_accent() {
    let mut rt = runtime();
    click(&mut rt, "settings-accent-well");
    assert!(rt.state.screens.settings.picker);
    click(&mut rt, "settings-picker-well-1");
    assert!(matches!(
        super::appearance::seeds(&rt.state).accent,
        Accent::Fixed(_)
    ));
    key(&mut rt, Key::Escape);
    assert!(!rt.state.screens.settings.picker);
    click(&mut rt, "settings-follow-server");
    assert_eq!(rt.state.active_choice().theme.name, "Server");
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
fn about_copies_local_info_and_links_to_server_settings() {
    let mut rt = runtime();
    click(&mut rt, "settings-nav-7");
    click(&mut rt, "settings-copy-info");
    let report = rt.take_copy_request().unwrap();
    assert!(report.contains(env!("CARGO_PKG_VERSION")));
    assert!(report.contains(std::env::consts::ARCH));
    assert!(!report.contains(rt.state.server.as_ref().unwrap().host()));
    assert!(!report.contains(&rt.state.catalog.profile().unwrap().name));
    click(&mut rt, "settings-open-server");
    assert_eq!(rt.state.route, Route::Settings(SettingsPane::Server));
    assert!(has(&rt, "settings-change-server"));
}

#[test]
fn server_activity_stays_out_of_other_profiles() {
    let mut rt = runtime();
    rt.update(|s, _| s.online.dashboard = super::overview::sample_dashboard());
    click(&mut rt, "settings-nav-5");
    let data = [
        "settings-server-totals",
        "settings-activity",
        "settings-live-sessions",
    ];
    assert!(data.iter().all(|key| has(&rt, key)));
    for profile in ["profile-mika", "profile-kids"] {
        rt.update(|s, _| assert!(s.catalog.set_profile(profile)));
        rt.frame(0.);
        // Rune retains exiting elements until the transition has finished.
        assert!(data.iter().all(|key| rt.find(key).is_none()));
        rt.frame(0.5);
        assert!(data.iter().all(|key| !has(&rt, key)));
        assert!(has(&rt, "settings-sign-out"));
    }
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

#[test]
fn settings_center_in_the_space_beside_or_below_navigation() {
    for width in [640., 900., 960., 2560.] {
        let rt = runtime_at((width, 720.));
        let [left, _, room, _] = rt.presented("settings-scroll-Appearance").unwrap().0;
        let [x, _, w, _] = rt.presented("settings-appearance").unwrap().0;
        assert!((x + w / 2. - (left + room / 2.)).abs() <= 1.);
        assert!((w - (room - 2. * ui::shell::margin(width)).min(super::COLUMN_WIDTH)).abs() <= 1.);
        if width < super::NAV_FOLDS_BELOW {
            assert_eq!(rt.presented(super::PANE_TRIGGER).unwrap().0[0], x);
        }
    }
}

#[test]
fn wheeling_over_the_sidebar_keeps_every_entry_in_place() {
    for height in [360., 1440.] {
        let mut rt = runtime_at((1280., height));
        let first = rt.presented("settings-nav-0").unwrap().0;
        let [x, y, w, h] = rt.presented("settings-nav-7").unwrap().0;
        assert!(y + h <= height);
        for dy in [-120., -120., 120.] {
            rt.wheel(x + w / 2., y + h / 2., dy);
            rt.frame(0.05);
            assert_eq!(rt.presented("settings-nav-0").unwrap().0, first);
        }
        click(&mut rt, "settings-nav-7");
        assert_eq!(rt.state.route, Route::Settings(SettingsPane::About));
    }
}

#[test]
fn navigation_folds_when_native_chrome_leaves_too_little_height() {
    let mut rt = runtime_at((1280., 360.));
    let mut insets = rune::ChromeInsets::default();
    insets.top = 36.;
    rt.set_chrome_insets(insets);
    rt.frame(0.5);
    click(&mut rt, super::PANE_TRIGGER);
    let [x, y, w, h] = rt.presented("settings-panes-item-0").unwrap().0;
    rt.wheel(x + w / 2., y + h / 2., -120.);
    rt.frame(0.5);
    click(&mut rt, "settings-panes-item-7");
    assert_eq!(rt.state.route, Route::Settings(SettingsPane::About));
}

#[test]
fn scrolling_settings_keeps_the_navigation_in_place() {
    for (width, key) in [(1280., "settings-nav-0"), (640., "settings-pane-trigger")] {
        let mut rt = runtime_at((width, 360.));
        let nav = rt.presented(key).unwrap().0;
        let y = rt.presented("settings-mode").unwrap().0[1];
        rt.update(|_, tx| tx.scroll_to_instant("settings-scroll-Appearance", 0., 100.));
        rt.frame(0.);
        assert_eq!(rt.presented(key).unwrap().0, nav);
        assert!(rt.presented("settings-mode").is_none_or(|v| v.0[1] < y));
        if width > 960. {
            click(&mut rt, "settings-nav-1");
            assert!(rt.presented("settings-quality-trigger").unwrap().0[1] > 56.);
        }
    }
}

#[test]
fn playback_keys_swap_and_reset() {
    let mut rt = runtime();
    rt.on_key = Some(crate::app::on_key);
    click(&mut rt, "settings-nav-6");
    click(&mut rt, "shortcut-k");
    type_text(&mut rt, "m");
    assert_eq!(rt.state.connection.binding("m"), "k");
    assert_eq!(rt.state.connection.binding("k"), "m");
    click(&mut rt, "shortcut-k");
    key(&mut rt, Key::Escape);
    type_text(&mut rt, "q");
    assert_eq!(rt.state.connection.binding("k"), "m");
    click(&mut rt, "shortcuts-reset");
    assert_eq!(rt.state.connection.binding("k"), "k");
}

#[test]
fn playback_defaults_include_exact_silo_tiers_and_independent_skip_lengths() {
    let mut rt = runtime();
    click(&mut rt, "settings-nav-1");
    click(&mut rt, "settings-back-0");
    click(&mut rt, "settings-forward-3");
    click(&mut rt, "settings-quality-trigger");
    click(&mut rt, "settings-quality-item-9");
    let prefs = &rt.state.connection.playback;
    assert_eq!(prefs.quality, "1080p-medium");
    assert_eq!((prefs.skip_back, prefs.skip_forward), (5, 30));
}

#[test]
fn saved_themes_do_not_get_a_second_swatch_due_to_color_rounding() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.use_theme("Kornblume");
        s.appearance.primary.theme =
            theme::file::parse(&theme::file::to_toml(&s.appearance.primary.theme)).unwrap();
    });
    rt.frame(0.);
    assert!(!has(&rt, "settings-swatch-custom"));
}

#[test]
fn variant_swatches_preserve_mode_and_edits_stay_in_the_chosen_palette() {
    let mut rt = runtime();
    let i = rt
        .state
        .themes
        .iter()
        .position(|d| d.name == "Catppuccin")
        .unwrap();
    let card = format!("settings-swatch-{i}");
    click(&mut rt, &format!("{card}-variant-3"));
    assert_eq!(rt.state.appearance.mode, Mode::System);
    assert_eq!(rt.state.appearance.variant(true).name, "Mocha");
    click(&mut rt, "settings-mode-1");
    rt.frame(1.0);
    let original = rt.state.active_choice().theme.clone();
    let before = rt.presented("settings-tint").unwrap().0;
    click(&mut rt, "settings-tint");
    rt.frame(1.0);
    assert_eq!(rt.presented("settings-tint").unwrap().0, before);
    assert_eq!(
        rt.state.active_choice().theme.variants[..3],
        original.variants[..3]
    );
    assert_ne!(rt.state.appearance.variant(true), &original.variants[3]);
    let edited = rt.state.theme(true).accent;
    click(&mut rt, &format!("{card}-variant-0"));
    assert_eq!(rt.state.appearance.mode, Mode::Dark);
    assert_eq!(rt.state.theme(false).accent, edited);
    assert_eq!(rt.state.appearance.variant(false).name, "Latte");
    click(&mut rt, "settings-mode-0");
    assert_eq!(rt.state.appearance.mode, Mode::System);
    assert_eq!(rt.state.appearance.variant(true).name, "Mocha");
    assert_ne!(rt.state.theme(true).accent, rt.state.theme(false).accent);
    click(&mut rt, "settings-reset");
    assert_eq!(rt.state.active_choice().theme, original);
    assert_eq!(rt.state.appearance.variant(true).name, "Mocha");
}

#[test]
fn picking_a_dark_variant_in_light_mode_keeps_the_light_theme() {
    let mut rt = runtime();
    let card = |name| {
        let i = rt.state.themes.iter().position(|d| d.name == name).unwrap();
        format!("settings-swatch-{i}")
    };
    let tokyo = card("Tokyo Night");
    let cat = card("Catppuccin");
    click(&mut rt, "settings-mode-2");
    click(&mut rt, &format!("{tokyo}-variant-0"));
    let day = rt.state.theme(true).accent;
    click(&mut rt, &format!("{cat}-variant-3"));
    assert_eq!(rt.state.appearance.mode, Mode::Light);
    assert_eq!(rt.state.active_choice().theme.name, "Tokyo Night");
    assert_eq!(rt.state.theme(true).accent, day);
    assert_eq!(rt.state.appearance.variant(true).name, "Mocha");

    click(&mut rt, "settings-mode-0");
    assert_eq!(rt.state.theme(false).accent, day);
    let night = rt.state.theme(true).accent;
    assert_ne!(night, day);
    click(&mut rt, &cat);
    assert_eq!(rt.state.appearance.mode, Mode::System);
    assert_eq!(rt.state.appearance.variant(false).name, "Latte");
    assert_eq!(rt.state.theme(true).accent, night);
    assert!(rt.state.appearance.light_override.is_none());
}

#[test]
fn copying_a_card_includes_every_variant_without_switching_the_theme() {
    let mut rt = runtime();
    let i = rt
        .state
        .themes
        .iter()
        .position(|d| d.name == "Tokyo Night")
        .unwrap();
    click(&mut rt, &format!("settings-swatch-{i}-copy"));
    let copied = rt.take_copy_request().unwrap();
    let def = theme::file::parse(&copied).unwrap();
    assert_eq!(def.name, "Tokyo Night");
    assert_eq!(def.variants.len(), 3);
    assert_eq!(rt.state.active_choice().theme.name, "Server");
}

#[test]
fn create_theme_names_a_copy_of_all_current_variants() {
    let mut rt = runtime();
    let dir = std::env::temp_dir().join(format!("lumen-theme-create-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    rt.update(|s, _| {
        s.use_theme("Tokyo Storm");
        s.saved_appearance = Some((dir.join("appearance.toml"), s.appearance.clone(), 0.));
    });
    rt.frame(0.5);
    click(&mut rt, "settings-theme-create");
    type_text(&mut rt, "Aurora");
    click(&mut rt, "settings-theme-save");
    wait_for_install(&mut rt);
    let installed = theme::file::load_dir(&dir.join("themes"));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(installed.themes.len(), 1);
    assert_eq!(rt.state.active_choice().theme.name, "Aurora");
    assert_eq!(rt.state.appearance.variant(true).name, "Storm");
    assert_eq!(rt.state.active_choice().theme.variants.len(), 3);
}

fn wait_for_install(rt: &mut Runtime<State>) {
    rt.poll = Some(crate::app::poll);
    for _ in 0..100 {
        rt.frame(0.02);
        if !rt.state.screens.settings.saving {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!rt.state.screens.settings.saving);
}

#[test]
fn add_theme_imports_a_file_via_the_window_picker() {
    let mut rt = runtime();
    let dir = std::env::temp_dir().join(format!("lumen-theme-add-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("import.toml");
    let mut def = theme::presets().pop().unwrap();
    def.name = "Dusk".into();
    std::fs::write(&path, theme::file::to_toml(&def)).unwrap();
    rt.update(|s, _| {
        s.saved_appearance = Some((dir.join("appearance.toml"), s.appearance.clone(), 0.));
    });
    rt.frame(0.);
    click(&mut rt, "settings-theme-add");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(path)).unwrap();
    wait_for_install(&mut rt);
    let installed = theme::file::load_dir(&dir.join("themes"));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(installed.themes.len(), 1);
    assert_eq!(rt.state.active_choice().theme.name, "Dusk");
    assert_eq!(rt.state.active_choice().theme.variants.len(), 3);
}
