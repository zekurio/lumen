//! Living-room navigation: where the remote goes when a page opens, closes or ends. Rune handles
//! spatial movement, modal boundaries and Return.
use super::shell::sidebar;
use crate::app::{Route, Session, State, controller::Controller, keys::Act};
use rune::{Cx, El, Key, KeyEvent, Spring, Tx};
use std::cell::Cell;

pub mod keyboard;
#[cfg(test)]
pub mod testing;

/// How a page or a shelf follows the remote. It keeps its speed while an arrow is held.
pub const GLIDE: Spring = Spring::new(0.22, 0.);

#[derive(Clone, Copy, Default)]
struct Zoom {
    scale: f32,
    applied: f32,
    requested: f32,
}

#[derive(Default)]
pub struct Television {
    pub launch: bool,
    pub focused: Cell<bool>,
    pub controller: Option<Controller>,
    zoom: Cell<Zoom>,
    // One return target per history entry. Never keep text field contents.
    returns: Vec<(Route, String)>,
    keyboard: Option<keyboard::Board>,
    /// The field that opens the keyboard when it gets the focus.
    arriving: Option<String>,
    /// The field with focus.
    field: Option<std::rc::Rc<keyboard::Field>>,
    /// The field that an arrow is about to leave, and the arrow.
    leaving: Option<(std::rc::Rc<keyboard::Field>, Key)>,
    /// The text in the field with focus was typed on a real keyboard.
    by_hand: bool,
    page_focus: Option<(Route, String)>,
    /// The remote is in the sidebar, so the sidebar shows its words.
    pub rail: bool,
    /// The arrows moved in the sidebar since it opened or since something was chosen there.
    pub choosing: bool,
}

impl Television {
    pub fn clear_profile(&mut self) {
        self.returns.clear();
        self.page_focus = None;
        self.keyboard = None;
        self.arriving = None;
        self.field = None;
        self.rail = false;
    }

    /// Drops the return target of a page that leaves the history.
    pub fn forget(&mut self, depth: usize) {
        if depth < self.returns.len() {
            self.returns.remove(depth);
        }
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
        super::screens::watch::forget_remote(self);
        if !enabled {
            // A desk has these in its header instead.
            let page = |route: &Route| !matches!(route, Route::Search | Route::Inbox);
            self.history.retain(page);
            if !page(&self.route) {
                self.back_or_home();
            }
        }
        tx.instant();
        if enabled && tx.focused().is_none() {
            enter(self, tx);
        }
    }
}

pub fn configure(s: &State, cx: &mut Cx<State>) {
    s.tv.focused.set(cx.window_focused());
    // Rune can measure a virtual grid several times before applying cx.zoom.
    // Only the pass at the new scale sees a viewport divided by the requested zoom.
    let mut zoom = s.tv.zoom.get();
    let scale = cx.env().scale;
    if zoom.scale != scale {
        zoom.scale = scale;
        zoom.applied = zoom.requested.max(1.);
    }
    zoom.requested = if s.tv_mode() {
        let (w, h) = cx.window_size();
        let fit = (w / 1024.).min(h / 576.) * zoom.applied;
        // Keep the request within Rune's zoom limit so the next pass agrees with it.
        ((fit * 64.).round() / 64.).clamp(1., 10.)
    } else {
        1.
    };
    s.tv.zoom.set(zoom);
    cx.zoom(zoom.requested);
}

fn remember(s: &mut State, key: &str) {
    // What stands in for a page that is not there is gone once the page is.
    if crate::app::online::page_state(s).is_some() {
        return;
    }
    s.tv.returns
        .resize(s.history.len() + 1, (Route::Start, String::new()));
    s.tv.returns[s.history.len()] = (s.route.clone(), key.to_owned());
}

/// Lets Left leave a row whose first element is keyed `first`. Rune keeps an arrow that has
/// reached the end of a focus group. From any other row it goes to whatever is drawn further
/// left, such as a card of a shelf below that has moved on.
pub fn edge(row: El, first: String) -> El {
    row.chain_on_key(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
        let leaves = ev.key == Key::Left
            && s.tv_mode()
            && s.session == Session::SignedIn
            && tx.focused() == Some(first.as_str());
        if leaves {
            focus_sidebar(s, tx);
        }
        leaves
    })
}

/// Leads Up from a row to `above`, for a row whose way back is one certain control. Rune would
/// look for whatever is drawn nearest.
pub fn up(row: El, above: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row.chain_on_key(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
        let leaves = ev.key == Key::Up && s.tv_mode();
        if leaves {
            above(s, tx);
        }
        leaves
    })
}

/// A control at the far end of a page's head. Left leads to the sidebar and Down to `below`.
/// Rune would look for whatever is drawn nearest, which can be anywhere on the page.
pub fn corner(el: El, below: impl Fn(&mut State, &mut Tx) -> bool + 'static) -> El {
    el.chain_on_key(
        move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            _ if !s.tv_mode() => false,
            Key::Left => {
                focus_sidebar(s, tx);
                true
            }
            Key::Down => below(s, tx),
            _ => false,
        },
    )
}

/// Brings back the top of the page when the remote reaches its first controls, so that the
/// title above them is in view again.
pub fn top(el: El) -> El {
    el.on_focus_within_change(|s: &mut State, on: bool, tx: &mut Tx| {
        if on && s.tv_mode() && tx.focus_visible() {
            tx.scroll_to_with(super::shell::SCROLL_KEY, 0., 0., GLIDE);
        }
    })
}

pub fn focus_sidebar(s: &mut State, tx: &mut Tx) {
    if tx.focus_within("page-content")
        && let Some(key) = tx.focused()
    {
        remember(s, key);
        s.tv.page_focus = Some((s.route.clone(), key.into()));
    }
    s.tv.choosing = true;
    tx.focus(sidebar::start(s), true);
}

pub fn resume_page(s: &mut State, tx: &mut Tx) {
    s.tv.choosing = false;
    if let Some((route, key)) = s.tv.page_focus.take()
        && route == s.route
    {
        if matches!(route, Route::Library(_)) && key.starts_with("library-tile-") {
            return super::screens::library::resume(s, &key, tx);
        }
        match still_there(s, &key) {
            Some(now) if now == key => tx.focus(key, true),
            Some(now) => {
                tx.scroll_center(now.clone());
                tx.focus_when_shown(now, true);
            }
            None => enter(s, tx),
        }
    } else {
        enter(s, tx);
    }
}

/// The shelf of a tile or of the "See all" after it, and where in the shelf the tile is.
fn on_shelf(key: &str) -> Option<(&str, Option<usize>)> {
    if let Some(shelf) = key.strip_suffix("-see-all") {
        return Some((shelf, None));
    }
    let (shelf, index) = key.rsplit_once('-')?;
    Some((shelf, Some(index.parse().ok()?)))
}

/// Where to go back to for what was keyed `key`. A row can have become shorter since, or be gone
/// with the request that was withdrawn.
fn still_there(s: &State, key: &str) -> Option<String> {
    use super::screens::{home, requests};
    if s.route == Route::MyRequests {
        return requests::mine::holds(s, key).then(|| key.to_owned());
    }
    let Some((shelf, place)) = on_shelf(key) else {
        return Some(key.to_owned());
    };
    let tiles = match s.route {
        Route::Home if shelf.starts_with("home-") => home::shelves::tiles(s, shelf),
        Route::Requests if shelf.starts_with("requests-") => requests::hub::tiles(s, shelf),
        _ => return Some(key.to_owned()),
    };
    let last = tiles.checked_sub(1)?;
    Some(match place {
        Some(at) if at > last => format!("{shelf}-{last}"),
        _ => key.to_owned(),
    })
}

/// Right and Back lead to the page the sidebar lies over. When the remote never was on that page,
/// because it is still loading or has nothing to press, Back leads to the one before it.
pub fn leave_sidebar(s: &mut State, back: bool, tx: &mut Tx) {
    let left = s.tv.page_focus.as_ref();
    let was_here = left.is_some_and(|(route, _)| *route == s.route);
    if !(back && !was_here && s.back()) {
        resume_page(s, tx);
    }
}

/// Whether a newly mounted page may take the remote. False while the viewer is using the sidebar
/// or an overlay.
pub fn can_enter(s: &State) -> bool {
    s.tv_mode() && !s.tv.choosing && s.menus.menu.is_none() && !s.screens.party.open
}

pub fn enter(s: &mut State, tx: &mut Tx) {
    if !can_enter(s) {
        return;
    }
    s.tv.page_focus = None;
    if matches!(crate::app::online::page_state(s), Some(Err(_))) {
        return tx.focus("page-retry", true);
    }
    let depth = s.history.len();
    s.tv.returns.truncate(depth + 1);
    let back = s.tv.returns.get(depth);
    let back = back.filter(|(route, _)| *route == s.route).cloned();
    if matches!(s.route, Route::Library(_)) {
        super::screens::library::enter(s, back.as_ref().map(|(_, key)| key.as_str()), tx);
        return;
    }
    let back = back.and_then(|(route, key)| Some((route, still_there(s, &key)?)));
    if let Some((route, key)) = &back {
        if *route == Route::Search {
            super::screens::search::resume(s, key, tx);
            return;
        }
        // A distant shelf may only have a virtual row placeholder. Reveal
        // the shelf first and let Rune focus its card once it is built.
        if let Some((shelf, _)) = on_shelf(key)
            && matches!(route, Route::Home | Route::Requests)
        {
            tx.scroll_center(shelf.to_owned());
            tx.focus_when_shown(key.clone(), true);
        } else if matches!(route, Route::RequestList(_) | Route::MyRequests) {
            // Only the rows in view are there, so this one has to be scrolled to first.
            tx.scroll_center(key.clone());
            tx.focus_when_shown(key.clone(), true);
        } else if matches!(route, Route::Detail(_)) {
            super::screens::detail::enter(s, Some(key), tx);
        } else {
            tx.focus(key.clone(), true);
            tx.scroll_into_view(key.clone());
        }
        return;
    }
    match s.route {
        Route::Home => super::screens::home::enter(s, tx),
        Route::Detail(_) => super::screens::detail::enter(s, None, tx),
        Route::Person(_) => super::screens::detail::enter_person(s, tx),
        Route::Settings(_) => tx.focus_next_in("settings-navigation", true),
        Route::Requests | Route::MyRequests | Route::RequestList(_) | Route::Request(..) => {
            match super::screens::requests::first(s) {
                Some(key) => tx.focus(key, true),
                None => focus_sidebar(s, tx),
            }
        }
        Route::Search => super::screens::search::open(s, tx),
        // It loads first, and then finds its own line.
        Route::Inbox => s.screens.inbox = Default::default(),
        Route::Library(_) | Route::Start | Route::SignIn | Route::Player(_) => {}
    }
}

pub fn preview(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.tv_mode() {
        return false;
    }
    let plays = s.connection.pressed(Act::PlayTitle, ev, tx);
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo || ev.mods.shift);
    if !plays && !plain {
        return false;
    }
    // A field would only let go of the focus, and the remote would be nowhere.
    if ev.key == Key::Escape && tx.text_focused() {
        crate::app::on_key(s, ev, tx);
        return true;
    }
    if tx.focus_within(sidebar::KEY) {
        return false;
    }
    // The sheet of a card can open its page as well.
    let opens = plays || matches!(&ev.key, Key::Enter | Key::ContextMenu);
    if opens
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
    if s.connection.pressed(Act::TvMode, ev, tx) && !tx.key_repeat() {
        s.toggle_tv(tx);
        return true;
    }
    if !s.tv_mode() {
        return false;
    }
    let sidebar = s.connection.pressed(Act::Sidebar, ev, tx);
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.logo || ev.mods.shift);
    if !sidebar && !plain {
        return false;
    }
    match ev.key {
        Key::Function(11) => tx.set_full_screen(!s.fullscreen.get()),
        _ if matches!(s.route, Route::Player(_)) => return false,
        _ if sidebar && s.session == Session::SignedIn => {
            if tx.focus_within(sidebar::KEY) {
                resume_page(s, tx);
            } else {
                focus_sidebar(s, tx);
            }
        }
        // The page had nothing further left, or has nothing yet.
        Key::Left
            if s.session == Session::SignedIn
                && (tx.focus_within("page-content") || tx.focused().is_none()) =>
        {
            focus_sidebar(s, tx);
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

pub fn poll(s: &mut State, tx: &Tx) -> bool {
    keyboard::poll(s, tx)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        app::{self, SettingsPane},
        ui,
    };
    use rune::{Env, Runtime};

    pub(crate) fn catalogue() -> crate::model::Catalog {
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
            name: match id {
                crate::backend::WATCHLIST => crate::i18n::tr("common.watchlist"),
                crate::backend::FAVOURITES => crate::i18n::tr("common.favourites"),
                _ => id,
            }
            .into(),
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
        television(s)
    }

    /// The window on a television, with `s` in it.
    pub(crate) fn television(mut s: State) -> Runtime<State> {
        s.connection.tv_mode = true;
        let mut rt = Runtime::new(s, ui::view, (1920., 1080.), Env::default());
        rt.configure(rune::runtime::api::RuntimeConfig {
            on_focus: Some(app::controller::on_focus),
            on_key_capture: Some(app::on_key_capture),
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

    pub(crate) fn focus(rt: &Runtime<State>) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.focused && !e.exiting)
            .and_then(|e| e.key)
            .unwrap_or_default()
    }

    pub(crate) fn place(rt: &Runtime<State>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("{key} is not there"))
            .rect
    }

    pub(crate) fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.into());
        for _ in 0..4 {
            rt.frame(0.1);
        }
    }

    #[test]
    fn tv_zoom_fits_the_window_after_tiling() {
        let mut rt = window(Route::Home);
        rt.update(|s, _| s.go(Route::Library("films".into())));
        rt.frame(0.1);
        for (size, scale, expected) in [
            ((2560., 1440.), 1., 2.5),
            ((1268., 686.), 1., 1.1875),
            ((1268., 1384.), 1., 1.234375),
            ((960., 540.), 1., 1.),
            ((1280., 720.), 1.5, 1.25),
            ((1920., 1080.), 1., 1.875),
        ] {
            rt.set_viewport(size, scale);
            for _ in 0..3 {
                rt.frame(0.1);
                assert_eq!(rt.zoom(), expected, "{size:?} {:?}", rt.viewport());
            }
        }
        press(&mut rt, Key::Function(9));
        assert_eq!(rt.zoom(), 1.);
        press(&mut rt, Key::Function(9));
        assert_eq!(rt.viewport(), (1024., 576.));
    }

    #[test]
    fn settings_navigation() {
        let mut rt = window(Route::Settings(SettingsPane::Appearance));
        assert_eq!(rt.viewport(), (1024., 576.));
        assert_eq!(focus(&rt), "settings-nav-0");
        // Every pane shows as the remote passes it, and the list ends where it ends.
        for (i, pane) in [
            SettingsPane::Playback,
            SettingsPane::Subtitles,
            SettingsPane::Audio,
            SettingsPane::Profiles,
            SettingsPane::Server,
            SettingsPane::Shortcuts,
            SettingsPane::About,
        ]
        .into_iter()
        .enumerate()
        {
            press(&mut rt, Key::Down);
            assert_eq!(focus(&rt), format!("settings-nav-{}", i + 1));
            assert_eq!(rt.state.route, Route::Settings(pane));
        }
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "settings-nav-7");
        for _ in 0..6 {
            press(&mut rt, Key::Up);
        }
        assert_eq!(focus(&rt), "settings-nav-1");
        // Right and OK go in, Left and Back come out, at the pane that is open.
        for (enter, leave) in [
            (Key::Right, Key::Left),
            (Key::Enter, Key::Escape),
            (Key::Right, Key::BrowserBack),
        ] {
            press(&mut rt, enter);
            assert_eq!(focus(&rt), "settings-quality-trigger");
            press(&mut rt, leave);
            assert_eq!(focus(&rt), "settings-nav-1");
            assert_eq!(rt.state.route, Route::Settings(SettingsPane::Playback));
        }
        // A pane keeps the line it was left on, also while another one shows.
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-back-trigger");
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-theme-trigger");
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-back-trigger");
    }

    #[test]
    fn settings_change_in_sheets_and_on_their_lines() {
        let mut rt = window(Route::Settings(SettingsPane::Playback));
        press(&mut rt, Key::Right);
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "settings-quality-item-0");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.connection.playback.quality, "2160p");
        assert_eq!(focus(&rt), "settings-quality-trigger");
        // The sheet opens on the current choice, and leaving it changes nothing.
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "settings-quality-item-1");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.connection.playback.quality, "2160p");
        assert_eq!(focus(&rt), "settings-quality-trigger");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.connection.playback.skip_forward, 30);
        assert_eq!(rt.state.connection.playback.skip_back, 10);
        assert_eq!(focus(&rt), "settings-forward-trigger");
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "settings-autoplay");
        press(&mut rt, Key::Enter);
        assert!(!rt.state.connection.playback.next_episode);
        assert_eq!(focus(&rt), "settings-autoplay");
    }

    #[test]
    fn a_theme_is_picked_from_its_colours() {
        let mut rt = window(Route::Settings(SettingsPane::Appearance));
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "settings-theme-trigger");
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "settings-theme-item-0");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.active_choice().theme.name, "Kornblume");
        assert_eq!(focus(&rt), "settings-theme-trigger");
        // Nothing on the pane needs a pointer or a keyboard.
        for key in ["settings-hue", "settings-hex", "settings-theme-add"] {
            assert!(rt.find(key).is_none(), "{key}");
        }
        // The way back to the desk is last, out of reach of a second press on the way in.
        for _ in 0..8 {
            press(&mut rt, Key::Down);
        }
        assert_eq!(focus(&rt), "settings-tv");
        press(&mut rt, Key::Enter);
        assert!(!rt.state.tv_mode());
        assert_eq!(rt.viewport(), (1920., 1080.));
        press(&mut rt, Key::Function(9));
        assert!(rt.state.connection.tv_mode);
        assert_eq!(rt.viewport(), (1024., 576.));
    }

    /// Arrows do not scroll, so whatever a pane says has to be on a line the remote can reach.
    #[test]
    fn the_remote_reaches_the_end_of_every_pane() {
        use crate::backend::dashboard as d;
        let mut rt = window(Route::Home);
        rt.update(|s, _| {
            s.server = Some(app::Server {
                url: "https://media.example.org".into(),
                name: "Example".into(),
                login_subtitle: String::new(),
                accent: None,
            });
            s.catalog.set_profile("one");
            s.online.dashboard = d::Dashboard {
                stats: Some(d::Stats {
                    total_movies: 1,
                    total_shows: 2,
                    total_files: 3,
                    total_storage_bytes: 4,
                }),
                activity: Some(d::Activity {
                    profiles_active_24h: 1,
                    buckets: std::array::from_fn(|i| d::Bucket {
                        direct: i as u64,
                        ..Default::default()
                    }),
                }),
                sessions: Some(d::Sessions {
                    count: 9,
                    items: Vec::new(),
                }),
                incomplete: true,
            };
        });
        for (pane, last) in [
            (SettingsPane::Appearance, "settings-tv"),
            (SettingsPane::Playback, "settings-skip"),
            (SettingsPane::Subtitles, "settings-sub-edge-trigger"),
            (SettingsPane::Audio, "settings-output-trigger"),
            (SettingsPane::Profiles, "settings-profile-one"),
            (SettingsPane::Server, "settings-server-refresh"),
            (SettingsPane::Shortcuts, "settings-watching-2"),
            (SettingsPane::About, "settings-about-source"),
        ] {
            rt.update(move |s, tx| {
                s.route = Route::Settings(pane);
                tx.focus_next_in("settings-navigation", true);
            });
            for _ in 0..4 {
                rt.frame(0.1);
            }
            press(&mut rt, Key::Right);
            let first = focus(&rt);
            let mut before = String::new();
            while focus(&rt) != before {
                before = focus(&rt);
                let [x, y, w, h] = place(&rt, &before);
                assert!(
                    x >= 304. && x + w <= 1024. && y >= 0. && y + h <= 576.,
                    "{before} is at {:?}",
                    [x, y, w, h]
                );
                assert!(h >= 48., "{before} is {h} tall");
                press(&mut rt, Key::Down);
            }
            assert_eq!(before, last, "{pane:?}");
            while focus(&rt) != first {
                press(&mut rt, Key::Up);
            }
        }
    }

    #[test]
    fn leaving_the_server_asks_first_and_returns_to_its_line() {
        let mut rt = window(Route::Home);
        rt.update(|s, _| {
            s.server = Some(app::Server {
                url: "https://media.example.org".into(),
                name: "Example".into(),
                login_subtitle: String::new(),
                accent: None,
            });
            s.catalog.set_profile("one");
            s.go(Route::Settings(SettingsPane::Server));
        });
        for _ in 0..4 {
            rt.frame(0.1);
        }
        press(&mut rt, Key::Right);
        for (line, safe) in [
            ("settings-sign-out", "shell-sign-out-item-stay"),
            ("settings-change-server", "settings-leave-server-item-stay"),
        ] {
            press(&mut rt, Key::Down);
            assert_eq!(focus(&rt), line);
            press(&mut rt, Key::Enter);
            assert_eq!(focus(&rt), safe);
            press(&mut rt, Key::Enter);
            assert_eq!(focus(&rt), line);
            assert_eq!(rt.state.session, Session::SignedIn);
            assert!(rt.state.server.is_some());
        }
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert!(rt.state.server.is_none());
        assert_eq!(rt.state.session, Session::SignedOut);
    }

    /// A toast is there long enough to read, and never over what the remote is on.
    #[test]
    fn toasts_keep_clear_of_focus() {
        use crate::ui::kit::overlay::Toast;
        let mut rt = window(Route::Home);
        rt.update(|s, tx| {
            let toast = Toast::ok("Added to your watchlist").action("Undo", "undo");
            s.toasts.push(toast, tx);
        });
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert_eq!(focus(&rt), "home-hero-play");
        let [x, y, w, h] = place(&rt, "toast");
        assert!(x >= 224. && y >= 0. && h >= 48., "{:?}", [x, y, w, h]);
        assert!(y + h < place(&rt, "home-hero-play")[1]);
        assert!(rt.find("toast-action").is_none());
        for _ in 0..45 {
            rt.frame(0.1);
        }
        assert!(rt.find("toast").is_some(), "gone before it can be read");
        rt.update(|s, _| s.route = Route::Settings(SettingsPane::Appearance));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert_eq!(focus(&rt), "settings-nav-0");
        let nav = place(&rt, "settings-nav-0");
        assert!(place(&rt, "toast")[1] > nav[1] + nav[3]);
        for _ in 0..40 {
            rt.frame(0.1);
        }
        assert!(rt.state.toasts.current().is_none());
    }

    /// Only the address is wanted on the first page, so its keyboard is open from the start.
    #[test]
    fn on_screen_keys_type_into_the_original_field() {
        let mut rt = window(Route::Start);
        assert!(rt.state.tv.typing());
        let panel = place(&rt, "tv-keyboard");
        assert_eq!((panel[0], panel[2]), (0., 1024.));
        assert_eq!(panel[1] + panel[3], 576.);
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert!(!rt.state.tv.typing());
        assert_eq!(rt.state.screens.signin.address.text, "t");
        assert_eq!(focus(&rt), "signin-address-input");
        press(&mut rt, Key::Function(8));
        assert!(rt.state.tv.typing());
        press(&mut rt, Key::Function(8));
        assert!(!rt.state.tv.typing());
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
        assert_eq!(focus(&rt), "tv-search");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), last);
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "tv-movies");
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "tv-shows");
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Library("films".into()));
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        assert!(focus(&rt).starts_with("library-tile-"));
        let selected = focus(&rt);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), selected);
    }

    /// The last tile of a shelf leads back to itself, also from a shelf far down the page.
    #[test]
    fn see_all_and_back() {
        let mut rt = window(Route::Home);
        for _ in 0..6 {
            press(&mut rt, Key::Down);
        }
        for _ in 0..10 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "home-shelf-5-see-all");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Library("films".into()));
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "home-shelf-5-see-all");
    }

    /// There is one text to search for, so there is one page with results to go back to.
    #[test]
    fn a_new_search_replaces_the_one_before() {
        let mut rt = window(Route::Home);
        for word in ["film 1", "film 2"] {
            press(&mut rt, crate::app::keys::PAD_SEARCH);
            assert_eq!(rt.state.route, Route::Search);
            for c in word.chars() {
                press(&mut rt, Key::Text(c.to_string()));
            }
            press(&mut rt, Key::Enter);
            assert_eq!(focus(&rt), "search-result-0");
            press(&mut rt, Key::Enter);
            assert!(matches!(rt.state.route, Route::Detail(_)));
        }
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Search);
        assert_eq!(focus(&rt), "search-result-0");
        press(&mut rt, Key::Escape);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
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
        assert_eq!(focus(&rt), "tv-search");
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        // The list ends here and does not start again from below.
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        press(&mut rt, Key::Enter);
        assert!(rt.state.menus.is("shell-profile"));
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "header-avatar");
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
        assert_eq!(focus(&rt), "tv-favourites");
        press(&mut rt, Key::Enter);
        assert_eq!(
            rt.state.route,
            Route::Library(crate::backend::FAVOURITES.into())
        );
        // Nothing in it, but its page has a button that leads on.
        assert_eq!(focus(&rt), "library-home");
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
        press(&mut rt, crate::app::keys::PAD_SEARCH);
        assert_eq!(rt.state.route, Route::Search);
        assert_eq!(focus(&rt), "search-key-a");
        // With nothing typed there are the newest titles to go to.
        for _ in 0..6 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "search-result-0");
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "search-key-f");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
        // The page is for a television only.
        press(&mut rt, crate::app::keys::PAD_SEARCH);
        press(&mut rt, Key::Function(9));
        assert!(!rt.state.tv_mode());
        assert_eq!(rt.state.route, Route::Home);
    }

    /// Everything a page shows has to stay where it is while the sidebar opens over it.
    #[test]
    fn the_sidebar_opens_over_the_page() {
        let mut rt = window(Route::Home);
        let info = place(&rt, "home-hero-info");
        assert_eq!(place(&rt, "tv-sidebar")[2], 64.);
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "tv-search");
        assert!(rt.state.tv.rail);
        assert_eq!(place(&rt, "tv-sidebar")[2], 240.);
        assert_eq!(place(&rt, "home-hero-info"), info);
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "home-hero-play");
        assert!(!rt.state.tv.rail);
        assert_eq!(place(&rt, "tv-sidebar")[2], 64.);
    }

    /// The sidebar is short however many libraries there are, and Settings stand at its end.
    #[test]
    fn the_sidebar_has_one_row_for_movies_and_one_for_shows() {
        use crate::model::{Catalog, Library, LibraryKind};
        let library = |id: &str, kind| Library {
            id: id.into(),
            name: id.into(),
            kind,
            sort_order: 0,
            total_count: 0,
        };
        let mut rt = window(Route::Home);
        rt.update(|s, _| {
            s.requests = crate::app::requests::Requests::sample();
            s.catalog = Catalog::new(
                vec![
                    library("series", LibraryKind::Series),
                    library("films", LibraryKind::Movies),
                    library("documentaries", LibraryKind::Movies),
                    library("books", LibraryKind::Audiobooks),
                    library(crate::backend::FAVOURITES, LibraryKind::Movies),
                    library(crate::backend::WATCHLIST, LibraryKind::Movies),
                ],
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
        });
        rt.frame(0.1);
        let rows = [
            "header-avatar",
            "tv-search",
            "tv-movies",
            "tv-shows",
            "tv-favourites",
            "tv-requests",
            "tv-settings",
        ];
        rt.update(focus_sidebar);
        press(&mut rt, Key::Up);
        for row in rows {
            assert_eq!(focus(&rt), row);
            press(&mut rt, Key::Down);
        }
        let shown = rt.elements();
        let shown = shown.iter().filter(|e| {
            e.focusable && !e.exiting && e.path.contains(sidebar::KEY) && e.key.is_some()
        });
        assert_eq!(shown.count(), rows.len());
        // As far from the bottom edge as the profile is from the top one.
        let (first, last) = (place(&rt, "header-avatar"), place(&rt, "tv-settings"));
        assert_eq!(first[1], 576. - last[1] - last[3]);

        // The other libraries are on the pages of those that have a row.
        for _ in 0..4 {
            press(&mut rt, Key::Up);
        }
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Library("films".into()));
        rt.update(|_, tx| tx.focus("library-switch-trigger", true));
        rt.frame(0.1);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "library-switch-item-documentaries");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.route, Route::Library("documentaries".into()));
        rt.update(focus_sidebar);
        rt.frame(0.1);
        assert_eq!(focus(&rt), "tv-movies");
    }

    /// Home has no row, so Back finds it from everywhere the sidebar leads to.
    #[test]
    fn back_from_a_place_in_the_sidebar_is_home() {
        let mut rt = window(Route::Home);
        for row in ["tv-movies", "tv-shows", "tv-movies"] {
            rt.update(focus_sidebar);
            rt.update(|_, tx| tx.focus(row, true));
            press(&mut rt, Key::Enter);
        }
        assert_eq!(rt.state.route, Route::Library("films".into()));
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
        // The watchlist is with the profile.
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "shell-profile-item-watchlist");
        press(&mut rt, Key::Enter);
        let watchlist = Route::Library(crate::backend::WATCHLIST.into());
        assert_eq!(rt.state.route, watchlist);
        press(&mut rt, Key::Function(2));
        assert_eq!(focus(&rt), "header-avatar");
        // Settings are a visit: Back leads to the page they were opened from.
        for _ in 0..6 {
            press(&mut rt, Key::Down);
        }
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Settings(_)));
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, watchlist);
    }

    /// Every menu is a sheet along the right edge, with the remote on the current choice.
    #[test]
    fn a_menu_is_a_sheet() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Down);
        let card = focus(&rt);
        press(&mut rt, Key::ContextMenu);
        assert_eq!(focus(&rt), "card-actions-item-info");
        let sheet = place(&rt, "card-actions-menu");
        assert_eq!((sheet[0] + sheet[2], sheet[3]), (1024., 576.));
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "card-actions-item-info");
        for _ in 0..8 {
            press(&mut rt, Key::Down);
        }
        assert_eq!(focus(&rt), "card-actions-item-watched");
        press(&mut rt, Key::Left);
        assert!(rt.state.menus.menu.is_none());
        assert_eq!(focus(&rt), card);
    }

    /// A shelf that has moved on leaves a card further left than Play, and Rune would go there.
    #[test]
    fn left_from_play_opens_the_sidebar_over_a_shelf_that_moved() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Down);
        for _ in 0..4 {
            press(&mut rt, Key::Right);
        }
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "home-hero-info");
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "home-hero-play");
        assert!(place(&rt, "home-shelf-0-2")[0] < place(&rt, "home-hero-play")[0]);
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "tv-search");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "home-hero-play");
    }

    /// The colours in the square of the sidebar's row `key` that holds its icon.
    fn icon_ink(rt: &Runtime<State>, key: &str) -> Vec<[f32; 4]> {
        let [x, y, _, h] = place(rt, key).map(|v| v * 1920. / 1024.);
        let inside = |r: [f32; 4]| r[0] >= x && r[0] < x + h && r[1] >= y && r[1] < y + h;
        let mut inks: Vec<_> = rt
            .core()
            .instances
            .iter()
            .filter(|i| i.kind() == Some(rune::render::Kind::Glyph) && inside(i.rect))
            .map(|i| i.fill)
            .collect();
        inks.dedup();
        inks
    }

    /// The row turns light at once, so what is on it has to turn dark in the same frame. A mouse
    /// that lies still must not hold that back while the page moves.
    #[test]
    fn a_row_and_its_words_light_up_together() {
        for mouse in [None, Some((900., 300.))] {
            let mut rt = window(Route::Home);
            if let Some((x, y)) = mouse {
                rt.pointer_move(x, y);
                rt.frame(0.1);
            }
            for key in [Key::Down, Key::Up, Key::Left] {
                rt.key(key.into());
                rt.frame(0.02);
            }
            assert_eq!(focus(&rt), "tv-search");
            let first = icon_ink(&rt, "tv-search");
            for _ in 0..12 {
                rt.frame(0.1);
            }
            assert_eq!(first.len(), 1);
            assert_eq!(first, icon_ink(&rt, "tv-search"), "mouse: {mouse:?}");
        }
    }

    #[test]
    fn signing_out_asks_first() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "shell-profile-item-inbox");
        for _ in 0..8 {
            press(&mut rt, Key::Down);
        }
        assert_eq!(focus(&rt), "shell-profile-item-sign-out");
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "shell-sign-out-item-stay");
        assert_eq!(rt.state.session, Session::SignedIn);
        press(&mut rt, Key::Enter);
        assert_eq!(focus(&rt), "header-avatar");
        assert_eq!(rt.state.session, Session::SignedIn);
    }

    /// Up from any tile of the first shelf leads to Play and brings the hero back.
    #[test]
    fn the_first_shelf_leads_back_to_play() {
        let mut rt = window(Route::Home);
        let title = place(&rt, "home-hero-title");
        for _ in 0..2 {
            press(&mut rt, Key::Down);
        }
        press(&mut rt, Key::Up);
        for _ in 0..4 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "home-shelf-0-4");
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "home-hero-play");
        for _ in 0..10 {
            rt.frame(0.1);
        }
        assert_eq!(place(&rt, "home-hero-title"), title);
    }

    #[test]
    fn an_empty_home_has_somewhere_to_go() {
        let mut rt = television(State {
            route: Route::Home,
            session: Session::SignedIn,
            ..State::default()
        });
        assert_eq!(focus(&rt), "home-empty-profiles");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "home-empty-server");
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Left);
        assert_eq!(focus(&rt), "tv-search");
    }

    /// The shelf under the remote sits in the middle of the page and shows the tile before the
    /// one in use.
    #[test]
    fn a_shelf_follows_the_remote() {
        let mut rt = window(Route::Home);
        for _ in 0..3 {
            press(&mut rt, Key::Down);
        }
        for _ in 0..4 {
            press(&mut rt, Key::Right);
        }
        for _ in 0..10 {
            rt.frame(0.1);
        }
        let key = focus(&rt);
        assert!(key.ends_with("-4"), "{key}");
        let shelf = key.trim_end_matches("-4");
        let [_, y, _, h] = place(&rt, shelf);
        assert!((y + h / 2. - 288.).abs() < 40., "{y} {h}");
        let before = place(&rt, &format!("{shelf}-3"));
        assert!((112. ..126.).contains(&before[0]), "{before:?}");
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
            s.screens.watch.chrome.visible = false;
        });
        rt.frame(0.1);
        // The picture is alone, and Enter pauses it and brings the controls.
        press(&mut rt, Key::Enter);
        assert!(rt.state.screens.watch.paused);
        assert_eq!(focus(&rt), "play");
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
        // With the controls gone the arrows skip, and Down brings them back.
        press(&mut rt, Key::Escape);
        assert!(rt.elements().iter().all(|e| !e.focused || e.exiting));
        press(&mut rt, Key::Right);
        // Skips in quick succession are one seek, sent once the last has settled.
        rt.frame(0.2);
        assert!(rt.state.screens.watch.position > position);
        assert!(rt.elements().iter().all(|e| !e.focused || e.exiting));
        press(&mut rt, Key::Down);
        assert_eq!(focus(&rt), "play");
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "back10");
        press(&mut rt, crate::app::keys::PAD_SUBTITLES);
        assert_eq!(focus(&rt), "track-off");
        // The sheet, then the controls, then the player.
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "subtitles");
        press(&mut rt, Key::Escape);
        assert!(matches!(rt.state.route, Route::Player(_)));
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
    }

    /// A page on its way has nothing to press. That must not open the sidebar, whose first line
    /// a second press would reach.
    #[test]
    fn a_page_on_its_way_keeps_the_sidebar_closed() {
        // Accepts and never answers.
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let mut s = State {
            route: Route::Home,
            catalog: catalogue(),
            session: Session::SignedIn,
            ..State::default()
        };
        s.client = Some(crate::backend::client(&url, "test".into()).unwrap());
        crate::app::online::pretend_loaded(&mut s);
        let mut rt = television(s);
        press(&mut rt, Key::Down);
        let from = focus(&rt);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        press(&mut rt, Key::Enter);
        assert!(!rt.state.tv.rail && rt.state.menus.menu.is_none());
        // Back calls it off, and Left still leads to the sidebar.
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), from);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Left);
        assert!(rt.state.tv.rail);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.route, Route::Home);
        press(&mut rt, Key::Enter);
        rt.update(|s, _| crate::app::online::pretend_loaded(s));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert_eq!(focus(&rt), "detail-play");
    }

    #[test]
    fn the_sidebar_stays_open_behind_the_profile() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        press(&mut rt, Key::Enter);
        assert!(rt.state.menus.is("shell-profile") && sidebar::is_open(&rt.state));
        // Back returns to the profile, and the next one to the page.
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "header-avatar");
        assert!(sidebar::is_open(&rt.state));
        press(&mut rt, Key::Escape);
        assert!(!sidebar::is_open(&rt.state));
    }

    #[test]
    fn every_back_key_closes_the_sidebar() {
        for key in [Key::Escape, Key::BrowserBack] {
            let mut rt = window(Route::Home);
            rt.update(|s, _| s.go(Route::Detail("item-0".into())));
            for _ in 0..4 {
                rt.frame(0.1);
            }
            press(&mut rt, Key::Function(2));
            assert!(rt.state.tv.rail);
            press(&mut rt, key);
            assert_eq!(rt.state.route, Route::Detail("item-0".into()));
            assert_eq!(focus(&rt), "detail-play");
        }
    }

    /// A server whose answers wait for the lock, and then say that it is broken.
    fn broken() -> (
        lumen_silo::test_server::Server,
        std::sync::Arc<std::sync::Mutex<()>>,
    ) {
        let gate = std::sync::Arc::new(std::sync::Mutex::new(()));
        let held = gate.clone();
        let server = lumen_silo::test_server::Server::new(move |_, _, _| {
            drop(held.lock().unwrap());
            (500, Vec::new())
        });
        (server, gate)
    }

    fn at_home(server: &lumen_silo::test_server::Server) -> Runtime<State> {
        let mut s = State {
            route: Route::Home,
            catalog: catalogue(),
            session: Session::SignedIn,
            ..State::default()
        };
        s.client = Some(crate::backend::client(&server.url(), "test".into()).unwrap());
        crate::app::online::pretend_loaded(&mut s);
        television(s)
    }

    fn failed(rt: &mut Runtime<State>) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while rt.find("page-retry").is_none() {
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(5));
            rt.frame(0.02);
        }
        rt.frame(0.1);
    }

    /// Somebody who already looks for another page is not pulled out of the sidebar.
    #[test]
    fn a_page_that_fails_leaves_the_remote_in_the_sidebar() {
        let (server, gate) = broken();
        let mut rt = at_home(&server);
        let held = gate.lock().unwrap();
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Library(_)));
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Down);
        let on = focus(&rt);
        assert!(rt.state.tv.rail && rt.state.tv.choosing);
        drop(held);
        failed(&mut rt);
        assert_eq!(focus(&rt), on);
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "page-retry");
        // Nobody was choosing anything the second time.
        press(&mut rt, Key::Enter);
        failed(&mut rt);
        assert_eq!(focus(&rt), "page-retry");
    }

    /// Opening the sidebar while a page is still loading keeps the remote there even before any
    /// arrow is pressed, and opening the profile sheet keeps it inside the sheet.
    #[test]
    fn opening_the_sidebar_or_profile_sheet_keeps_the_remote_when_a_page_fails() {
        let (server, gate) = broken();
        let mut rt = at_home(&server);
        let held = gate.lock().unwrap();
        rt.update(|s, _| s.go(Route::Library("films".into())));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        press(&mut rt, Key::Function(2));
        let on = focus(&rt);
        assert!(rt.state.tv.rail && rt.state.tv.choosing);
        drop(held);
        failed(&mut rt);
        assert_eq!(focus(&rt), on);

        // Retry, then open the profile sheet before the error comes back.
        press(&mut rt, Key::Right);
        assert_eq!(focus(&rt), "page-retry");
        let held = gate.lock().unwrap();
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Function(2));
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        press(&mut rt, Key::Enter);
        assert!(rt.state.menus.is("shell-profile"));
        let sheet_focus = focus(&rt);
        drop(held);
        failed(&mut rt);
        assert_eq!(focus(&rt), sheet_focus);
        // Closing the sheet returns to the sidebar without giving the page the remote.
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "header-avatar");
        assert!(rt.state.tv.rail && rt.state.tv.choosing);
    }

    /// A page that finishes loading while the user opened the sidebar or profile sheet stays behind.
    #[test]
    fn opening_the_sidebar_or_profile_sheet_keeps_the_remote_when_a_page_arrives() {
        let (server, gate) = broken();
        let mut rt = at_home(&server);
        let _held = gate.lock().unwrap();
        rt.update(|s, _| s.go(Route::Library("films".into())));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        press(&mut rt, Key::Function(2));
        let on = focus(&rt);
        rt.update(|s, _| crate::app::online::pretend_loaded(s));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert_eq!(focus(&rt), on);

        // Picking Watchlist from the profile sheet hands focus to the new page once it loads.
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        assert_eq!(focus(&rt), "header-avatar");
        press(&mut rt, Key::Enter);
        assert!(rt.state.menus.is("shell-profile"));
        press(&mut rt, Key::Down);
        assert!(focus(&rt).ends_with("-watchlist"));
        press(&mut rt, Key::Enter);
        assert_eq!(
            rt.state.route,
            Route::Library(crate::backend::WATCHLIST.into())
        );
        rt.update(|s, _| crate::app::online::pretend_loaded(s));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert!(!rt.state.tv.rail);
        assert!(!rt.state.tv.choosing);
    }

    /// Home already knows some films of a library that is still on its way.
    #[test]
    fn left_leads_to_the_sidebar_while_a_library_loads() {
        let (server, gate) = broken();
        let mut rt = at_home(&server);
        let _held = gate.lock().unwrap();
        rt.update(|s, _| s.go(Route::Library("films".into())));
        for _ in 0..4 {
            rt.frame(0.1);
        }
        assert_eq!(focus(&rt), "");
        press(&mut rt, Key::Left);
        assert!(rt.state.tv.rail);
    }

    /// A film that is over leaves Home's row of started ones.
    #[test]
    fn back_to_a_row_that_became_shorter_finds_its_last_card() {
        let mut rt = window(Route::Home);
        press(&mut rt, Key::Down);
        for _ in 0..9 {
            press(&mut rt, Key::Right);
        }
        assert_eq!(focus(&rt), "home-shelf-0-9");
        press(&mut rt, Key::Enter);
        assert!(matches!(rt.state.route, Route::Detail(_)));
        rt.update(|s, _| {
            let old = &s.catalog;
            let mut sections = old.sections().to_vec();
            sections[0].item_ids.truncate(8);
            s.catalog = crate::model::Catalog::new(
                old.libraries().to_vec(),
                old.items().to_vec(),
                sections,
                old.profiles().to_vec(),
            );
        });
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt), "home-shelf-0-7");
    }
}
