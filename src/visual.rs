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
fn movie_menus_match_on_home_and_details() {
    let mut win = Window::new((960., 960.), Mode::Dark, "de", |s| {
        signed_in(s);
        let user = s.catalog.user_mut("item-0").unwrap();
        user.position_seconds = Some(600);
        user.is_favorite = true;
        user.in_watchlist = true;
    });
    let check = |win: &mut Window, menu: &str, name: &str| {
        let [_, y, width, height] = win.bounds(&format!("{menu}-menu"));
        let mut bottom = y;
        for id in [
            "restart",
            "party",
            "watchlist",
            "favourite",
            "watched",
            "copy-link",
            "refresh",
            "forget",
        ] {
            let [_, top, _, h] = win.bounds(&format!("{menu}-item-{id}"));
            assert!(top >= bottom && top + h <= y + height, "{menu} {id}");
            bottom = top + h;
        }
        win.shot(name);
        width
    };
    win.click("home-hero-more");
    let width = check(&mut win, "home-hero-menu", "movie-menu-hero");
    win.press(Key::Escape);

    let (x, y) = win.rt.find("home-shelf-0-0").unwrap();
    win.rt.pointer_move(x, y);
    win.settle();
    win.click("home-shelf-0-0-more");
    assert_eq!(width, check(&mut win, "card-actions", "movie-menu-card"));
    win.click("card-actions-item-info");
    assert_eq!(win.rt.state.route, Route::Detail("item-0".into()));

    win.click("detail-more-trigger");
    assert!(win.rt.find("detail-more-item-info").is_none());
    assert_eq!(width, check(&mut win, "detail-more", "movie-menu-details"));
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
fn hovering_a_credit_or_portrait_leaves_its_neighbours_still() {
    use crate::model::{CastCredit, Catalog, Item, Kind};

    let mut win = Window::new((640., 1120.), Mode::Dark, "de", |s| {
        let mut film = Item::new("film", Kind::Movie, "lib", "Film");
        film.cast = [
            ("Ella Purnell", "Jinx", "ella"),
            ("Hailee Steinfeld", "Vi", "hailee"),
            ("Katie Leung", "Caitlyn", ""),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, role, id))| CastCredit {
            name: name.into(),
            character: role.into(),
            person_id: id.into(),
            order: i as u32,
            photo: None,
        })
        .collect();
        film.studios.push("Fortiche Production".into());
        film.networks.push("Netflix".into());
        s.session = Session::SignedIn;
        s.route = Route::Detail(film.id.clone());
        s.catalog = Catalog::new(vec![], vec![film], vec![], vec![]);
    });
    let billing = win.bounds("detail-billing");
    let actor = win.bounds("detail-person-0");
    let next = win.bounds("detail-person-1");
    let rest = win.shot("credits");
    let (x, y) = win.rt.find("detail-credit-0-1").unwrap();
    win.rt.pointer_move(x, y);
    win.settle();
    let link = win.shot("credit-hover");
    assert!(changed_pixels(&rest, &link, billing) > 20);
    assert_eq!(changed_pixels(&rest, &link, next), 0);
    let [x, y, w, h] = actor;
    win.rt.pointer_move((x + w / 2) as f32, (y + h - 26) as f32);
    win.settle();
    let hover = win.shot("portrait-hover");
    assert!(changed_pixels(&rest, &hover, actor) > 20);
    assert_eq!(changed_pixels(&rest, &hover, next), 0);
    assert_eq!(actor, win.bounds("detail-person-0"));
    assert_eq!(changed_pixels(&rest, &hover, billing), 0);

    let guest = win.bounds("detail-person-2");
    let (x, y) = win.rt.find("detail-person-2").unwrap();
    win.rt.pointer_move(x, y);
    win.settle();
    assert_eq!(
        changed_pixels(&rest, &win.shot("portrait-no-profile"), guest),
        0
    );
}

#[test]
fn a_caption_lights_its_picture_and_title_but_not_its_metadata() {
    use crate::model::SectionType;

    let key = "home-shelf-0-0";
    for (name, mode) in [("poster", Mode::Light), ("queue", Mode::Dark)] {
        let mut win = Window::new((960., 960.), mode, "en", |s| {
            signed_in(s);
            let item = s.catalog.item_mut("item-0").unwrap();
            item.year = Some(2024);
            if name == "queue" {
                item.user.position_seconds = Some(600);
                let mut rows = s.catalog.sections().to_vec();
                rows[0].section_type = SectionType::ContinueWatching;
                s.catalog.finish_home(rows, vec![]);
            }
        });
        let card @ [x, y, w, h] = win.bounds(key);
        let art @ [_, _, _, picture] = win.bounds("home-shelf-0-0-art");
        // Leave out the gap below the picture where the focus ring is drawn.
        let caption = [x, y + picture + 8, w, h - picture - 8];
        let rest = win.shot(&format!("{name}-rest"));
        // Even the last line of the caption belongs to the card.
        win.rt.pointer_move((x + 12) as f32, (y + h - 9) as f32);
        win.settle();
        let hover = win.shot(&format!("{name}-hover"));
        assert_eq!(win.bounds(key), card);
        assert!(changed_pixels(&rest, &hover, art) > 100);
        assert!(changed_pixels(&rest, &hover, caption) > 20);
        assert_eq!(changed_pixels(&rest, &hover, [x, y + h - 18, w, 18]), 0);

        win.rt.pointer_move(1., 1.);
        win.rt.update(|_, tx| tx.focus(key, true));
        win.settle();
        let focused = win.shot(&format!("{name}-focus"));
        assert_eq!(focus(&win.rt), key);
        assert!(changed_pixels(&rest, &focused, [x, y - 5, w, 5]) > w as usize);
        assert_eq!(
            changed_pixels(&rest, &focused, [x + 8, y + 8, w - 16, picture - 16]),
            0
        );
        assert_eq!(changed_pixels(&rest, &focused, caption), 0);
    }
}

#[test]
fn a_link_underlines_its_words_even_when_the_pointer_is_over_the_padding() {
    let mut win = Window::new(SIZE, Mode::Dark, "de", signed_in);
    let key = "home-shelf-0-see-all";
    let target @ [x, y, w, h] = win.bounds(key);
    let rest = win.shot("see-all-rest");
    win.rt.pointer_move((x + 3) as f32, (y + h / 2) as f32);
    win.settle();
    let hover = win.shot("see-all-hover");
    assert_eq!(win.bounds(key), target);
    assert_eq!(changed_pixels(&rest, &hover, [x, y, 9, h]), 0);
    assert_eq!(changed_pixels(&rest, &hover, [x + w - 9, y, 9, h]), 0);
    assert!(
        (y + h / 2..y + h)
            .any(|line| { changed_pixels(&rest, &hover, [x, line, w, 1]) >= (w - 22) as usize })
    );
    win.rt.pointer_move(1., 1.);
    win.rt.update(|_, tx| tx.focus(key, true));
    win.settle();
    assert_eq!(
        changed_pixels(&hover, &win.shot("see-all-focus"), target),
        0
    );
    win.press(Key::Enter);
    assert_eq!(
        win.rt.state.route,
        Route::Library(crate::model::MOVIES.into())
    );
}

#[test]
fn change_server_is_a_link_back_to_the_address() {
    let mut win = Window::new((720., 640.), Mode::Light, "de", |s| {
        s.route = Route::SignIn;
        s.server = Some(crate::app::Server {
            url: "https://media.example.org".into(),
            name: "Silo".into(),
            login_subtitle: String::new(),
            accent: None,
        });
    });
    let key = "signin-change-server";
    let target = win.bounds(key);
    let rest = win.shot("change-server-rest");
    let (x, y) = win.rt.find(key).unwrap();
    win.rt.pointer_move(x, y);
    win.settle();
    assert!(changed_pixels(&rest, &win.shot("change-server-hover"), target) > 20);
    win.click(key);
    assert_eq!(win.rt.state.route, Route::Start);
    win.bounds("signin-address");
}

#[test]
fn local_theme_details_fit_on_one_caption_line() {
    use crate::theme::file;

    let dir = crate::config::tests::TempDir::new("theme-caption");
    let def = file::parse(
        "name = 'Dusk'\nauthor = 'Lou'\nversion = '2.1'\ndescription = 'Evening light'",
    )
    .unwrap();
    file::install(&dir.0, &def).unwrap();
    let mut win = Window::new((1440., 1080.), Mode::Dark, "en", |s| {
        s.route = Route::Settings(SettingsPane::Appearance);
        s.set_theme_files(file::load_dir(&dir.0));
        s.use_theme("Dusk");
    });
    let key = format!("settings-swatch-{}", crate::theme::presets().len());
    let card = win.bounds(&key);
    assert_eq!(card[3], win.bounds("settings-swatch-0")[3]);
    let info = win.bounds(&format!("{key}-info"));
    let rename = win.bounds(&format!("{key}-rename"));
    let duplicate = win.bounds(&format!("{key}-copy"));
    assert!(info[0] + info[2] <= rename[0] && rename[0] + rename[2] <= duplicate[0]);
    win.rt.pointer_move(
        (info[0] + info[2] / 2) as f32,
        (info[1] + info[3] / 2) as f32,
    );
    win.settle();
    win.settle();
    win.shot("theme-info");
    win.click(&format!("{key}-rename"));
    win.bounds("settings-theme-name-input");
    win.shot("theme-rename");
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
fn tv_profile_icons_are_centred() {
    let mut win = Window::new((2560., 1440.), Mode::Dark, "de", |s| {
        signed_in(s);
        s.connection.tv_mode = true;
    });
    for key in [Key::Function(2), Key::Up, Key::Enter] {
        win.press(key);
    }
    assert_eq!(focus(&win.rt), "shell-profile-item-inbox");
    let image = win.shot("tv-profile");
    let scale = win.rt.zoom();
    for item in ["inbox", "watchlist", "party", "switch"] {
        let key = format!("shell-profile-item-{item}");
        let [x, y, _, h] = place(&win.rt, &key).map(|p| (p * scale).round() as u32);
        let px = |offset: f32| x + (scale * offset).round() as u32;
        let background = image.get_pixel(px(46.), y + h / 2)[0];
        let centre = |left, right| {
            let mut rows = (y..y + h).filter(|&j| {
                (px(left)..px(right)).any(|i| image.get_pixel(i, j)[0].abs_diff(background) > 90)
            });
            let top = rows.next().expect("top of the glyph");
            let bottom = rows.next_back().expect("bottom of the glyph");
            (top + bottom + 1) as f32 / 2.
        };
        // Compare the visible icon to the initial capital, excluding any descenders.
        let icon = centre(16., 38.);
        let capital = centre(54., 66.);
        assert!((icon - capital).abs() <= 1., "{item}: {icon} vs {capital}");
    }
}

#[test]
fn tv_focus_leaves_no_trail() {
    fn step(win: &mut Window, from: &str, arrow: Key, to: &str) {
        assert_eq!(focus(&win.rt), from);
        let [x, y, w, h] = win.bounds(from);
        win.rt.key(arrow.into());
        win.rt.frame(1. / 60.);
        assert_eq!(focus(&win.rt), to);
        let first = win.shot(&format!("{from}-first"));
        win.settle();
        let settled = win.shot(&format!("{from}-settled"));
        // Check the empty end of the row for even a faint tint, and the icon and label too.
        let fill = |image: &RgbaImage| *image.get_pixel(x + w - 12, y + h / 2);
        assert_eq!(fill(&first), fill(&settled), "{from}");
        assert!(
            changed_pixels(&first, &settled, [x, y, w, h]) < 20,
            "{from}"
        );
    }

    let mut win = Window::new((1024., 576.), Mode::Dark, "en", |s| {
        signed_in(s);
        s.connection.tv_mode = true;
        s.route = Route::Settings(SettingsPane::Appearance);
    });
    step(&mut win, "settings-nav-0", Key::Down, "settings-nav-1");
    win.press(Key::Function(2));
    win.press(Key::Up);
    step(&mut win, "tv-favourites", Key::Up, "tv-shows");
}

#[test]
fn keyboard_prompts_follow_a_rebound_shortcut() {
    let mut win = Window::new(SIZE, Mode::Light, "en", |s| {
        signed_in(s);
        s.route = Route::Settings(SettingsPane::Shortcuts);
    });
    win.click("shortcut-m");
    win.rt.key(rune::KeyEvent {
        key: Key::Text("Q".into()),
        mods: rune::Mods::SHIFT,
    });
    win.settle();
    win.shot("keyboard");
    let keys: Vec<_> = win
        .rt
        .elements()
        .into_iter()
        .filter(|e| !e.exiting && e.path.contains("shortcut-m/"))
        .filter_map(|e| e.text)
        .collect();
    assert_eq!(
        keys,
        [
            if cfg!(target_os = "macos") {
                "⇧"
            } else {
                "Shift"
            },
            "+",
            "Q"
        ]
    );
}

#[test]
fn controls_show_the_direction_to_press() {
    let mut win = Window::new(SIZE, Mode::Dark, "de", |s| {
        signed_in(s);
        s.route = Route::Settings(SettingsPane::Shortcuts);
        s.connection.tv_mode = true;
    });
    win.press(Key::Right);
    assert_eq!(focus(&win.rt), "settings-remote-0");
    win.shot("tv-remote");
    for _ in 0..8 {
        win.press(Key::Down);
    }
    assert_eq!(focus(&win.rt), "settings-pad-3");
    win.shot("tv-controller");
    for _ in 0..7 {
        win.press(Key::Down);
    }
    assert_eq!(focus(&win.rt), "settings-watching-2");
    let image = win.shot("tv-directions");
    // Both the remote ring and the D-pad should turn with the instruction. Measure
    // contrast against the row itself, since focus inverts the last row.
    for (i, active) in [
        [false, false, false, true],
        [false, true, false, false],
        [true, false, true, false],
    ]
    .into_iter()
    .enumerate()
    {
        let [x, y, w, h] = place(&win.rt, &format!("settings-watching-{i}-prompt"))
            .map(|p| (p * win.rt.zoom()).round() as u32);
        let bg = image.get_pixel(x, y)[0];
        for left in [x, x + w - h] {
            let lit = |dx, dy| {
                image
                    .view(left + dx, y + dy, h / 3, h / 3)
                    .pixels()
                    .any(|(_, _, p)| p[0].abs_diff(bg) > 150)
            };
            let mid = h / 3;
            let end = h - mid;
            assert_eq!(
                [lit(mid, 0), lit(end, mid), lit(mid, end), lit(0, mid)],
                active
            );
        }
    }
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
