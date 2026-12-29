#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod artwork;
mod backend;
mod config;
mod i18n;
mod model;
#[cfg(test)]
mod perf_bench;
mod player;
#[cfg(test)]
mod silo;
mod theme;
mod ui;
#[cfg(any(all(debug_assertions, not(windows)), all(test, target_os = "linux")))]
mod video_bench;
#[cfg(test)]
mod visual;

use app::State;
use lumen_mpv as mpv;
use rune::{App, AppSpec};

const SIZE: (f32, f32) = (1280., 720.);
const MIN_SIZE: (f32, f32) = (640., 360.);
const NAME: &str = "Lumen";
const ID: &str = "dev.zekurio.Lumen";

fn main() {
    mpv::prepare_process();
    #[cfg(all(debug_assertions, not(windows)))]
    if std::env::var_os("LUMEN_BENCH_VIDEO").is_some() {
        return video_bench::run();
    }
    #[cfg(target_os = "macos")]
    if !rune::is_headless() {
        rune::set_gpu_memory_policy(rune::GpuMemoryPolicy::Performance);
        rune::prewarm_gpu();
    }
    #[cfg(target_os = "windows")]
    rune::handoff::shed_pca_compat_layers();
    rune::set_app_id(ID);
    if !rune::is_headless() {
        ui::art::halftone::prepare();
    }
    #[cfg(all(target_os = "windows", target_env = "msvc"))]
    rune::set_app_icon_resource(1);
    #[cfg(not(any(target_os = "macos", all(target_os = "windows", target_env = "msvc"))))]
    if let Err(why) =
        rune::set_app_icon(include_bytes!("../assets/logo/lumen-icon-256.png").as_slice())
    {
        eprintln!("lumen: {why}");
    }
    let mut app = App::new(spec()).standard_menus();
    let handle = app.handle();
    for item in app::menu::initial_items() {
        app = app.menu_item(item);
    }
    configure(app.init_send(app::Boot::prewarm, move |boot| {
        let mut state = boot.into_state();
        state.menu.attach(handle);
        state
    }))
    .run();
}

fn spec() -> AppSpec<State> {
    AppSpec {
        fonts: ui::font::FILES,
        families: ui::font::FAMILIES,
        setup: Some(app::setup),
        poll: Some(app::poll),
        on_key: Some(app::on_key),
        ..AppSpec::new(NAME, SIZE, State::default, ui::view)
    }
}

/// Lets go of the artwork no page has shown for a while.
fn trim(s: &mut State, _: &mut rune::Tx) -> bool {
    if let Some(artwork) = &s.artwork {
        artwork.trim_unseen();
    }
    false
}

/// How tall AppKit makes a traffic light's frame, whose middle the light sits in. It is 16 for
/// a binary linked against the macOS SDK in Nix (14.4), and 14 from SDK 26.
const TRAFFIC_LIGHT_FRAME: f32 = 16.0;

/// How the window draws, scrolls and frames itself. The live benchmark opens the same window.
fn configure(app: App<State>) -> App<State> {
    app.media_keys()
        .wheel_curve(theme::tok::motion::WHEEL)
        .present_mode(rune::wgpu::PresentMode::Mailbox)
        .gpu_memory_policy(rune::GpuMemoryPolicy::Performance)
        .prewarm_effects(rune::PrewarmEffects::ISOLATION | rune::PrewarmEffects::BACKDROP_BLUR)
        .on_focus(app::controller::on_focus)
        .on_key_capture(app::on_key_capture)
        .on_memory_warning(trim)
        .on_rest(trim)
        .window_options(rune::WindowOptions::default().min_size(MIN_SIZE))
        // Keep native macOS traffic lights and Windows caption buttons (including Snap Layouts).
        .titlebar(
            rune::Titlebar::new(ui::shell::HEADER_HEIGHT)
                .traffic_lights(20.0, (ui::shell::HEADER_HEIGHT - TRAFFIC_LIGHT_FRAME) / 2.0)
                .controls(cfg!(any(target_os = "macos", target_os = "windows")))
                .own_frame(true),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn labels(state: State) -> Vec<String> {
        let mut rt = Runtime::new(state, ui::view, SIZE, Env::default());
        rt.frame(0.);
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    }

    #[test]
    fn engine_versions_do_not_compete_with_the_connection_form() {
        let state = State::default();
        let engine = state.engine.clone().expect("libmpv starts");
        assert!(engine.starts_with("mpv "), "{engine}");
        assert!(!labels(state).contains(&engine));
    }

    #[test]
    fn the_window_says_why_the_player_core_is_missing() {
        let state = State {
            engine: Err("no core".into()),
            ..State::default()
        };
        assert!(labels(state).iter().any(|t| t.ends_with("no core")));
    }

    #[test]
    fn guest_settings_return_to_server_entry() {
        let mut rt = Runtime::new(State::default(), ui::view, SIZE, Env::default());
        rt.frame(0.);
        rt.update(|s, _| s.go(app::Route::Settings(app::SettingsPane::Appearance)));
        rt.frame(0.1);
        assert!(matches!(rt.state.route, app::Route::Settings(_)));
        // Nobody is signed in, so the header has no search, no bell and no profile.
        let keys: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
        assert!(keys.iter().any(|k| k == "header-back"), "{keys:?}");
        assert!(!keys.iter().any(|k| k == "header-avatar"));
        assert!(!keys.iter().any(|k| k == "header-search"));
        rt.click("header-back");
        rt.frame(0.1);
        assert_eq!(rt.state.route, app::Route::Start);
    }

    #[test]
    fn the_window_opens_ready_for_a_server_address() {
        for size in [SIZE, MIN_SIZE, (900., 600.), (1268., 1384.)] {
            let mut rt = Runtime::new(State::default(), ui::view, size, Env::default());
            rt.frame(0.);
            let input = rt.find("signin-address-input").expect("address");
            let action = rt.find("signin-submit").expect("connect");
            assert!(action.1 > input.1 && action.0 < size.0 && action.1 < size.1);
            let field = rt.presented("signin-address").expect("field").0;
            let button = rt.presented("signin-submit").expect("button").0;
            assert_eq!((field[0], field[2]), (button[0], button[2]));
            assert!(rt.find("start-appearance").is_none());
            rt.key(rune::KeyEvent::from(rune::Key::Text(
                "media.example.org".into(),
            )));
            rt.frame(0.1);
            assert_eq!(rt.state.screens.signin.address.text, "media.example.org");
        }
    }
}
