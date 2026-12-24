//! Living-room navigation. Keep the editor focused while the pad types into it.
//! Rune handles spatial movement, scrolling, modal boundaries and Return.
use super::{font, kit, shell::sidebar};
use crate::app::{Route, Session, State, controller::Controller};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use rune::{Cx, El, Key, KeyEvent, Tx, col, row, text};
use std::cell::Cell;

#[derive(Default)]
pub struct Television {
    pub launch: bool,
    pub focused: Cell<bool>,
    pub controller: Option<Controller>,
    zoom: Cell<f32>,
    // One return target per history entry. Never keep text field contents.
    returns: Vec<(Route, String)>,
    keyboard: Option<Keyboard>,
    page_focus: Option<(Route, String)>,
}

impl Television {
    pub fn clear_profile(&mut self) {
        self.returns.clear();
        self.page_focus = None;
        self.keyboard = None;
    }

    pub fn typing(&self) -> bool {
        self.keyboard.is_some()
    }
}

impl State {
    pub fn tv_mode(&self) -> bool {
        self.tv.launch || self.connection.tv_mode
    }

    pub fn toggle_tv(&mut self, tx: &mut Tx) {
        let enabled = !self.tv_mode();
        self.tv.launch = false;
        self.connection.tv_mode = enabled;
        self.connection.save();
        self.tv.clear_profile();
        tx.instant();
        if enabled && tx.focused().is_none() {
            enter(self, tx);
        }
    }
}

pub fn configure(s: &State, cx: &mut Cx<State>) {
    s.tv.focused.set(cx.window_focused());
    // Rune re-runs the view with the new logical viewport on zoom changes.
    // Recover the unzoomed window dimensions before choosing the next scale.
    let (w, h) = cx.window_size();
    let last = s.tv.zoom.get().max(1.);
    let zoom = if s.tv_mode() {
        ((w / 1024.).min(h / 576.) * last * 64.).round().max(64.) / 64.
    } else {
        1.
    };
    s.tv.zoom.set(zoom);
    cx.zoom(zoom);
}

fn remember(s: &mut State, key: &str) {
    s.tv.returns
        .resize(s.history.len() + 1, (Route::Start, String::new()));
    s.tv.returns[s.history.len()] = (s.route.clone(), key.to_owned());
}

pub fn focus_sidebar(s: &mut State, tx: &mut Tx) {
    if tx.focus_within("page-content")
        && let Some(key) = tx.focused()
    {
        remember(s, key);
        s.tv.page_focus = Some((s.route.clone(), key.into()));
    }
    let key = sidebar::active(s);
    tx.focus(key.clone(), true);
    tx.scroll_into_view(key);
}

pub fn resume_page(s: &mut State, tx: &mut Tx) {
    if let Some((route, key)) = s.tv.page_focus.take()
        && route == s.route
    {
        tx.focus(key, true);
    } else {
        enter(s, tx);
    }
}

pub fn enter(s: &mut State, tx: &mut Tx) {
    if !s.tv_mode() || s.screens.party.open {
        return;
    }
    s.tv.page_focus = None;
    let depth = s.history.len();
    s.tv.returns.truncate(depth + 1);
    if let Some((route, key)) = s.tv.returns.get(depth)
        && *route == s.route
        && !matches!(route, Route::Library(_))
    {
        // A distant shelf may only have a virtual row placeholder. Reveal
        // the shelf first and let Rune focus its card once it is built.
        if let Some((shelf, index)) = key.rsplit_once('-')
            && *route == Route::Home
            && index.parse::<usize>().is_ok()
        {
            tx.scroll_center(shelf.to_owned());
            tx.focus_when_shown(key.clone(), true);
        } else {
            tx.focus(key.clone(), true);
            tx.scroll_into_view(key.clone());
        }
        return;
    }
    match s.route {
        Route::Home if s.catalog.items().is_empty() => tx.focus(sidebar::HOME, true),
        Route::Home => tx.focus("home-hero-actions", true),
        Route::Detail(_) => tx.focus("detail-actions", true),
        Route::Library(ref id) if !s.catalog.has_library_items(id) => focus_sidebar(s, tx),
        Route::Library(_) => {
            if !tx.focused().is_some_and(|k| k.starts_with("library-tile-")) {
                tx.focus("library-page", true);
            }
        }
        Route::Person(_) => tx.focus("page-content", true),
        Route::Settings(_) => tx.focus_next_in("settings-navigation", true),
        _ => {}
    }
}

pub fn preview(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.tv_mode() || ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo || ev.mods.shift {
        return false;
    }
    if tx.text_focused() && ev.key == Key::Function(8) {
        s.tv.keyboard = if s.tv.typing() {
            None
        } else {
            Some(Keyboard {
                field: tx.focused().unwrap_or_default().into(),
                ..Default::default()
            })
        };
        return true;
    }
    if let Some(board) = &mut s.tv.keyboard {
        if tx.focused() != Some(&board.field) || matches!(ev.key, Key::Escape | Key::Tab) {
            s.tv.keyboard = None;
            return ev.key == Key::Escape;
        }
        match ev.key {
            Key::Left => board.x = (board.x + COLS - 1) % COLS,
            Key::Right => board.x = (board.x + 1) % COLS,
            Key::Up => board.y = (board.y + ROWS - 1) % ROWS,
            Key::Down => board.y = (board.y + 1) % ROWS,
            Key::Enter => match board.character() {
                '⇧' => board.shift = !board.shift,
                '⌫' => tx.send_key(Key::Backspace.into()),
                '✓' => s.tv.keyboard = None,
                c => tx.send_key(Key::Text(c.to_string()).into()),
            },
            _ => return false,
        }
        return true;
    }
    if tx.focus_within(sidebar::KEY) {
        return false;
    }
    if ev.key == Key::Left
        && s.session == Session::SignedIn
        && tx.focus_within("page-content")
        && tx.focused().is_some_and(|k| {
            matches!(k, "home-hero-play" | "detail-play")
                || (k.starts_with("home-") && k.ends_with("-0"))
                || k.starts_with("settings-nav-")
        })
    {
        focus_sidebar(s, tx);
        return true;
    }
    if (ev.key == Key::Enter || matches!(&ev.key, Key::Text(s) if s == "p"))
        && s.menus.menu.is_none()
        && !s.screens.party.open
        && !tx.text_focused()
        && !matches!(s.route, Route::Start | Route::SignIn | Route::Player(_))
        && let Some(key) = tx.focused()
    {
        remember(s, key);
    }
    false
}

pub fn shortcut(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo || ev.mods.shift {
        return false;
    }
    if ev.key == Key::Function(9) && !tx.key_repeat() {
        s.toggle_tv(tx);
        return true;
    }
    if !s.tv_mode() {
        return false;
    }
    match ev.key {
        Key::Function(11) => tx.set_full_screen(!s.fullscreen.get()),
        _ if matches!(s.route, Route::Player(_)) => return false,
        Key::Function(2) if s.session == Session::SignedIn => {
            if tx.focus_within(sidebar::KEY) {
                resume_page(s, tx);
            } else {
                focus_sidebar(s, tx);
            }
        }
        Key::Escape | Key::BrowserBack if !matches!(s.route, Route::Start | Route::SignIn) => {
            if !s.back() {
                focus_sidebar(s, tx);
            }
        }
        _ => return false,
    }
    true
}

#[derive(Default)]
struct Keyboard {
    field: String,
    shift: bool,
    x: usize,
    y: usize,
}
const COLS: usize = 10;
const ROWS: usize = 5;
impl Keyboard {
    fn keys(&self) -> [&'static str; ROWS] {
        if self.shift {
            [
                "!@#$%^&*()",
                "QWERTYUIOP",
                "ASDFGHJKL+",
                "⇧ZXCVBNM_⌫",
                "?= ;',\"\\|✓",
            ]
        } else {
            [
                "1234567890",
                "qwertyuiop",
                "asdfghjkl@",
                "⇧zxcvbnm.⌫",
                "-/ :_+,#?✓",
            ]
        }
    }
    fn character(&self) -> char {
        self.keys()[self.y].chars().nth(self.x).unwrap()
    }
}

pub fn keyboard(s: &State, t: &Theme, cx: &Cx<State>) -> Option<El> {
    let board = s.tv.keyboard.as_ref()?;
    let mut keys = col().key("tv-keyboard").gap(space::S1);
    for (y, line) in board.keys().iter().enumerate() {
        let mut strip = row().gap(space::S1);
        for (x, c) in line.chars().enumerate() {
            let selected = x == board.x && y == board.y;
            strip = strip.child(
                col()
                    .size(42., 34.)
                    .center()
                    .radius(radius::R2)
                    .fill(if selected { t.accent } else { t.surface_3 })
                    .child(
                        text(if c == ' ' {
                            "␣".into()
                        } else {
                            c.to_string()
                        })
                        .font(font::HEAD_M)
                        .color(if selected { t.on_accent } else { t.fg }),
                    ),
            );
        }
        keys = keys.child(strip);
    }
    let (w, h) = cx.window_size();
    let above = cx
        .window_layout(&board.field)
        .is_some_and(|r| r[1] > h * 0.55);
    Some(
        kit::overlay::surface::panel(t, keys)
            .absolute((w - 480.) / 2., if above { space::S3 } else { h - 224. })
            .inert(),
    )
}

pub fn poll(s: &mut State, tx: &Tx) -> bool {
    if let Some(k) = &s.tv.keyboard
        && (!tx.text_focused() || tx.focused() != Some(&k.field))
    {
        s.tv.keyboard = None;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{self, SettingsPane},
        ui,
    };
    use rune::{Env, Runtime};

    fn catalogue() -> crate::model::Catalog {
        use crate::model::{Catalog, Item, Kind, Library, LibraryKind, Section, SectionType};
        let lib = Library {
            id: "films".into(),
            name: "Films".into(),
            kind: LibraryKind::Movies,
            sort_order: 0,
            total_count: 60,
        };
        let items: Vec<_> = (0..60)
            .map(|i| {
                let mut item = Item::new(
                    &format!("item-{i}"),
                    Kind::Movie,
                    &lib.id,
                    &format!("Film {i}"),
                );
                item.runtime_seconds = Some(3600);
                item
            })
            .collect();
        let shelves = items
            .chunks(10)
            .enumerate()
            .map(|(i, row)| Section {
                id: format!("shelf-{i}"),
                section_type: SectionType::RecentlyAdded,
                title: format!("Films {i}"),
                title_key: None,
                library_id: Some(lib.id.clone()),
                has_more: false,
                item_ids: row.iter().map(|item| item.id.clone()).collect(),
            })
            .collect();
        let extra = |id: &str, kind| Library {
            id: id.into(),
            name: id.into(),
            kind,
            sort_order: 1,
            total_count: 0,
        };
        let profile = crate::model::Profile {
            id: "one".into(),
            name: "Alex".into(),
            avatar: None,
            hue: 0.,
            is_primary: true,
            is_child: false,
            has_pin: false,
        };
        Catalog::new(
            vec![
                lib,
                extra("series", LibraryKind::Series),
                extra(crate::backend::FAVOURITES, LibraryKind::Movies),
                extra(crate::backend::WATCHLIST, LibraryKind::Movies),
            ],
            items,
            shelves,
            vec![profile],
        )
    }

    fn window(route: Route) -> Runtime<State> {
        let mut s = State {
            route,
            ..State::default()
        };
        if s.route == Route::Home {
            s.catalog = catalogue();
            s.session = Session::SignedIn;
        }
        s.connection.tv_mode = true;
        let mut rt = Runtime::new(s, ui::view, (1920., 1080.), Env::default());
        rt.configure(rune::runtime::api::RuntimeConfig {
            on_focus: Some(app::controller::on_focus),
            ..Default::default()
        });
        rt.set_media_keys(true);
        rt.on_key = Some(app::on_key);
        rt.poll = Some(app::poll);
        for &face in ui::font::FILES {
            rt.add_font(face);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        rt.frame(0.);
        rt.frame(0.1);
        rt
    }

    fn focus(rt: &Runtime<State>) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.focused && !e.exiting)
            .and_then(|e| e.key)
            .unwrap_or_default()
    }

    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.into());
        for _ in 0..4 {
            rt.frame(0.1);
        }
    }

    #[test]
    fn settings_navigation() {
        let mut rt = window(Route::Settings(SettingsPane::Appearance));
        assert_eq!(rt.viewport(), (1024., 576.));
        assert_eq!(focus(&rt), "settings-nav-0");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-tv");
        press(&mut rt, Key::Enter);
        assert!(!rt.state.tv_mode());
        assert_eq!(rt.viewport(), (1920., 1080.));
        press(&mut rt, Key::Function(9));
        assert!(rt.state.connection.tv_mode);
        assert_eq!(rt.viewport(), (1024., 576.));
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "settings-nav-0");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.route, Route::Settings(SettingsPane::Playback));
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-quality-trigger");
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.connection.playback.quality, "2160p");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("settings-forward-"));
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "settings-nav-1");
        press(&mut rt, Key::Function(9));
        assert!(!rt.state.tv_mode());
        assert_eq!(rt.viewport(), (1920., 1080.));
    }

    #[test]
    fn on_screen_keys_type_into_the_original_field() {
        let mut rt = window(Route::Start);
        press(&mut rt, Key::Function(8));
        assert!(rt.find("tv-keyboard").is_some());
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.screens.signin.address.text, "q");
        assert_eq!(focus(&rt), "signin-address-input");
    }

    #[test]
    fn shelves_and_back() {
        let mut rt = window(Route::Home);
        assert_eq!(focus(&rt), "home-hero-play");
        press(&mut rt, Key::Down);
        let first = focus(&rt);
        press(&mut rt, Key::Right);
        let card = focus(&rt);
        assert_ne!(card, first);
        press(&mut rt, Key::ContextMenu);
        assert!(rt.state.menus.is("card-actions"));
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), card);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        assert_eq!(focus(&rt), "detail-play");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), card);
        press(&mut rt, Key::Down);
        assert_ne!(focus(&rt), card);
        for n in 2..6 {
            press(&mut rt, Key::Down);
            assert!(
                focus(&rt).starts_with(&format!("home-shelf-{n}-")),
                "{}",
                focus(&rt)
            );
        }
        let last = focus(&rt);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), last);
        press(&mut rt, Key::Function(2));
        assert_eq!(focus(&rt), "tv-home");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), last);
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "tv-library-series");
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "tv-library-films");
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Library(_)));
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("library-tile-"));
        let selected = focus(&rt);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), selected);
    }

    #[test]
    fn sidebar_and_shelf_focus() {
        let mut rt = window(Route::Home);
        assert!(rt.find("header").is_none());
        assert!(rt.find("header-places").is_none());
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.focusable && e.path.contains("window-buttons"))
        );
        assert!(rt.find("home-shelf-0-next").is_none());
        assert!(rt.find("home-shelf-0-prev").is_none());
        press(&mut rt, Key::Down);
        let card = focus(&rt);
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "tv-home");
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        press(&mut rt, Key::Enter);
        assert!(rt.state.menus.is("shell-profile"));
        press(&mut rt, Key::Escape);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), card);
        for _ in 0..7 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "home-shelf-0-7");
        press(&mut rt, Key::Function(2));
        for _ in 0..3 {
            press(&mut rt, Key::Down);
        }
        assert_eq!(focus(&rt), "tv-library-lumen:favorites");
        press(&mut rt, Key::Enter);
        assert_eq!(
            rt.state.route,
            Route::Library(crate::backend::FAVOURITES.into())
        );
        assert_eq!(focus(&rt), "tv-library-lumen:favorites");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "home-shelf-0-7");
        press(&mut rt, Key::Function(2));
        for _ in 0..4 {
            press(&mut rt, Key::Down);
        }
        assert_eq!(focus(&rt), "tv-settings");
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "settings-nav-0");
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "tv-settings");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-nav-0");
    }

    #[test]
    fn desktop_paging_arrows_are_pointer_only() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Function(9));
        let arrows: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting
                    && matches!(
                        e.key.as_deref(),
                        Some("home-shelf-0-next" | "home-shelf-0-prev")
                    )
            })
            .collect();
        assert_eq!(arrows.len(), 2);
        assert!(arrows.iter().all(|e| !e.focusable));
    }

    #[test]
    fn search_from_the_pad() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Command('k'));
        assert_eq!(focus(&rt), "header-search-input");
        press(&mut rt, Key::Function(8));
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.search.text, "1");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        assert_eq!(focus(&rt), "detail-play");
    }

    #[test]
    fn playback() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Player(_)));
        rt.update(|s, _| {
            let Route::Player(id) = &s.route else {
                unreachable!()
            };
            s.screens.watch.id = Some(id.clone());
        });
        rt.frame(0.1);
        press(&mut rt, Key::Enter);
        assert!(rt.state.screens.watch.paused);
        let (send, pad) = Controller::simulated();
        rt.window_focus(true);
        rt.frame(0.1);
        rt.update(|s, _| s.tv.controller = Some(pad));
        let button = |rt: &mut Runtime<State>, b| {
            send.send(b).unwrap();
            rt.frame(0.1);
            rt.frame(0.1);
        };
        button(&mut rt, gilrs::Button::West);
        assert!(!rt.state.screens.watch.paused);
        button(&mut rt, gilrs::Button::RightTrigger);
        let position = rt.state.screens.watch.position;
        assert!(position > 0.);
        press(&mut rt, Key::Right);
        assert!(rt.state.screens.watch.position > position);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "play");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "back10");
        press(&mut rt, Key::Function(7));
        assert_eq!(focus(&rt), "track-off");
        press(&mut rt, Key::Escape);
        press(&mut rt, Key::Escape);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
    }
}
