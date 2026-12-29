//! Drive Lumen through Rune, then inspect its rendered pixels. Set LUMEN_VISUAL_DIR to
//! keep the frames as PNGs. No display, saved account or live Silo instance is needed.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::{GenericImageView, RgbaImage};
use lumen_silo::test_server::Server;
use rune::render::cpu_boot::{CpuPainter, Scene, Target, attach_text};
use rune::{App, Env, Key, Runtime};

use crate::app::{Route, Session, SettingsPane, State};
use crate::theme::Mode;
use crate::ui::tv::tests::{catalogue, focus, place};
use crate::{MIN_SIZE, SIZE};

struct Window {
    rt: Runtime<State>,
    size: (u32, u32),
}

impl Window {
    fn new(size: (f32, f32), mode: Mode, language: &str, setup: impl FnOnce(&mut State)) -> Self {
        let mut state = State::default();
        state.connection.set_language(language);
        state.appearance.mode = mode;
        assert!(state.use_theme("Weizen"));
        setup(&mut state);
        let mut spec = crate::spec();
        // Never restore a server from command-line arguments in a test.
        spec.setup = None;
        let mut rt = crate::configure(App::new(spec).with_state(state))
            .headless_runtime(size, Env::default());
        rt.core_mut().set_renderer_kind(rune::RendererKind::Cpu);
        attach_text(&mut rt.core_mut().text.atlas);
        let mut window = Self {
            rt,
            size: (size.0 as u32, size.1 as u32),
        };
        window.settle();
        window
    }

    fn settle(&mut self) {
        for _ in 0..5 {
            self.rt.frame(0.1);
        }
    }

    fn click(&mut self, key: &str) {
        assert!(self.rt.find(key).is_some(), "missing {key}");
        self.rt.click(key);
        self.settle();
    }

    fn press(&mut self, key: Key) {
        self.rt.key(key.into());
        self.settle();
    }

    fn bounds(&self, key: &str) -> [u32; 4] {
        let rect = place(&self.rt, key);
        let [x, y, w, h] = rect;
        assert!(
            x >= 0.
                && y >= 0.
                && w > 0.
                && h > 0.
                && x + w <= self.size.0 as f32
                && y + h <= self.size.1 as f32,
            "{key} outside {:?}: {rect:?}",
            self.size
        );
        rect.map(|v| v.round() as u32)
    }

    fn shot(&mut self, name: &str) -> RgbaImage {
        // Use the same CPU painter as Rune's --snap fallback. A fresh target needs a full paint.
        let rt = self.rt.core_mut();
        let (w, h) = self.size;
        let mut painter = CpuPainter::new(1);
        painter.fill_masks(&mut rt.text.atlas);
        let clear = rt.clear_color_for([w as f32, h as f32]);
        let scene = Scene::new(&rt.instances, &rt.text.atlas, &rt.images, self.size, clear)
            .lcd(rt.text.atlas.lcd)
            .srgb_blend(rt.srgb_blend())
            .fade_stops(rt.fade_stops())
            .backdrop_filters(rt.backdrop_filters())
            .effect_backdrops(rt.effect_backdrops())
            .font_smoothing(rt.font_smoothing())
            .spatial_nodes(rt.spatial_nodes())
            .degraded(true);
        let mut image = RgbaImage::new(w, h);
        painter
            .paint(&scene, &mut Target::new(&mut image, w, h))
            .unwrap();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2); // Rune's opaque window target is BGRA.
        }
        if let Some(dir) = std::env::var_os("LUMEN_VISUAL_DIR") {
            let dir = PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            image.save(dir.join(format!("{name}.png"))).unwrap();
        }
        image
    }
}

/// Compare two states of the same window, ignoring tiny shading and antialiasing differences.
fn changed_pixels(before: &RgbaImage, after: &RgbaImage, [x, y, w, h]: [u32; 4]) -> usize {
    before
        .view(x, y, w, h)
        .pixels()
        .filter(|(i, j, p)| {
            let other = after.get_pixel(x + i, y + j);
            p.0.iter().zip(other.0).any(|(a, b)| a.abs_diff(b) > 40)
        })
        .count()
}

fn signed_in(s: &mut State) {
    s.session = Session::SignedIn;
    s.route = Route::Home;
    s.catalog = catalogue();
    s.screens.party = crate::ui::screens::party::Party::offered();
}

#[test]
fn connecting_and_cancelling_keep_the_form_in_place() {
    let gate = Arc::new(Mutex::new(()));
    let worker = gate.clone();
    let server = Server::new(move |_, _, _| {
        drop(worker.lock());
        (503, vec![])
    });
    let _hold = gate.lock().unwrap();
    for (size, mode, lang) in [(SIZE, Mode::Dark, "en"), (MIN_SIZE, Mode::Light, "de")] {
        let mut win = Window::new(size, mode, lang, |_| {});
        win.press(Key::Text(server.url()));
        let field = win.bounds("signin-address");
        let connect = win.bounds("signin-submit");
        win.shot(&format!("address-{lang}"));
        win.click("signin-submit");
        assert!(win.rt.state.screens.signin.busy);
        win.shot(&format!("connecting-{lang}"));
        assert_eq!(field, win.bounds("signin-address"));
        assert_eq!(connect, win.bounds("signin-back"));
        win.press(Key::Escape);
        assert_eq!(focus(&win.rt), "signin-address-input");
        assert_eq!(connect, win.bounds("signin-submit"));
    }
}

#[test]
fn the_light_header_matches_search_and_filters_can_be_cleared() {
    let mut win = Window::new(SIZE, Mode::Light, "de", signed_in);
    let home = win.shot("home-light-de");
    let [x, y, w, h] = win.bounds("header-search");
    // Sample inside the top edge, between the outline and the icon.
    let field = home.get_pixel(x + w / 2, y + 4);
    let mut right = x + w;
    for key in ["party-open", "header-bell"] {
        let [bx, by, bw, bh] = win.bounds(key);
        assert_eq!((y, h, h), (by, bw, bh), "{key}");
        assert!(right < bx, "{key} overlaps the previous control");
        assert_eq!(field, home.get_pixel(bx + bw / 2, by + 4), "{key}");
        right = bx + bw;
    }
    win.click(&format!("header-place-{}", crate::model::MOVIES));
    win.bounds("library-tile-item-0");
    win.click("library-filters-trigger");
    win.click("library-4k");
    win.shot("filters-light-de");
    win.press(Key::Escape);
    assert!(win.rt.find("library-tile-item-0").is_none());
    win.click("library-clear");
    win.bounds("library-tile-item-0");
}

#[test]
fn compact_search_restores_the_header() {
    let mut win = Window::new(MIN_SIZE, Mode::Dark, "de", signed_in);
    win.rt.update(|_, tx| tx.focus("header-search-open", true));
    win.settle();
    let header = win.bounds("header");
    let party = win.bounds("party-open");
    let before = win.shot("compact-home");
    win.press(Key::Enter);
    assert_eq!(focus(&win.rt), "header-search-input");
    let [x, _, w, _] = win.bounds("header-search");
    assert!(x + w < party[0]);
    assert_eq!(win.bounds("party-open"), party);
    win.shot("compact-search");
    win.press(Key::Escape);
    let after = win.shot("compact-dismissed");
    assert_eq!(focus(&win.rt), "header-search-open");
    assert_eq!(win.bounds("header"), header);
    // Escape also dismisses keyboard help, which overlaps the bottom of the bar.
    // Compare the entire row of controls, excluding the tooltip below them.
    let changed = changed_pixels(&before, &after, [header[0], party[1], header[2], party[3]]);
    assert!(changed < 20, "{changed} header pixels changed after Escape");
}

#[test]
fn marking_a_movie_watched_changes_the_button_on_artwork() {
    let server = Server::new(|target, _, _| {
        if target == "/api/v2/watched/item-0" {
            (204, vec![])
        } else {
            (404, vec![])
        }
    });
    let mut win = Window::new(SIZE, Mode::Dark, "en", signed_in);
    win.shot("home-dark-en");
    win.click("home-hero-info");
    assert_eq!(win.rt.state.route, Route::Detail("item-0".into()));
    let client = crate::backend::client(&server.url(), "test".into())
        .unwrap()
        .as_profile("one", None);
    win.rt.update(|s, _| {
        s.client = Some(client);
        crate::app::online::pretend_loaded(s);
    });
    win.rt.pointer_move(1., 1.);
    win.settle();
    let [x, y, w, h] = win.bounds("detail-watched");
    let before = win.shot("detail-unwatched");
    win.click("detail-watched");
    let start = Instant::now();
    while !win.rt.state.catalog.item("item-0").unwrap().is_played() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "watched write not applied"
        );
        std::thread::sleep(Duration::from_millis(5));
        win.rt.frame(0.05);
    }
    win.rt.pointer_move(1., 1.);
    win.settle();
    assert_eq!(win.bounds("detail-watched"), [x, y, w, h]);
    let after = win.shot("detail-watched");
    let changed = changed_pixels(&before, &after, [x, y, w, h]);
    assert!(
        changed > 24,
        "only {changed} pixels distinguish the watched state"
    );
}

#[test]
fn a_pale_accent_has_a_visible_checkmark() {
    let mut win = Window::new((1440., 1080.), Mode::Light, "en", |s| {
        s.route = Route::Settings(SettingsPane::Appearance);
    });
    win.bounds("settings-accent-well");
    win.click("settings-accent-well");
    let image = win.shot("accent-picker");
    let [x, y, w, h] = win.bounds("settings-picker-well-0");
    let center = image.view(x + w / 4, y + h / 4, w / 2, h / 2);
    let dark = center.pixels().filter(|(_, _, p)| p[1] < 110).count();
    assert!(dark >= 8, "only {dark} dark pixels in the selected swatch");
}

#[test]
fn remote_opens_a_movie_and_returns_to_its_tile() {
    let mut win = Window::new((1024., 576.), Mode::Dark, "de", |s| {
        signed_in(s);
        s.connection.tv_mode = true;
    });
    win.press(Key::Function(2));
    win.press(Key::Down);
    assert_eq!(focus(&win.rt), "tv-movies");
    win.press(Key::Enter);
    let tile = focus(&win.rt);
    assert!(tile.starts_with("library-tile-"), "{tile}");
    let [x, y, w, _] = win.bounds(&tile);
    let image = win.shot("tv-library");
    // The top stroke must be visible outside the poster, not clipped by the scrolling grid.
    let ring = win
        .rt
        .state
        .theme(true)
        .accent_text
        .premul_srgb(1.)
        .map(|v| (v * 255.).round() as u8);
    let stroke = image
        .view(x, y.saturating_sub(16), w, 16)
        .pixels()
        .filter(|(_, _, p)| p.0.iter().zip(ring).all(|(a, b)| a.abs_diff(b) <= 3))
        .count();
    assert!(
        stroke > w as usize,
        "only {stroke} focus pixels above {tile}"
    );
    win.press(Key::Enter);
    assert!(matches!(win.rt.state.route, Route::Detail(_)));
    win.shot("tv-detail");
    win.press(Key::Escape);
    assert_eq!(focus(&win.rt), tile);
}
