//! What the app knows: the appearance, the server, who is signed in, what the server holds and
//! which page is open.

pub mod connection;
pub mod controller;
pub mod curation;
mod jobs;
pub mod keys;
pub mod menu;
pub mod online;
pub mod requests;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use rune::{Color, KeyEvent, TextEdit, Tx};

use crate::backend::KeyringMessage;
use crate::i18n::tr;
use crate::model::{self, Catalog};
use crate::mpv;
#[cfg(any(debug_assertions, test))]
use crate::theme::Mode;
use crate::theme::file::{self as themefile, Loaded, Problem, Watch};
use crate::theme::{self, Theme, ThemeDef};
pub use crate::theme::{Appearance, ThemeChoice};
use crate::ui::kit::overlay;
use crate::ui::screens::Screens;
pub use lumen_silo::Pairing;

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
    /// Search on a page of its own, for a television. The desktop searches from the header.
    Search,
    /// The notifications on a page of their own, for a television.
    Inbox,
    /// Films and series the server could get.
    Requests,
    /// Everything this account has asked for.
    MyRequests,
    /// All the titles of one row, studio, network or genre.
    RequestList(requests::List),
    /// One film or series by its TMDB id, in the library or not.
    Request(requests::Media, i64),
}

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
    /// Every theme the user can pick: the presets, then the files in the themes folder.
    pub themes: Vec<ThemeDef>,
    /// Theme files that could not be read, for Settings to show.
    pub theme_problems: Vec<Problem>,
    /// Notices theme files that change while Lumen runs.
    pub themes_watch: Option<Watch>,
    /// Where the Appearance settings are saved, what was saved last, and when.
    pub saved_appearance: Option<(PathBuf, Appearance, f64)>,
    pub connection: connection::Connection,
    pub tv: crate::ui::tv::Television,
    pub jobs: jobs::Jobs,
    pub online: online::Online,
    pub requests: requests::Requests,
    pub client: Option<crate::backend::Client>,
    pub artwork: Option<crate::backend::Artwork>,
    /// Players can outlive the profile mailbox while finishing their last report.
    pub profile_generation: u64,
    pub player: Option<crate::player::Player>,
    pub stopping: Vec<crate::player::Player>,
    pub server: Option<Server>,
    pub session: Session,
    /// What the server holds, for the active profile. Empty until a server fills it.
    pub catalog: Catalog,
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
}

/// Send-safe startup payload built off the main thread by `App::init_send` while
/// Rune brings up the native event loop and window.
pub struct Boot {
    engine: Result<String, String>,
    connection: connection::Connection,
    branding: crate::artwork::Branding,
    loaded_themes: Option<(Watch, Loaded)>,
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
                branding: Default::default(),
                loaded_themes: None,
                appearance_path: None,
                appearance: None,
                headless: true,
            };
        }
        crate::config::import_preferences();
        let connection = connection::Connection::load();
        let branding = connection
            .server
            .as_deref()
            .and_then(crate::artwork::Branding::cached)
            .unwrap_or_default();
        crate::i18n::set(&connection.language);
        let loaded_themes = themefile::themes_dir().map(Watch::open);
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
            branding,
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
        state.screens.signin.branding = self.branding;
        if let Some((watch, loaded)) = self.loaded_themes {
            state.set_theme_files(loaded);
            state.themes_watch = Some(watch);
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
            tv: Default::default(),
            jobs: jobs::Jobs::default(),
            online: online::Online::default(),
            requests: requests::Requests::default(),
            client: None,
            artwork: None,
            profile_generation: 0,
            player: None,
            stopping: Vec::new(),
            server: None,
            session: Session::SignedOut,
            catalog: Catalog::new(Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            route: Route::Start,
            history: Vec::new(),
            menus: overlay::Open::default(),
            toasts: overlay::Toasts::default(),
            search: TextEdit::default(),
            shell: crate::ui::shell::Shell::default(),
            screens: Screens::default(),
            fullscreen: Cell::new(false),
            menu: menu::NativeMenu::default(),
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
        let server = self
            .server
            .as_ref()
            .map_or(self.screens.signin.branding.accent, |server| server.accent);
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
        self.poster(&subject.poster).hue()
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
        self.tv.choosing = false;
        self.screens.requests.close();
        if route != self.route {
            requests::opened(self, &route);
            self.history.push(std::mem::replace(&mut self.route, route));
            // A page opens at its top, under a clear header.
            self.shell.scrolled = false;
        }
    }

    /// Opens one of the places a television's sidebar leads to. They are not steps after one
    /// another: from each of them Back leads to Home, which has no row of its own.
    pub fn go_section(&mut self, route: Route) {
        // Settings are a short visit, after which the page that was open is wanted again.
        let visit = matches!(route, Route::Settings(_));
        let home = route == Route::Home;
        self.go(route);
        if !visit {
            self.history.clear();
            if !home {
                self.history.push(Route::Home);
            }
        }
    }

    /// Returns to the page before this one. False when there is none.
    pub fn back(&mut self) -> bool {
        self.menus.close();
        self.tv.choosing = false;
        self.screens.requests.close();
        match self.history.pop() {
            Some(route) => {
                self.requests.returned();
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

    /// Discard profile-specific data and in-flight completions as one operation.
    pub fn clear_profile(&mut self) {
        self.profile_generation = self.profile_generation.wrapping_add(1);
        self.tv.clear_profile();
        self.jobs.reset();
        self.online = online::Online::default();
        self.requests = Default::default();
        self.screens.subtitles = Default::default();
        self.artwork = None;
        self.catalog = Catalog::new(Vec::new(), Vec::new(), Vec::new(), Vec::new());
        self.menus.close();
        self.history.clear();
        self.shell.reset();
        self.toasts = Default::default();
        self.search.clear();
        self.screens.detail = Default::default();
        self.screens.library = Default::default();
        self.screens.home = Default::default();
        self.screens.watch = Default::default();
        self.screens.party = Default::default();
        self.screens.requests = Default::default();
        self.screens.search = Default::default();
        self.screens.inbox = Default::default();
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
                            s.toasts
                                .push(overlay::Toast::error(tr("app.sign_out_unconfirmed")), tx);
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
        if self.connection.server.is_some() {
            self.connection.set_server(None, true);
        }
        self.screens.signin = Default::default();
        self.server = None;
        self.client = None;
        self.route = Route::Start;
    }

    /// Debug builds read `LUMEN_THEME`, `LUMEN_MODE`, and `LUMEN_LANG` for local testing.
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
        let wake = wake.clone();
        watch.start(move || wake());
    }
    s.tv.launch = rune::extra_args().iter().any(|arg| arg == "--tv");
    s.jobs.wake = Some(wake);
    if rune::is_headless() {
        return;
    }
    let server = rune::extra_args()
        .windows(2)
        .find(|pair| pair[0] == "--server")
        .map(|pair| pair[1].clone())
        .or_else(|| s.connection.server.clone());
    if let Some(server) = server {
        crate::ui::screens::signin::reconnect(s, server);
    }
    s.menu.sync(s, s.fullscreen.get());
}

/// Runs between frames. Picks up theme files that changed, saves the Appearance settings at
/// most once a second, retires toasts and gives the open page its turn.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    controller::poll(s, tx);
    s.toasts.television = s.tv_mode();
    let tv_changed = crate::ui::tv::poll(s, tx);
    let mut changed = jobs::poll(s, tx) || tv_changed;
    if !s.screens.signin.busy
        && let Some(client) = &s.client
        && let Some(error) = client.take_keyring_warning()
    {
        // The saved token predates the refresh. Don't try it on the next launch.
        s.connection
            .set_server(Some(client.base().to_owned()), true);
        s.toasts
            .push(overlay::Toast::new(error.toast_message()), tx);
        changed = true;
    }
    if s.appearance.tint_with_artwork && matches!(s.route, Route::Detail(_)) {
        changed |= s.artwork.as_ref().is_some_and(|a| a.tint_changed());
    }
    if let Some(loaded) = s.themes_watch.as_ref().and_then(Watch::take) {
        s.set_theme_files(loaded);
        changed = true;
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
    changed |= crate::ui::screens::party::poll(s, tx);
    changed |= crate::ui::screens::poll(s, now, tx);
    crate::ui::screens::party::sync(s);
    changed |= crate::ui::shell::poll(s, now, tx);
    changed
}

/// Every key before anything that has the focus.
pub fn on_key_capture(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if s.tv_mode() {
        // A mouse that lies still lets go until it moves. Rune would keep what the remote reaches
        // from lighting up while the page moves under the pointer.
        tx.cancel_pointer();
    }
    crate::ui::screens::settings::record(s, key, tx) || crate::ui::tv::keyboard::capture(s, key, tx)
}

/// Keys no focused control took. The open page gets them first, then the shell.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if crate::ui::tv::keyboard::stay(s, key, tx) {
        return true;
    }
    if s.screens.party.open {
        return true;
    }
    crate::ui::screens::on_key(s, key, tx)
        || crate::ui::shell::on_key(s, key, tx)
        || crate::ui::tv::shortcut(s, key, tx)
}
