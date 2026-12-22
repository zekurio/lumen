//! What the app knows: the appearance, the server, who is signed in, what the server holds and
//! which page is open.

pub mod connection;
mod jobs;
pub mod menu;
pub mod online;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use rune::{Color, KeyEvent, TextEdit, Tx};

use crate::i18n::tr;
use crate::model::{self, Catalog};
use crate::mpv;
use crate::theme::file::{self as themefile, Loaded, Problem, Watch};
use crate::theme::{self, Mode, Theme, ThemeDef};
use crate::ui::kit::overlay;
use crate::ui::screens::Screens;

/// The least tint a page carries while it borrows its hue from artwork, so the borrowed
/// colour shows even in a theme with no tint of its own.
const ARTWORK_TINT: f32 = 0.018;

/// The server Lumen talks to, as far as the window needs to know it.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    /// The address the user gave, such as `https://media.example.org`.
    pub url: String,
    /// `server_name` from `GET /api/v2/theme/branding`.
    pub name: String,
    /// `login_subtitle` from the same call.
    pub login_subtitle: String,
    /// `accent_color` from the same call. The "Server" theme follows it.
    pub accent: Option<Color>,
}

impl Server {
    /// The address without its scheme, as the window shows it: `media.example.org`.
    pub fn host(&self) -> &str {
        let rest = self
            .url
            .split_once("://")
            .map_or(self.url.as_str(), |(_, rest)| rest);
        rest.trim_end_matches('/')
    }
}

/// A device pairing in progress, from `POST /api/v2/auth/device/start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    /// Eight digits. The window shows them four and four.
    pub user_code: String,
    /// Where the user enters the code, as the server returned it.
    pub verification_uri: String,
}

/// Who is signed in. The profile itself is `catalog.profile()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Session {
    #[default]
    SignedOut,
    Pairing(Pairing),
    SignedIn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPane {
    #[default]
    Appearance,
    Playback,
    Subtitles,
    Audio,
    Profiles,
    Server,
    Shortcuts,
    About,
}

/// The page the window shows. Ids are Silo's.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Route {
    /// No server yet.
    #[default]
    Start,
    SignIn,
    Home,
    /// One library, by id.
    Library(model::Id),
    /// One film, series, book or album, by id.
    Detail(model::Id),
    Person(model::Id),
    /// Playing one item, by id.
    Player(model::Id),
    Settings(SettingsPane),
}

/// A theme and the original family to reset to after editing its colours.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeChoice {
    pub theme: ThemeDef,
    pub base: Option<String>,
}

impl ThemeChoice {
    pub fn new(theme: ThemeDef) -> Self {
        Self { theme, base: None }
    }

    pub fn card(&self) -> &str {
        self.base.as_deref().unwrap_or(&self.theme.name)
    }
}

/// The Appearance settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub mode: Mode,
    /// Both modes share one editable copy until the user pairs different cards.
    pub primary: ThemeChoice,
    pub light_override: Option<ThemeChoice>,
    /// Preferred light and dark variants, by name so files can be reordered.
    pub variants: [String; 2],
    /// Detail pages borrow a colour from the poster.
    pub tint_with_artwork: bool,
    /// Fine noise over dark scrims. It hides banding in gradients.
    pub grain: bool,
}

impl Appearance {
    pub fn choice(&self, dark: bool) -> &ThemeChoice {
        match &self.light_override {
            Some(light) if !dark => light,
            _ => &self.primary,
        }
    }

    pub fn choice_mut(&mut self, dark: bool) -> &mut ThemeChoice {
        match &mut self.light_override {
            Some(light) if !dark => light,
            _ => &mut self.primary,
        }
    }

    pub fn index(&self, dark: bool) -> usize {
        self.choice(dark)
            .theme
            .index(dark, &self.variants[dark as usize])
    }

    pub fn variant(&self, dark: bool) -> &theme::Variant {
        &self.choice(dark).theme.variants[self.index(dark)]
    }

    /// A circle assigns just its own mode. Keep the other mode's edits intact.
    pub fn select_variant(&mut self, choice: ThemeChoice, index: usize) {
        let v = &choice.theme.variants[index];
        let dark = v.dark();
        self.variants[dark as usize] = v.name.clone();
        if self.choice(dark).card() == choice.card() {
            return;
        }
        if self.choice(!dark).card() == choice.card() {
            self.primary = choice;
            self.light_override = None;
        } else if dark {
            self.light_override = Some(self.choice(false).clone());
            self.primary = choice;
        } else {
            self.light_override = Some(choice);
        }
    }

    /// Clicking the card applies its family to both modes.
    pub fn select_theme(&mut self, choice: ThemeChoice) {
        for dark in [false, true] {
            if self.choice(dark).card() != choice.card() {
                self.variants[dark as usize].clear();
            }
        }
        self.primary = choice;
        self.light_override = None;
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            mode: Mode::System,
            primary: ThemeChoice::new(theme::presets().remove(0)),
            light_override: None,
            variants: Default::default(),
            tint_with_artwork: false,
            grain: true,
        }
    }
}

/// State for the debug galleries. A gallery keeps what its samples need here, a flag for a
/// switch or the text of a field, under a key of its own.
#[cfg(any(debug_assertions, test))]
#[derive(Default)]
pub struct Scratch(std::collections::HashMap<&'static str, Box<dyn std::any::Any>>);

#[cfg(any(debug_assertions, test))]
impl Scratch {
    pub fn set<T: 'static>(&mut self, key: &'static str, value: T) {
        self.0.insert(key, Box::new(value));
    }

    pub fn get<T: 'static>(&self, key: &'static str) -> Option<&T> {
        self.0.get(key)?.downcast_ref()
    }

    pub fn get_mut<T: 'static>(&mut self, key: &'static str) -> Option<&mut T> {
        self.0.get_mut(key)?.downcast_mut()
    }

    /// The value under `key`, or `default` when nothing of that type is there.
    pub fn or<T: Clone + 'static>(&self, key: &'static str, default: T) -> T {
        self.get(key).cloned().unwrap_or(default)
    }
}

/// A full-window view a debug scene shows in place of the routed page.
#[cfg(any(debug_assertions, test))]
pub type DebugView = fn(&State, &Theme, &mut rune::Cx<State>) -> rune::El;

/// A named state for headless renders: it changes a fresh `State`.
#[cfg(any(debug_assertions, test))]
pub type Scene = (&'static str, fn(&mut State));

#[derive(Clone, PartialEq)]
struct ThemeCache {
    dark: bool,
    server: Option<Color>,
    artwork_hue: Option<u32>,
    def: theme::Variant,
    resolved: Theme,
}

thread_local! {
    static THEME_CACHE: RefCell<Option<ThemeCache>> = const { RefCell::new(None) };
}

pub struct State {
    /// The loaded libmpv and its FFmpeg, or why the player core did not start.
    pub engine: Result<String, String>,
    pub appearance: Appearance,
    pub system_dark: Cell<bool>,
    /// Every theme the user can pick: the presets, then the files in `~/.config/lumen/themes`.
    pub themes: Vec<ThemeDef>,
    /// Theme files that could not be read, for Settings to show.
    pub theme_problems: Vec<Problem>,
    /// Looks at the themes folder once a second.
    pub themes_watch: Option<Watch>,
    /// Where the Appearance settings are saved, what was saved last, and when.
    pub saved_appearance: Option<(PathBuf, Appearance, f64)>,
    pub connection: connection::Connection,
    pub jobs: jobs::Jobs,
    pub online: online::Online,
    pub client: Option<crate::backend::Client>,
    pub artwork: Option<crate::backend::Artwork>,
    pub player: Option<crate::player::Player>,
    pub stopping: Vec<crate::player::Player>,
    pub server: Option<Server>,
    pub session: Session,
    /// What the server holds, for the active profile. Empty until a server fills it.
    pub catalog: Catalog,
    /// True when the catalogue is sample data, not a server's. Used only by debug scenes and tests.
    #[cfg(any(debug_assertions, test))]
    pub demo: bool,
    pub route: Route,
    /// The pages `back` returns to, oldest first.
    pub history: Vec<Route>,
    /// Which menu is open and what it highlights. One menu at a time, window-wide.
    pub menus: overlay::Open,
    /// Short messages at the bottom of the window.
    pub toasts: overlay::Toasts,
    /// The text in the header's search field.
    pub search: TextEdit,
    /// What the header keeps between frames.
    pub shell: crate::ui::shell::Shell,
    /// What each page keeps between frames.
    pub screens: Screens,
    /// Last full-screen state reported by Rune, shared with the native View menu.
    pub fullscreen: Cell<bool>,
    /// Native application menu bar handle and last published snapshot.
    pub menu: menu::NativeMenu,
    #[cfg(any(debug_assertions, test))]
    pub debug_view: Option<DebugView>,
    #[cfg(any(debug_assertions, test))]
    pub scratch: Scratch,
}

/// Send-safe startup payload built off the main thread by `App::init_send` while
/// Rune brings up the native event loop and window.
pub struct Boot {
    engine: Result<String, String>,
    connection: connection::Connection,
    loaded_themes: Option<(PathBuf, Loaded)>,
    appearance_path: Option<PathBuf>,
    appearance: Option<Appearance>,
    headless: bool,
}

impl Boot {
    pub fn prewarm() -> Self {
        let headless = rune::is_headless();
        let engine = mpv::versions();
        if headless {
            return Self {
                engine,
                connection: connection::Connection::default(),
                loaded_themes: None,
                appearance_path: None,
                appearance: None,
                headless: true,
            };
        }
        themefile::import_preferences();
        let connection = connection::Connection::load();
        crate::i18n::set(&connection.language);
        let loaded_themes = themefile::themes_dir().map(|dir| {
            let loaded = themefile::load_dir(&dir);
            (dir, loaded)
        });
        let mut all_themes = theme::presets();
        if let Some((_, loaded)) = &loaded_themes {
            all_themes.extend(loaded.themes.clone());
        }
        let appearance_path = themefile::appearance_path();
        let appearance = appearance_path
            .as_deref()
            .and_then(|path| themefile::load_appearance(path, &all_themes));
        Self {
            engine,
            connection,
            loaded_themes,
            appearance_path,
            appearance,
            headless: false,
        }
    }

    pub fn into_state(self) -> State {
        let mut state = State::with_engine(self.engine);
        if self.headless {
            return state;
        }
        state.connection = self.connection;
        if let Some((dir, loaded)) = self.loaded_themes {
            state.set_theme_files(loaded);
            state.themes_watch = Some(Watch::new(dir));
        }
        if let Some(path) = self.appearance_path {
            if let Some(appearance) = self.appearance {
                state.appearance = appearance;
            }
            state.saved_appearance = Some((path, state.appearance.clone(), 0.0));
        }
        #[cfg(any(debug_assertions, test))]
        state.apply_env();
        state
    }
}

impl Default for State {
    /// A fresh state that reads nothing from disk. Tests and headless renders start here.
    fn default() -> Self {
        Self::with_engine(mpv::versions())
    }
}

impl State {
    fn with_engine(engine: Result<String, String>) -> Self {
        let state = State {
            engine,
            appearance: Appearance::default(),
            system_dark: Cell::new(true),
            themes: theme::presets(),
            theme_problems: Vec::new(),
            themes_watch: None,
            saved_appearance: None,
            connection: connection::Connection::default(),
            jobs: jobs::Jobs::default(),
            online: online::Online::default(),
            client: None,
            artwork: None,
            player: None,
            stopping: Vec::new(),
            server: None,
            session: Session::SignedOut,
            catalog: Catalog::new(Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            #[cfg(any(debug_assertions, test))]
            demo: false,
            route: Route::Start,
            history: Vec::new(),
            menus: overlay::Open::default(),
            toasts: overlay::Toasts::default(),
            search: TextEdit::default(),
            shell: crate::ui::shell::Shell::default(),
            screens: Screens::default(),
            fullscreen: Cell::new(false),
            menu: menu::NativeMenu::default(),
            #[cfg(any(debug_assertions, test))]
            debug_view: None,
            #[cfg(any(debug_assertions, test))]
            scratch: Scratch::default(),
        };
        #[cfg(any(debug_assertions, test))]
        let state = {
            let mut state = state;
            state.apply_env();
            state
        };
        state
    }

    /// The state as the user left it: their theme files and their saved Appearance settings.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn from_disk() -> State {
        Boot::prewarm().into_state()
    }

    /// Takes a fresh read of the themes folder. When the file of the theme in use changed, the
    /// window follows it.
    pub fn set_theme_files(&mut self, loaded: Loaded) {
        let mut themes = theme::presets();
        themes.extend(loaded.themes);
        for choice in
            std::iter::once(&mut self.appearance.primary).chain(&mut self.appearance.light_override)
        {
            let matches = |def: &&ThemeDef| def.name.eq_ignore_ascii_case(&choice.theme.name);
            if let Some(after) = themes.iter().find(matches)
                && self.themes.iter().find(matches) != Some(after)
            {
                choice.theme = after.clone();
            }
        }
        self.themes = themes;
        self.theme_problems = loaded.problems;
    }

    pub fn active_choice(&self) -> &ThemeChoice {
        self.appearance
            .choice(self.appearance.mode.dark(self.system_dark.get()))
    }

    /// The colours for this frame. A detail page borrows its greys' hue from the poster when
    /// the user switched that on.
    pub fn theme(&self, system_dark: bool) -> Theme {
        let server = self.server.as_ref().and_then(|server| server.accent);
        let dark = self.appearance.mode.dark(system_dark);
        let variant = self.appearance.variant(dark);
        let hue = self.artwork_hue();
        let hue_bits = hue.map(f32::to_bits);
        if let Some(resolved) = THEME_CACHE.with(|cell| {
            cell.borrow().as_ref().and_then(|cached| {
                (cached.dark == dark
                    && cached.server == server
                    && cached.artwork_hue == hue_bits
                    && cached.def == *variant)
                    .then_some(cached.resolved)
            })
        }) {
            return resolved;
        }
        let resolved = match hue {
            Some(hue) => {
                let mut def = variant.clone();
                def.seeds.hue = theme::NeutralHue::Degrees(hue);
                def.seeds.tint = def.seeds.tint.max(ARTWORK_TINT);
                theme::resolve(&def, dark, server)
            }
            None => theme::resolve(variant, dark, server),
        };
        THEME_CACHE.with(|cell| {
            *cell.borrow_mut() = Some(ThemeCache {
                dark,
                server,
                artwork_hue: hue_bits,
                def: variant.clone(),
                resolved,
            });
        });
        resolved
    }

    /// The hue of the open detail page's poster, when pages are tinted with their artwork.
    /// An episode or a season takes its series' poster.
    fn artwork_hue(&self) -> Option<f32> {
        if !self.appearance.tint_with_artwork {
            return None;
        }
        let Route::Detail(id) = &self.route else {
            return None;
        };
        let item = self.catalog.item(id)?;
        let subject = self.catalog.series_of(item).unwrap_or(item);
        subject.poster.hue()
    }

    /// Switches to the theme with this name. False when there is none.
    pub fn use_theme(&mut self, name: &str) -> bool {
        let found = |name: &str| {
            self.themes
                .iter()
                .find(|def| def.name.eq_ignore_ascii_case(name))
        };
        let (def, choice) = if let Some(def) = found(name) {
            (def, None)
        } else if let Some((family, variant)) = theme::legacy_variant(name)
            && let Some(def) = found(family)
        {
            (def, def.variants.iter().position(|v| v.name == variant))
        } else {
            return false;
        };
        self.appearance.select_theme(ThemeChoice::new(def.clone()));
        if let Some(i) = choice {
            let v = &def.variants[i];
            self.appearance.variants[v.dark() as usize] = v.name.clone();
        }
        true
    }

    /// Opens a page and remembers the one it replaces. Closes any open menu.
    pub fn go(&mut self, route: Route) {
        self.menus.close();
        if route != self.route {
            self.history.push(std::mem::replace(&mut self.route, route));
            // A page opens at its top, under a clear header.
            self.shell.scrolled = false;
        }
    }

    /// Returns to the page before this one. False when there is none.
    pub fn back(&mut self) -> bool {
        self.menus.close();
        match self.history.pop() {
            Some(route) => {
                self.route = route;
                self.shell.scrolled = false;
                true
            }
            None => false,
        }
    }

    /// Direct links can open a title without a previous page.
    pub fn back_or_home(&mut self) {
        if !self.back() {
            self.route = Route::Home;
            self.shell.scrolled = false;
        }
    }

    /// True when the state holds fixture data for a debug scene or test. Always false in release builds.
    #[cfg(any(debug_assertions, test))]
    pub fn is_demo(&self) -> bool {
        self.demo
    }

    /// True when the state holds fixture data for a debug scene or test. Always false in release builds.
    #[cfg(not(any(debug_assertions, test)))]
    #[inline(always)]
    pub const fn is_demo(&self) -> bool {
        false
    }

    /// A server that exists only on screen, for the debug galleries. The accent is the test
    /// server's.
    #[cfg(any(debug_assertions, test))]
    pub fn with_demo_server(mut self) -> Self {
        self.server = State::demo_server();
        self
    }

    /// Fills the window with sample data: a server, a signed-in profile and the fixture
    /// catalogue, opened on Home. Debug scenes and tests use it. Nothing here comes from a real server.
    #[cfg(any(debug_assertions, test))]
    pub fn enter_demo(&mut self) {
        self.jobs.reset();
        self.online = online::Online::default();
        self.client = None;
        self.artwork = None;
        self.server = State::demo_server();
        self.session = Session::SignedIn;
        self.catalog = model::fixtures::catalog();
        self.demo = true;
        self.menus.close();
        self.history.clear();
        self.route = Route::Home;
    }

    /// Discard profile-specific data and in-flight completions as one operation.
    pub fn clear_profile(&mut self) {
        self.jobs.reset();
        self.online = online::Online::default();
        self.artwork = None;
        self.catalog = Catalog::new(Vec::new(), Vec::new(), Vec::new(), Vec::new());
        self.menus.close();
        self.history.clear();
        self.shell = Default::default();
        self.toasts = Default::default();
        self.search.clear();
        self.screens.detail = Default::default();
        self.screens.library = Default::default();
        self.screens.home = Default::default();
        self.screens.watch = Default::default();
        self.session = Session::SignedOut;
    }

    /// Keep discovery results, but never retain the previous profile or PIN.
    pub fn sign_out(&mut self) {
        crate::ui::screens::signin::cancel_code(self);
        self.clear_profile();
        self.screens.signin.clear_account();
        if let Some(client) = self.client.take() {
            self.client = Some(client.public());
            if client.signed_in() {
                if self.connection.persistent() {
                    self.connection.set_server(Some(client.base().into()), true);
                }
                self.jobs.run(
                    move || client.logout(),
                    |s, result, tx| {
                        if result.is_err() {
                            s.toasts.push(
                                overlay::Toast::error(tr(
                                    "Signed out here. Silo could not confirm sign-out.",
                                )),
                                tx,
                            );
                        }
                    },
                );
            }
        }
        self.route = Route::SignIn;
    }

    /// Forgets the server and returns to the start screen.
    pub fn leave_server(&mut self) {
        self.sign_out();
        if !self.is_demo() && self.connection.server.is_some() {
            self.connection.set_server(None, true);
        }
        self.screens.signin = Default::default();
        self.server = None;
        self.client = None;
        #[cfg(any(debug_assertions, test))]
        {
            self.demo = false;
        }
        self.route = Route::Start;
    }

    #[cfg(any(debug_assertions, test))]
    fn demo_server() -> Option<Server> {
        Some(Server {
            url: "https://media.example.org".into(),
            name: "Silo".into(),
            login_subtitle: "Sign in with an existing account.".into(),
            accent: rune::hex("#ef4444"),
        })
    }

    /// A fresh state in the demo. Scenes and tests start from it.
    #[cfg(any(debug_assertions, test))]
    pub fn demo() -> State {
        let mut state = State::default();
        state.enter_demo();
        state
    }

    /// Debug builds read `LUMEN_THEME` (a theme name) and `LUMEN_MODE` (`dark`, `light` or
    /// `system`) and `LUMEN_LANG` (`de`), so a headless render can show any scene in any theme
    /// and language.
    #[cfg(any(debug_assertions, test))]
    fn apply_env(&mut self) {
        if let Ok(name) = std::env::var("LUMEN_THEME") {
            self.use_theme(&name);
        }
        if let Ok(code) = std::env::var("LUMEN_LANG") {
            crate::i18n::set(&code);
        }
        match std::env::var("LUMEN_MODE").as_deref() {
            Ok("dark") => self.appearance.mode = Mode::Dark,
            Ok("light") => self.appearance.mode = Mode::Light,
            Ok("system") => self.appearance.mode = Mode::System,
            _ => {}
        }
    }
}

/// Only the interactive window can restore credentials. A Rune test or scene
/// always begins without access to the user's account.
pub fn setup(s: &mut State, wake: rune::Waker) {
    if let Some(watch) = &mut s.themes_watch {
        watch.start_background(wake.clone());
    }
    s.jobs.wake = Some(wake);
    if s.is_demo() || rune::is_headless() {
        return;
    }
    let server = rune::extra_args()
        .windows(2)
        .find(|pair| pair[0] == "--server")
        .map(|pair| pair[1].clone())
        .or_else(|| s.connection.server.clone());
    if let Some(server) = server {
        s.route = Route::SignIn;
        s.screens.signin.address = TextEdit::new(&server);
        crate::ui::screens::signin::connect(s, server);
    }
    s.menu.sync(s, s.fullscreen.get());
}

/// Runs between frames. Picks up theme files that changed, saves the Appearance settings at
/// most once a second, retires toasts and gives the open page its turn.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let waiting = online::page_state(s).is_some();
    let mut changed = jobs::poll(s, tx);
    if waiting && online::page_state(s).is_none() {
        // Rune cuts to whatever a server brings. A page that arrives fades like any other.
        tx.animated();
    }
    if s.appearance.tint_with_artwork && matches!(s.route, Route::Detail(_)) {
        changed |= s.artwork.as_ref().is_some_and(|a| a.tint_changed());
    }
    let loaded = s.themes_watch.as_mut().and_then(|watch| watch.poll(now));
    if let Some(loaded) = loaded {
        s.set_theme_files(loaded);
        changed = true;
    }
    if let Some(watch) = &s.themes_watch
        && !watch.is_background()
    {
        tx.wake_at(watch.due());
    }
    if let Some((path, saved, at)) = s.saved_appearance.as_mut()
        && *saved != s.appearance
    {
        if now - *at >= 1.0 {
            if let Err(error) = themefile::save_appearance(path, &s.appearance) {
                eprintln!("lumen: could not save {}: {error}", path.display());
            }
            *saved = s.appearance.clone();
            *at = now;
        } else {
            tx.wake_at(*at + 1.0);
        }
    }
    changed |= online::poll(s, now, tx);
    changed |= s.toasts.poll(now, tx);
    changed |= crate::ui::screens::poll(s, now, tx);
    changed |= crate::ui::shell::poll(s, now, tx);
    changed
}

/// Keys no focused control took. The open page gets them first, then the shell.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    crate::ui::screens::on_key(s, key, tx) || crate::ui::shell::on_key(s, key, tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures;

    #[test]
    fn a_detail_page_borrows_its_hue_from_the_poster_when_asked() {
        let mut s = State::demo();
        let plain = s.theme(true);
        s.route = Route::Detail(fixtures::TIDEWATER.into());
        assert_eq!(s.theme(true).bg.hex(), plain.bg.hex(), "off by default");

        s.appearance.tint_with_artwork = true;
        let tinted = s.theme(true);
        assert_ne!(tinted.bg.hex(), plain.bg.hex());
        assert_eq!(tinted.accent.hex(), plain.accent.hex(), "the accent stays");

        // An episode takes its series' poster, and other pages keep the theme's own greys.
        s.route = Route::Detail(fixtures::BREAKWATER.into());
        assert_eq!(s.theme(true).bg.hex(), tinted.bg.hex());
        s.route = Route::Home;
        assert_eq!(s.theme(true).bg.hex(), plain.bg.hex());
    }

    #[test]
    fn signing_out_keeps_the_server_and_leaving_forgets_it() {
        let mut s = State::demo();
        s.sign_out();
        assert_eq!(s.route, Route::SignIn);
        assert_eq!(s.session, Session::SignedOut);
        assert!(s.server.is_some());
        s.leave_server();
        assert_eq!(s.route, Route::Start);
        assert!(s.server.is_none());
        assert!(!s.demo);
        assert!(s.catalog.libraries().is_empty());
    }
}
