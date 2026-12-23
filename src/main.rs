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

use app::State;
use lumen_mpv as mpv;
use rune::{App, AppSpec};

const SIZE: (f32, f32) = (1280., 720.);
const MIN_SIZE: (f32, f32) = (640., 360.);
const NAME: &str = "Lumen";
const ID: &str = "dev.zekurio.Lumen";

/// Named states for headless renders. See AGENTS.md. Each page adds its own in its module.
#[cfg(any(debug_assertions, test))]
const SCENES: &[app::Scene] = &[
    ("light", |s| s.appearance.mode = theme::Mode::Light),
    ("engine-error", |s| {
        s.engine = Err("mpv_initialize failed: unsupported".into())
    }),
    // The design kit as the app draws it. Each takes the demo server so the default theme
    // shows the server's red, as the design boards do.
    ("tokens", |s| gallery(s, ui::screens::gallery::tokens)),
    ("kit", |s| gallery(s, ui::screens::gallery::kit)),
    ("kit-art", |s| {
        gallery(s, ui::art::gallery);
        ui::art::gallery_setup(s);
    }),
    ("kit-brand", |s| {
        gallery(s, ui::kit::brand::gallery);
    }),
    ("kit-controls", |s| {
        gallery(s, ui::kit::controls::gallery);
        ui::kit::controls::gallery_setup(s);
    }),
    ("kit-overlay", |s| {
        gallery(s, ui::kit::overlay::gallery);
        ui::kit::overlay::gallery_setup(s);
    }),
    ("kit-tiles", |s| {
        gallery(s, ui::kit::tile::gallery);
        ui::kit::tile::gallery_setup(s);
    }),
    ("kit-player", |s| {
        gallery(s, ui::kit::player::gallery);
        ui::kit::player::gallery_setup(s);
    }),
];

#[cfg(any(debug_assertions, test))]
fn gallery(s: &mut State, view: app::DebugView) {
    *s = std::mem::take(s).with_demo_server();
    s.debug_view = Some(view);
}

/// The fixed scenes, then every page's own.
#[cfg(any(debug_assertions, test))]
fn scenes() -> &'static [app::Scene] {
    let mut all = SCENES.to_vec();
    all.extend(ui::screens::scenes());
    Box::leak(all.into_boxed_slice())
}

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
        #[cfg(any(debug_assertions, test))]
        scenes: scenes(),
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

/// How the window draws, scrolls and frames itself. The live benchmark opens the same window.
fn configure(app: App<State>) -> App<State> {
    app.wheel_curve(theme::tok::motion::WHEEL)
        .present_mode(rune::wgpu::PresentMode::Mailbox)
        .gpu_memory_policy(rune::GpuMemoryPolicy::Performance)
        .prewarm_effects(rune::PrewarmEffects::ISOLATION | rune::PrewarmEffects::BACKDROP_BLUR)
        .on_memory_warning(trim)
        .on_rest(trim)
        .window_options(rune::WindowOptions::default().min_size(MIN_SIZE))
        // Keep native macOS traffic lights and Windows caption buttons (including Snap Layouts).
        .titlebar(
            rune::Titlebar::new(ui::shell::HEADER_HEIGHT)
                .traffic_lights(20.0, (ui::shell::HEADER_HEIGHT - 12.0) / 2.0)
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
    fn every_scene_draws() {
        for (name, scene) in scenes() {
            let mut state = State::default();
            scene(&mut state);
            assert!(!labels(state).is_empty(), "{name}");
        }
    }

    /// A picture grows under the pointer without Rune rounding its edges, so nothing but the
    /// layout keeps it sharp.
    #[test]
    fn pictures_lie_on_whole_points() {
        for (width, height) in [(640., 360.), (1268., 1384.), (1551., 907.), (2540., 1384.)] {
            for (name, scene) in scenes() {
                if !["home", "library", "detail"].contains(name) {
                    continue;
                }
                let mut state = State::default();
                scene(&mut state);
                let mut rt = Runtime::new(state, ui::view, (width, height), Env::default());
                for f in ui::font::FILES {
                    rt.add_font(*f);
                }
                rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
                rt.frame(0.);
                rt.frame(1.);
                let mut seen = 0;
                for e in rt.elements() {
                    if e.key.as_ref().is_some_and(|key| key.ends_with("-art")) {
                        seen += 1;
                        assert!(
                            e.rect.iter().all(|v| (v - v.round()).abs() < 0.01),
                            "{name} at {width}: {:?} {:?}",
                            e.key,
                            e.rect
                        );
                    }
                }
                assert!(seen > 0, "{name} at {width} shows no pictures");
            }
        }
    }

    #[test]
    fn wheel_notches_glide_through_the_home_header_change() {
        let mut rt = Runtime::new(State::demo(), ui::view, SIZE, Env::default());
        rt.set_wheel_curve(theme::tok::motion::WHEEL);
        rt.poll = Some(app::poll);
        rt.frame(0.);
        assert!(!rt.state.shell.scrolled, "clear over the hero");
        let mut previous = 0.;
        for frame in 0..36 {
            if matches!(frame, 0 | 4 | 8 | 12) {
                rt.wheel_event(rune::WheelEvent::new(0., -120.).at(640., 500.).notch(true));
            }
            rt.frame(1. / 60.);
            let offset = -rt.presented("home").unwrap().0[1];
            assert!(offset >= previous, "reversed at frame {frame}");
            assert!(offset - previous < 60., "jumped at frame {frame}");
            previous = offset;
        }
        assert!((previous - 480.).abs() < 0.1, "lost wheel distance");
        assert!(rt.state.shell.scrolled, "solid over the shelves");
    }

    #[test]
    fn the_header_turns_solid_when_focus_scrolls_home() {
        let mut rt = Runtime::new(State::demo(), ui::view, SIZE, Env::default());
        rt.poll = Some(app::poll);
        rt.frame(0.);
        rt.update(|_, tx| tx.scroll_to_instant(ui::shell::SCROLL_KEY, 0., 520.));
        for _ in 0..10 {
            rt.frame(0.05);
        }
        assert!(
            rt.state.shell.scrolled,
            "solid after a scroll no wheel made"
        );
    }

    #[test]
    fn a_page_that_opens_starts_under_a_clear_header() {
        let mut rt = Runtime::new(State::demo(), ui::view, SIZE, Env::default());
        rt.poll = Some(app::poll);
        rt.frame(0.);
        rt.update(|_, tx| tx.scroll_to_instant(ui::shell::SCROLL_KEY, 0., 520.));
        for _ in 0..10 {
            rt.frame(0.05);
        }
        assert!(rt.state.shell.scrolled);
        rt.update(|s, _| s.go(app::Route::Detail(crate::model::fixtures::TIDEWATER.into())));
        assert!(!rt.state.shell.scrolled, "at once, not a frame later");
        for _ in 0..4 {
            rt.frame(0.05);
        }
        assert!(!rt.state.shell.scrolled);
        // And back on Home, which opens at its top again.
        rt.update(|s, _| {
            s.back();
        });
        for _ in 0..4 {
            rt.frame(0.05);
        }
        assert!(!rt.state.shell.scrolled);
    }

    #[test]
    fn the_scrolled_home_scene_shows_a_solid_header() {
        let mut state = State::default();
        let scene = scenes()
            .iter()
            .find(|(name, _)| *name == "home-scrolled")
            .expect("the scene exists")
            .1;
        scene(&mut state);
        let mut rt = Runtime::new(state, ui::view, SIZE, Env::default());
        rt.poll = Some(app::poll);
        for _ in 0..6 {
            rt.frame(0.05);
        }
        assert!(rt.state.shell.scrolled);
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
            assert!(rt.find("start-demo").is_none());
            assert!(rt.find("start-appearance").is_none());
            rt.key(rune::KeyEvent::from(rune::Key::Text(
                "media.example.org".into(),
            )));
            rt.frame(0.1);
            assert_eq!(rt.state.screens.signin.address.text, "media.example.org");
        }
    }

    #[test]
    fn demo_mode_opens_home_on_sample_data() {
        let mut rt = Runtime::new(State::demo(), ui::view, SIZE, Env::default());
        rt.frame(0.);
        assert!(rt.state.demo);
        assert_eq!(rt.state.route, app::Route::Home);
        assert!(!rt.state.catalog.libraries().is_empty());
    }
}
