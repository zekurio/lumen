//! Native application menu bar (macOS global menu bar and Linux D-Bus global menu hosts).
//!
//! Keeps the menu bar in sync with Lumen's live state: signed-in libraries, profiles, themes,
//! appearance mode, full-screen state, and active playback controls.

use std::cell::RefCell;

use rune::{AboutPanel, AppHandle, MenuError, MenuItem, Shortcut, Tx};

use crate::app::{Route, Session, SettingsPane, State};
use crate::i18n::tr;
use crate::theme::Mode;
use crate::ui::kit::player::{Action, SPEEDS};
use crate::ui::screens::watch::{self, MenuInfo};
use crate::ui::shell;

const ICON_PNG: &[u8] = include_bytes!("../../assets/logo/lumen-icon-256.png");
const HOME_PLACE: &str = "home";

/// Tracks the live `AppHandle` and the last pushed menu snapshot so `set_menu` runs only when
/// something visible in the menu bar changes.
#[derive(Default)]
pub struct NativeMenu {
    handle: Option<AppHandle<State>>,
    last: RefCell<Option<Snapshot>>,
    unsupported: std::cell::Cell<bool>,
}

impl NativeMenu {
    pub fn attach(&mut self, handle: AppHandle<State>) {
        self.handle = Some(handle);
        *self.last.borrow_mut() = None;
        self.unsupported.set(false);
    }

    pub fn sync(&self, s: &State, fullscreen: bool) {
        if self.unsupported.get() {
            return;
        }
        let Some(handle) = &self.handle else {
            return;
        };
        let snap = Snapshot::from_state(s, fullscreen);
        if self.last.borrow().as_ref() == Some(&snap) {
            return;
        }
        match handle.set_menu(build_items(&snap)) {
            Ok(()) => {
                *self.last.borrow_mut() = Some(snap);
            }
            Err(MenuError::NotRunning) => {}
            Err(MenuError::Unsupported) => {
                self.unsupported.set(true);
            }
            Err(error) => {
                eprintln!("lumen: menu update failed: {error}");
                *self.last.borrow_mut() = Some(snap);
            }
        }
    }
}

/// Snapshot of every piece of state reflected in the native menu bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    /// Every title changes with it.
    language: &'static str,
    signed_in: bool,
    can_back: bool,
    fullscreen: bool,
    mode: Mode,
    active_theme: String,
    themes: Vec<String>,
    active_place: Option<String>,
    libraries: Vec<(String, String)>,
    profiles: Vec<(String, String, bool)>,
    playback: Option<MenuInfo>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            language: crate::i18n::code(),
            signed_in: false,
            can_back: false,
            fullscreen: false,
            mode: Mode::System,
            active_theme: "Server".to_owned(),
            themes: crate::theme::presets()
                .into_iter()
                .map(|t| t.name)
                .collect(),
            active_place: None,
            libraries: Vec::new(),
            profiles: Vec::new(),
            playback: None,
        }
    }
}

impl Snapshot {
    pub(crate) fn from_state(s: &State, fullscreen: bool) -> Self {
        let signed_in = s.session == Session::SignedIn;
        let in_player = matches!(s.route, Route::Player(_));
        let active_place = match &s.route {
            Route::Home => Some(HOME_PLACE.to_owned()),
            Route::Library(id) => Some(id.clone()),
            _ => None,
        };
        let libraries = if signed_in {
            s.catalog
                .libraries()
                .iter()
                .map(|lib| {
                    let name = non_empty(&lib.name, tr("common.library"));
                    (lib.id.clone(), name)
                })
                .collect()
        } else {
            Vec::new()
        };
        let active_profile = s.catalog.profile().map(|p| p.id.as_str());
        let profiles = if signed_in {
            s.catalog
                .profiles()
                .iter()
                .map(|p| {
                    let name = non_empty(&p.name, tr("common.profile"));
                    (p.id.clone(), name, Some(p.id.as_str()) == active_profile)
                })
                .collect()
        } else {
            Vec::new()
        };
        let themes = s
            .themes
            .iter()
            .map(|t| non_empty(&t.name, tr("menu.theme")))
            .collect();
        Self {
            language: crate::i18n::code(),
            signed_in,
            can_back: !s.history.is_empty() || in_player,
            fullscreen,
            mode: s.appearance.mode,
            active_theme: s.active_choice().theme.name.clone(),
            themes,
            active_place,
            libraries,
            profiles,
            playback: watch::menu_info(s),
        }
    }
}

/// Startup menu items installed before the first frame so the bar is populated immediately.
pub fn initial_items() -> Vec<MenuItem<State>> {
    build_items(&Snapshot::default())
}

fn non_empty(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn shortcut(spec: &str) -> Shortcut {
    spec.parse().expect("valid static menu shortcut")
}

fn fullscreen_shortcut() -> Shortcut {
    if cfg!(target_os = "macos") {
        shortcut("ctrl+cmd+f")
    } else {
        shortcut("f11")
    }
}

fn speed_hundredths(speed: f32) -> u16 {
    (speed * 100.0).round().clamp(0.0, u16::MAX as f32) as u16
}

fn speed_label(speed: f32) -> String {
    if (speed - 1.0).abs() < 0.01 {
        tr("menu.speed_normal").to_owned()
    } else {
        format!("{}×", crate::i18n::decimal(speed))
    }
}

fn leave_player_if_active(s: &mut State, tx: &mut Tx) {
    if matches!(s.route, Route::Player(_)) {
        watch::leave_for_route(s, tx);
    }
}

fn open_settings(s: &mut State, pane: SettingsPane, tx: &mut Tx) {
    leave_player_if_active(s, tx);
    if matches!(s.route, Route::Settings(_)) {
        s.menus.close();
        s.route = Route::Settings(pane);
    } else {
        shell::navigate(s, Route::Settings(pane));
    }
}

fn open_about(s: &mut State, tx: &mut Tx) {
    if cfg!(target_os = "macos") {
        let mut credits = String::from(tr("menu.about_text"));
        if let Ok(engine) = &s.engine {
            credits.push('\n');
            credits.push_str(engine);
        }
        let panel = AboutPanel::new()
            .name(crate::NAME)
            .version(env!("CARGO_PKG_VERSION"))
            .build("")
            .credits(credits)
            .icon(ICON_PNG);
        if panel.show().is_ok() {
            return;
        }
    }
    open_settings(s, SettingsPane::About, tx);
}

fn sign_out(s: &mut State, tx: &mut Tx) {
    leave_player_if_active(s, tx);
    shell::close_search(s, true);
    s.sign_out();
}

fn go_back(s: &mut State, tx: &mut Tx) {
    if matches!(s.route, Route::Player(_)) {
        watch::perform(s, Action::Back, tx);
    } else if s.back() {
        shell::close_search(s, true);
    }
}

fn go_home(s: &mut State, tx: &mut Tx) {
    if s.session != Session::SignedIn {
        return;
    }
    leave_player_if_active(s, tx);
    shell::navigate(s, Route::Home);
}

fn go_library(s: &mut State, id: &str, tx: &mut Tx) {
    if s.session != Session::SignedIn {
        return;
    }
    leave_player_if_active(s, tx);
    shell::navigate(s, Route::Library(id.to_owned()));
}

fn focus_search(s: &mut State, tx: &mut Tx) {
    if s.session != Session::SignedIn {
        return;
    }
    if matches!(s.route, Route::Player(_)) {
        watch::perform(s, Action::Back, tx);
    }
    shell::focus_search(s, tx);
}

fn toggle_fullscreen(s: &mut State, tx: &mut Tx) {
    if matches!(s.route, Route::Player(_)) {
        watch::perform(s, Action::Fullscreen, tx);
        s.fullscreen.set(s.screens.watch.is_fullscreen());
    } else {
        let next = !s.fullscreen.get();
        s.fullscreen.set(next);
        tx.set_full_screen(next);
    }
}

fn set_mode(s: &mut State, mode: Mode) {
    s.appearance.mode = mode;
}

pub(crate) fn build_items(snap: &Snapshot) -> Vec<MenuItem<State>> {
    let mut items = Vec::new();

    // Application menu (macOS leftmost Lumen menu).
    items.push(MenuItem::about(tr("menu.about"), open_about).id("app-about"));
    items.push(MenuItem::separator());
    items.push(
        MenuItem::new(tr("menu.settings"), |s, tx| {
            open_settings(s, SettingsPane::Appearance, tx)
        })
        .id("app-settings")
        .key_equivalent(shortcut("mod+comma"))
        .keys_first(),
    );
    items.push(MenuItem::separator());
    if snap.signed_in && !snap.profiles.is_empty() {
        let mut profile_items: Vec<MenuItem<State>> = snap
            .profiles
            .iter()
            .enumerate()
            .map(|(index, (id, name, active))| {
                let id = id.clone();
                MenuItem::with_action(name.clone(), move |s, tx| {
                    leave_player_if_active(s, tx);
                    shell::switch_profile(s, &id, tx);
                })
                .id(format!("app-profile-{index}"))
                .checked(*active)
            })
            .collect();
        profile_items.push(MenuItem::separator());
        profile_items.push(
            MenuItem::new(tr("menu.manage_profiles"), |s, tx| {
                open_settings(s, SettingsPane::Profiles, tx)
            })
            .id("app-manage-profiles"),
        );
        items.push(
            MenuItem::submenu(tr("menu.switch_profile"), profile_items).id("app-switch-profile"),
        );
    } else {
        items.push(
            MenuItem::new(tr("menu.switch_profile_open"), |s, tx| {
                open_settings(s, SettingsPane::Profiles, tx)
            })
            .id("app-switch-profile")
            .enabled(false),
        );
    }
    items.push(
        MenuItem::new(tr("menu.sign_out"), sign_out)
            .id("app-sign-out")
            .enabled(snap.signed_in),
    );

    // View menu.
    items.push(
        MenuItem::submenu(
            tr("common.appearance"),
            [
                MenuItem::new(tr("common.system"), |s, _| set_mode(s, Mode::System))
                    .id("view-mode-system")
                    .checked(snap.mode == Mode::System),
                MenuItem::new(tr("common.dark"), |s, _| set_mode(s, Mode::Dark))
                    .id("view-mode-dark")
                    .checked(snap.mode == Mode::Dark),
                MenuItem::new(tr("common.light"), |s, _| set_mode(s, Mode::Light))
                    .id("view-mode-light")
                    .checked(snap.mode == Mode::Light),
            ],
        )
        .id("view-appearance")
        .menu(tr("menu.view")),
    );
    if !snap.themes.is_empty() {
        let theme_items: Vec<MenuItem<State>> = snap
            .themes
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let chosen = name.clone();
                MenuItem::with_action(name.clone(), move |s: &mut State, _| {
                    s.use_theme(&chosen);
                })
                .id(format!("view-theme-{index}"))
                .checked(name.eq_ignore_ascii_case(&snap.active_theme))
            })
            .collect();
        items.push(
            MenuItem::submenu(tr("menu.theme"), theme_items)
                .id("view-theme")
                .menu(tr("menu.view")),
        );
    }
    items.push(MenuItem::separator().menu(tr("menu.view")));
    items.push(
        MenuItem::new(
            if snap.fullscreen {
                tr("menu.exit_fullscreen")
            } else {
                tr("menu.enter_fullscreen")
            },
            toggle_fullscreen,
        )
        .id("view-fullscreen")
        .menu(tr("menu.view"))
        .key_equivalent(fullscreen_shortcut())
        .keys_first(),
    );

    // Go menu.
    items.push(
        MenuItem::new(tr("common.back"), go_back)
            .id("go-back")
            .menu(tr("menu.go"))
            .key_equivalent(shortcut("mod+bracketleft"))
            .keys_first()
            .enabled(snap.can_back),
    );
    items.push(MenuItem::separator().menu(tr("menu.go")));
    items.push(
        MenuItem::new(tr("common.home"), go_home)
            .id("go-home")
            .menu(tr("menu.go"))
            .key_equivalent(shortcut("mod+1"))
            .keys_first()
            .enabled(snap.signed_in)
            .checked(snap.signed_in && snap.active_place.as_deref() == Some(HOME_PLACE)),
    );
    for (index, (id, name)) in snap.libraries.iter().enumerate() {
        let target = id.clone();
        let mut item = MenuItem::with_action(name.clone(), move |s, tx| {
            go_library(s, &target, tx);
        })
        .id(format!("go-library-{index}"))
        .menu(tr("menu.go"))
        .enabled(snap.signed_in)
        .checked(snap.active_place.as_deref() == Some(id.as_str()));
        if index < 8 {
            item = item
                .key_equivalent(shortcut(&format!("mod+{}", index + 2)))
                .keys_first();
        }
        items.push(item);
    }
    items.push(MenuItem::separator().menu(tr("menu.go")));
    items.push(
        MenuItem::new(tr("menu.search"), focus_search)
            .id("go-search")
            .menu(tr("menu.go"))
            .key_equivalent(shortcut("mod+k"))
            .keys_first()
            .enabled(snap.signed_in),
    );

    // Playback menu.
    let playing = snap.playback.as_ref();
    let active = playing.is_some();
    items.push(
        MenuItem::new(
            if playing.is_some_and(|p| p.paused) {
                tr("common.play")
            } else {
                tr("common.pause")
            },
            |s, tx| watch::perform(s, Action::TogglePlay, tx),
        )
        .id("playback-toggle")
        .menu(tr("common.playback"))
        .enabled(active),
    );
    items.push(
        MenuItem::new(tr("menu.skip_back"), |s, tx| watch::skip(s, false, tx))
            .id("playback-skip-back")
            .menu(tr("common.playback"))
            .enabled(active),
    );
    items.push(
        MenuItem::new(tr("menu.skip_forward"), |s, tx| watch::skip(s, true, tx))
            .id("playback-skip-forward")
            .menu(tr("common.playback"))
            .enabled(active),
    );
    items.push(MenuItem::separator().menu(tr("common.playback")));
    items.push(
        MenuItem::new(tr("menu.previous_episode"), |s, tx| {
            watch::perform(s, Action::Previous, tx)
        })
        .id("playback-prev")
        .menu(tr("common.playback"))
        .enabled(playing.is_some_and(|p| p.has_previous)),
    );
    items.push(
        MenuItem::new(tr("menu.next_episode"), |s, tx| {
            watch::perform(s, Action::Next, tx)
        })
        .id("playback-next")
        .menu(tr("common.playback"))
        .enabled(playing.is_some_and(|p| p.has_next)),
    );
    items.push(MenuItem::separator().menu(tr("common.playback")));
    items.push(
        MenuItem::new(tr("menu.volume_up"), |s, tx| {
            watch::step_volume(s, true, tx)
        })
        .id("playback-vol-up")
        .menu(tr("common.playback"))
        .enabled(active),
    );
    items.push(
        MenuItem::new(tr("menu.volume_down"), |s, tx| {
            watch::step_volume(s, false, tx)
        })
        .id("playback-vol-down")
        .menu(tr("common.playback"))
        .enabled(active),
    );
    items.push(
        MenuItem::new(tr("common.mute"), |s, tx| {
            watch::perform(s, Action::ToggleMute, tx)
        })
        .id("playback-mute")
        .menu(tr("common.playback"))
        .enabled(active)
        .checked(playing.is_some_and(|p| p.muted)),
    );
    let speed_items: Vec<MenuItem<State>> = SPEEDS
        .iter()
        .enumerate()
        .map(|(index, &speed)| {
            MenuItem::with_action(speed_label(speed), move |s, tx| {
                watch::perform(s, Action::SetSpeed(speed), tx);
            })
            .id(format!("playback-speed-{index}"))
            .enabled(active)
            .checked(playing.is_some_and(|p| p.speed_hundredths == speed_hundredths(speed)))
        })
        .collect();
    items.push(
        MenuItem::submenu(tr("menu.speed"), speed_items)
            .id("playback-speed")
            .menu(tr("common.playback"))
            .enabled(active),
    );
    items.push(MenuItem::separator().menu(tr("common.playback")));
    let audio_items: Vec<MenuItem<State>> = match playing {
        Some(info) if !info.audio.is_empty() => info
            .audio
            .iter()
            .enumerate()
            .map(|(index, label)| {
                MenuItem::with_action(label.clone(), move |s, tx| {
                    watch::perform(s, Action::PickAudio(index), tx);
                })
                .id(format!("playback-audio-{index}"))
                .checked(info.active_audio == index)
            })
            .collect(),
        _ => vec![
            MenuItem::new(tr("menu.no_tracks"), |_, _| {})
                .id("playback-audio-empty")
                .enabled(false),
        ],
    };
    items.push(
        MenuItem::submenu(tr("menu.audio_track"), audio_items)
            .id("playback-audio")
            .menu(tr("common.playback"))
            .enabled(playing.is_some_and(|p| !p.audio.is_empty())),
    );
    let mut subtitle_items = vec![
        MenuItem::new(tr("common.off"), |s, tx| {
            watch::perform(s, Action::PickSubtitle(None), tx)
        })
        .id("playback-subtitle-off")
        .enabled(active)
        .checked(playing.is_some_and(|p| p.active_subtitle.is_none())),
    ];
    if let Some(info) = playing {
        for (index, (label, available)) in info.subtitles.iter().enumerate() {
            subtitle_items.push(
                MenuItem::with_action(label.clone(), move |s, tx| {
                    watch::perform(s, Action::PickSubtitle(Some(index)), tx);
                })
                .id(format!("playback-subtitle-{index}"))
                .enabled(*available)
                .checked(info.active_subtitle == Some(index)),
            );
        }
    }
    items.push(
        MenuItem::submenu(tr("common.subtitles"), subtitle_items)
            .id("playback-subtitles")
            .menu(tr("common.playback"))
            .enabled(active),
    );

    // Help menu.
    items.push(
        MenuItem::new(tr("menu.shortcuts"), |s, tx| {
            open_settings(s, SettingsPane::Shortcuts, tx)
        })
        .id("help-shortcuts")
        .menu(tr("menu.help")),
    );
    items.push(
        MenuItem::new(tr("menu.server"), |s, tx| {
            open_settings(s, SettingsPane::Server, tx)
        })
        .id("help-server")
        .menu(tr("menu.help")),
    );

    items
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rune::{Env, MenuLocation, Runtime};

    use super::*;
    use crate::model::fixtures;

    fn find_item<'a>(items: &'a [MenuItem<State>], id: &str) -> Option<&'a MenuItem<State>> {
        for item in items {
            if !item.is_separator() && item.item_id() == id {
                return Some(item);
            }
            if let Some(children) = item.children()
                && let Some(found) = find_item(children, id)
            {
                return Some(found);
            }
        }
        None
    }

    fn collect_leaf_ids<'a>(items: &'a [MenuItem<State>], ids: &mut HashSet<&'a str>) {
        for item in items {
            if item.is_separator() {
                continue;
            }
            if let Some(children) = item.children() {
                assert!(!item.title().trim().is_empty());
                for child in children {
                    assert_eq!(child.location(), &MenuLocation::App);
                    assert!(!child.is_about());
                }
                collect_leaf_ids(children, ids);
            } else {
                assert!(!item.item_id().trim().is_empty());
                assert!(!item.title().trim().is_empty());
                assert!(
                    ids.insert(item.item_id()),
                    "duplicate menu item id: {}",
                    item.item_id()
                );
            }
        }
    }

    #[test]
    fn menu_ids_are_unique_and_valid_across_states() {
        for state in [State::default(), State::demo(), {
            let mut s = State::demo();
            s.route = Route::Player(fixtures::BREAKWATER.into());
            s
        }] {
            let items = build_items(&Snapshot::from_state(&state, false));
            let mut ids = HashSet::new();
            collect_leaf_ids(&items, &mut ids);
            let about_count = items.iter().filter(|i| i.is_about()).count();
            assert_eq!(about_count, 1);
            assert!(ids.contains("app-settings"));
            assert!(ids.contains("go-home"));
            assert!(ids.contains("playback-toggle"));
            assert!(ids.contains("help-shortcuts"));
        }
    }

    #[test]
    fn signed_out_menu_disables_catalogue_and_playback_items() {
        let state = State::default();
        let items = build_items(&Snapshot::from_state(&state, false));
        assert!(find_item(&items, "app-settings").unwrap().is_enabled());
        assert!(!find_item(&items, "app-sign-out").unwrap().is_enabled());
        assert!(!find_item(&items, "go-home").unwrap().is_enabled());
        assert!(!find_item(&items, "go-search").unwrap().is_enabled());
        assert!(!find_item(&items, "go-back").unwrap().is_enabled());
        assert!(!find_item(&items, "playback-toggle").unwrap().is_enabled());
    }

    #[test]
    fn signed_in_menu_lists_libraries_profiles_and_invokes_actions() {
        let mut rt = Runtime::new(
            State::demo(),
            crate::ui::view,
            (1280., 720.),
            Env::default(),
        );
        rt.frame(0.);

        let snap = Snapshot::from_state(&rt.state, false);
        assert!(snap.signed_in);
        assert!(!snap.libraries.is_empty());
        assert!(!snap.profiles.is_empty());

        let items = build_items(&snap);
        assert!(find_item(&items, "go-home").unwrap().is_checked());
        assert!(find_item(&items, "go-library-0").unwrap().is_enabled());
        assert!(find_item(&items, "app-sign-out").unwrap().is_enabled());

        // Switching to the first library and Dark mode through menu items updates state.
        let lib_id = snap.libraries[0].0.clone();
        let go_lib = find_item(&items, "go-library-0").unwrap().action().unwrap();
        let dark = find_item(&items, "view-mode-dark")
            .unwrap()
            .action()
            .unwrap();
        let settings = find_item(&items, "app-settings").unwrap().action().unwrap();
        rt.update(|s, tx| {
            go_lib.call(s, tx);
            dark.call(s, tx);
        });
        assert_eq!(rt.state.route, Route::Library(lib_id));
        assert_eq!(rt.state.appearance.mode, Mode::Dark);

        rt.update(|s, tx| settings.call(s, tx));
        assert_eq!(rt.state.route, Route::Settings(SettingsPane::Appearance));

        let back = find_item(
            &build_items(&Snapshot::from_state(&rt.state, false)),
            "go-back",
        )
        .unwrap()
        .action()
        .unwrap();
        rt.update(|s, tx| back.call(s, tx));
        assert!(matches!(rt.state.route, Route::Library(_)));
    }

    #[test]
    fn playback_menu_enables_controls_and_reflects_pause_and_mute() {
        let mut s = State::demo();
        s.route = Route::Player(fixtures::BREAKWATER.into());
        let mut rt = Runtime::new(s, crate::ui::view, (1280., 720.), Env::default());
        rt.frame(0.);

        let items = build_items(&Snapshot::from_state(&rt.state, false));
        let toggle = find_item(&items, "playback-toggle").unwrap();
        assert!(toggle.is_enabled());
        assert_eq!(toggle.title(), "Pause");
        assert!(find_item(&items, "playback-audio").unwrap().is_enabled());
        assert!(
            find_item(&items, "playback-subtitles")
                .unwrap()
                .is_enabled()
        );

        let toggle_action = toggle.action().unwrap();
        let mute_action = find_item(&items, "playback-mute")
            .unwrap()
            .action()
            .unwrap();
        rt.update(|s, tx| {
            toggle_action.call(s, tx);
            mute_action.call(s, tx);
        });
        rt.frame(0.1);

        let updated = build_items(&Snapshot::from_state(&rt.state, true));
        assert_eq!(
            find_item(&updated, "playback-toggle").unwrap().title(),
            "Play"
        );
        assert!(find_item(&updated, "playback-mute").unwrap().is_checked());
        assert_eq!(
            find_item(&updated, "view-fullscreen").unwrap().title(),
            "Exit Full Screen"
        );
    }
}
