//! The shell every page sits in: the header, which is the navigation and the title bar in one
//! 56 point row, the page under or below it, and the page's overlays on top.
//!
//! The header has three looks, set by the page with [`Chrome`]. Its parts live in submodules:
//! [`places`] for Home and what else it leads to, [`search`] for the field and its jump list, [`bar`]
//! for the row itself, the bell, the avatar and the window buttons.

use rune::{
    Cx, El, IntersectionEntry, IntersectionSpec, Key, KeyEvent, Live, ScrollPos, ScrollSpec,
    Spring, Tx, col, el,
};

use std::cell::RefCell;

use crate::app::{Route, Session, State, keys::Act};
use crate::model::{Kind, LibraryKind, MOVIES, SHOWS};
use crate::theme::{Theme, tok::size};

mod bar;
pub(crate) mod inbox;
pub use crate::theme::tok::size::margin;
use inbox::Notifications;
mod places;
mod search;
pub(crate) mod sidebar;

pub(crate) use bar::{AVATAR, sign_out, sign_out_sheet};
pub(crate) use places::destinations as libraries;
pub(crate) use search::{Hit, matches as search_matches};

/// Space left for the page after reserving the TV sidebar.
pub fn content_width(s: &State, cx: &Cx<State>) -> f32 {
    cx.window_width() - sidebar::width(s)
}

/// How the header sits on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chrome {
    /// A solid bar above the page. The page starts below it.
    Solid,
    /// A clear bar laid over the top of the page, in the colours of [`Theme::hero`]. For a page that opens
    /// on a hero picture. The page starts at the top of the window, under the bar.
    OverArt,
    /// Drag area and window buttons over the sign-in artwork.
    Bare,
}

/// A page handed to [`page`].
pub struct Page {
    pub chrome: Chrome,
    /// The page's content, full width. It sets its own side margins with [`margin`].
    pub body: El,
    /// Menus, popovers and dialogs the page owns. They draw above the page and the header.
    pub overlays: Vec<El>,
    /// The body scrolls by itself, as a virtual grid does. Otherwise the shell scrolls it.
    pub own_scroll: bool,
    /// For [`Chrome::OverArt`]: how far down the page its hero picture reaches. Once the page
    /// has scrolled that far, less the header, the bar is solid. It fades in on the way.
    pub hero: f32,
    /// The page stands in for one whose data is on its way.
    pub loading: bool,
}

/// How tall a hero is when the page does not say: the detail hero is 380 and Home's 400.
pub const HERO: f32 = 380.0;

impl Page {
    pub fn new(body: El) -> Self {
        Page {
            chrome: Chrome::Solid,
            body,
            overlays: Vec::new(),
            own_scroll: false,
            hero: HERO,
            loading: false,
        }
    }

    pub fn chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = chrome;
        self
    }

    pub fn overlays(mut self, overlays: impl IntoIterator<Item = El>) -> Self {
        self.overlays.extend(overlays);
        self
    }

    pub fn own_scroll(mut self) -> Self {
        self.own_scroll = true;
        self
    }

    /// Marks a page that stands in for the route's own while its data loads.
    pub fn loading(mut self) -> Self {
        self.loading = true;
        self
    }

    /// How far down the page the hero reaches, for [`Chrome::OverArt`].
    pub fn hero(mut self, height: f32) -> Self {
        self.hero = height;
        self
    }
}

/// The bar's grounds, which follow the scroll without rebuilding the view. The solid one fills
/// in first, before the hero's words run under the places. The clear one's scrim keeps the
/// edge below the bar soft until the hero has left, and then the hairline takes over.
#[derive(Clone)]
struct Fade {
    solid: Live<f32>,
    scrim: Live<f32>,
    line: Live<f32>,
}

impl Default for Fade {
    fn default() -> Self {
        Fade {
            solid: Live::new(0.0),
            scrim: Live::new(1.0),
            line: Live::new(0.0),
        }
    }
}

impl Fade {
    /// Takes the edge off a jump, as when a page opens or focus scrolls it.
    const FOLLOW: Spring = Spring::new(0.15, 0.0);
    /// The share of the way to the hero's end at which the ground is solid.
    const FILLED: f32 = 0.65;

    /// Sets the grounds for a page scrolled `way` of the distance to its hero's end.
    fn set(&self, way: f32) {
        let (solid, line) = Fade::at(way);
        self.solid.set(solid);
        self.line.set(line);
        self.scrim.set(1.0 - line);
    }

    /// The opacity of the solid ground and of the hairline.
    fn at(way: f32) -> (f32, f32) {
        let ease = |from: f32, to: f32| {
            let x = ((way - from) / (to - from)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        (ease(0.0, Fade::FILLED), ease(Fade::FILLED, 1.0))
    }
}

/// What the shell keeps between frames. `State::shell` holds one.
#[derive(Default)]
pub struct Shell {
    pub notifications: Notifications,
    pub(super) card: Option<super::screens::cards::Selection>,
    /// The page under a clear bar has scrolled its hero away, so the bar is solid.
    pub scrolled: bool,
    /// How far the bar's grounds have traded places on the way there.
    fade: Fade,
    /// Below 960 wide the search field is folded into an icon. True while it is open across
    /// the bar.
    pub search_open: bool,
    /// The jump list under the search field is open.
    pub jump: bool,
    /// Which result of the jump list is highlighted.
    pub highlight: usize,
    /// What asked to sign out on a television.
    sign_out_from: &'static str,
    pile: Pile,
}

/// The pages on top of one another: each one that opens paints over the one it replaces.
#[derive(Default)]
struct Pile(RefCell<(String, i16)>);

impl Pile {
    /// How long the old page stays when the new one has nothing to show yet. The loader shows
    /// after that, so a page that is quick replaces the old one in a single step.
    const HOLD: f32 = 0.3;

    /// Where the page in `slot` paints.
    fn order(&self, slot: &str) -> i16 {
        let mut top = self.0.borrow_mut();
        if top.0 != slot {
            *top = (slot.to_owned(), top.1.wrapping_add(1));
        }
        top.1
    }
}

impl Shell {
    /// Forgets the profile. The page that is open still has to end up under the next one.
    pub fn reset(&mut self) {
        *self = Shell {
            pile: std::mem::take(&mut self.pile),
            ..Shell::default()
        };
    }

    /// Closes the search field's jump list, and the folded field when it holds no text.
    fn close_search(&mut self, empty: bool) {
        self.jump = false;
        self.highlight = 0;
        if empty {
            self.search_open = false;
        }
    }
}

/// Keys no focused control and no page took, window-wide. True when the key was used.
///
/// Cmd+K / Ctrl+K focuses search, Cmd+[ / Cmd+Left / Alt+Left goes back, Escape closes an open
/// menu or the jump list.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    // Search needs a catalogue, so the shortcut waits for a profile.
    let signed_in = s.session == Session::SignedIn;
    if signed_in && s.connection.pressed(Act::Search, key, tx) {
        search::focus(s, tx);
        return true;
    }
    if crate::ui::kit::controls::kbd::is_back_shortcut(key) {
        if s.back() {
            s.shell.close_search(true);
        }
        return true;
    }
    let plain = !(key.mods.ctrl || key.mods.cmd || key.mods.shift || key.mods.logo);
    match &key.key {
        Key::Escape if !key.mods.alt && plain => {
            if s.menus.menu.is_some() {
                s.menus.close();
                true
            } else if !s.tv_mode() && (s.shell.jump || s.shell.search_open) {
                let empty = s.search.text.is_empty();
                s.shell.close_search(empty);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// The shell's turn between frames. True when it changed something.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    inbox::poll(s, now, tx);
    false
}

/// Focuses the header search field, opening the folded field when narrow.
pub(crate) fn focus_search(s: &mut State, tx: &mut Tx) {
    search::focus(s, tx);
}

/// Navigates to `route` through the shell, closing the search jump list as the header does.
pub(crate) fn navigate(s: &mut State, route: Route) {
    bar::go(s, route);
}

/// Switches to profile `id`, matching the header avatar menu.
pub(crate) fn switch_profile(s: &mut State, id: &str, tx: &mut Tx) {
    bar::switch_profile(s, id, tx);
}

/// Closes the header search jump list and clears its open state when `empty`.
pub(crate) fn close_search(s: &mut State, empty: bool) {
    s.shell.close_search(empty);
}

/// How tall the header is, for the window's title bar band.
pub const HEADER_HEIGHT: f32 = size::HEADER;

/// The key of the element that scrolls a page the shell scrolls.
pub const SCROLL_KEY: &str = "page-scroll";

/// Minimise, maximise and close, for a page that draws its own top bar. `None` where native
/// controls or the window manager handle them.
pub fn window_buttons(t: &Theme, cx: &mut Cx<State>, on_art: bool) -> Option<El> {
    bar::buttons(t, cx, on_art, false)
}

/// The window: the header, the page under or below it, and the page's overlays on top.
pub fn page(s: &State, t: &Theme, cx: &mut Cx<State>, page: Page) -> El {
    let over = page.chrome != Chrome::Solid;
    // A clear bar turns solid once its page has scrolled the hero away.
    let solid = match page.chrome {
        Chrome::Solid => true,
        Chrome::OverArt => s.shell.scrolled && !page.own_scroll,
        Chrome::Bare => false,
    };
    // Nobody is signed in: the bar offers only the way back. It is solid whatever the page
    // asked for, because no page with a hero opens without a profile.
    let guest = page.chrome != Chrome::Bare && s.session != Session::SignedIn;
    let (over, solid) = if guest { (false, true) } else { (over, solid) };
    let side = sidebar::width(s);
    let tv = side > 0.;
    let header = match page.chrome {
        Chrome::Bare if s.tv_mode() => el(),
        Chrome::Bare => bar::bare(t, cx),
        _ if guest => bar::guest(t, cx),
        _ if tv => sidebar::view(s, t, cx),
        _ => bar::header(s, t, cx, over),
    };

    let top_inset = cx.chrome_insets().top;
    let band = if !tv {
        size::HEADER + top_inset
    } else {
        top_inset
    };
    let follows = page.chrome == Chrome::OverArt && !page.own_scroll && !guest && !tv;
    if !follows {
        s.shell.fade.set(if solid { 1.0 } else { 0.0 });
    }
    let body = if page.own_scroll {
        page.body.grow(1.0).min_h(0.0)
    } else {
        let mut content = col().w_full().child(page.body);
        if page.chrome == Chrome::OverArt && !tv {
            content = content.child(fold_watch(page.hero, top_inset));
        }
        let scroller = col()
            .key(SCROLL_KEY)
            .scroll_padding_sides([band, 0., 12., 0.])
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(content);
        if follows {
            let fade = s.shell.fade.clone();
            let end = (page.hero - size::HEADER - top_inset).max(1.0);
            scroller.on_scroll_offset(move |at: ScrollPos| fade.set(at.offset[1] / end))
        } else {
            scroller
        }
    };
    let loading = page.loading;
    // Each page gets a slot of its own, so that one page's scroll offset and focus never
    // pass to the next, and a page that opens starts at its top.
    //
    // Pages cut from one to the next. In a fade the words of both would show through each other.
    // The old page stays a moment after it is left. A new page covers it at once, while one that
    // is still loading comes in under it.
    let mut slot = slot_key(&s.route);
    let order = if loading {
        slot.push_str("-loading");
        i16::MIN
    } else {
        s.shell.pile.order(&slot)
    };
    let hold = match s.route {
        // The player's picture is gone by the time its page is.
        Route::Player(_) => 0.,
        _ if loading => 0.,
        _ => Pile::HOLD,
    };
    let body = col()
        .key(slot)
        .paint_order(order)
        .animated_changes()
        .transition_motion(rune::Anim::INSTANT, rune::Anim::INSTANT)
        .exit_delay(hold)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(if over { 0. } else { band })
        .fill(t.bg)
        .child(
            // The slot animates, so this would come in with a fade of its own.
            body.instant_changes().transition(rune::Transition::none()),
        );
    let body = if loading {
        body
    } else {
        body.on_mount(super::tv::enter)
    };
    let mut content = col()
        .key("page-content")
        .w_full()
        .pl(side)
        .grow(1.)
        .min_h(0.)
        .child(body);
    if s.tv_mode() {
        // Not on the window: the arrows would then also find the sidebar, at whatever row is
        // nearest. It opens at its current one.
        content = content.directional_focus();
        if sidebar::is_open(s) {
            content = content.child(
                el().key("tv-sidebar-shade")
                    .paint_order(i16::MAX)
                    .absolute(0., 0.)
                    .w_full()
                    .h_full()
                    .fill(t.scrim.alpha(0.5))
                    .inert()
                    .a11y_hidden(),
            );
        }
    }
    let root = col()
        .key("shell")
        .w_full()
        .h_full()
        .min_h(0.)
        .fill(t.bg)
        .child(content)
        .child(header.absolute(0., 0.));
    let mut layer = page.overlays;
    if page.chrome != Chrome::Bare && !guest {
        if !tv {
            layer.extend(super::screens::cards::held_button(s, t, cx));
        }
        layer.extend(super::screens::cards::menu(s, t, cx));
        layer.extend(bar::overlays(s, t, cx, !solid));
    }
    root.children(layer)
}

/// The key of the slot a route's page sits in. The panes of Settings share one, so the pane
/// list keeps its focus when the pane changes.
fn slot_key(route: &Route) -> String {
    match route {
        Route::Start => "page-start".to_owned(),
        Route::SignIn => "page-signin".to_owned(),
        Route::Home => "page-home".to_owned(),
        Route::Library(id) => format!("page-library-{id}"),
        Route::Person(id) => format!("page-person-{id}"),
        Route::Detail(id) => format!("page-detail-{id}"),
        Route::Player(id) => format!("page-player-{id}"),
        Route::Settings(_) => "page-settings".to_owned(),
        Route::Search => "page-search".to_owned(),
        Route::Inbox => "page-inbox".to_owned(),
        Route::Requests => "page-requests".to_owned(),
        Route::MyRequests => "page-my-requests".to_owned(),
        Route::RequestList(list) => format!("page-requests-{}", list.key()),
        Route::Request(media, id) => format!("page-request-{}-{id}", media.as_str()),
    }
}

/// A line as tall as the hero. The intersection margin excludes the header once. While any of
/// it shows below the header the bar stays clear; once it has scrolled under, the bar turns
/// solid.
fn fold_watch(hero: f32, top_inset: f32) -> El {
    let spec = IntersectionSpec::new().root(SCROLL_KEY).root_margin([
        -(size::HEADER + top_inset),
        0.0,
        0.0,
        0.0,
    ]);
    el().key("header-fold")
        .absolute(0.0, 0.0)
        .w(1.0)
        .h(hero.max(1.0))
        .a11y_hidden()
        .on_intersection(spec, |s: &mut State, e: IntersectionEntry, _: &mut Tx| {
            s.shell.scrolled = !e.is_intersecting;
        })
}

/// The place the route belongs to, for the header's marker: Home, a library, or none. At a desk
/// all films are one place and all series another.
pub(crate) fn current_place(s: &State) -> Option<String> {
    let span =
        |id: &'static str| (!s.tv_mode() && s.catalog.library(id).is_some()).then(|| id.to_owned());
    match &s.route {
        Route::Home => Some(places::HOME.to_owned()),
        Route::Library(id) => match s.catalog.library(id).map(|lib| &lib.kind) {
            _ if id.starts_with("lumen:") => None,
            Some(LibraryKind::Movies) => span(MOVIES),
            Some(LibraryKind::Series) => span(SHOWS),
            _ => None,
        }
        .or_else(|| Some(id.clone())),
        Route::Detail(id) | Route::Player(id) => {
            let item = s.catalog.item(id)?;
            match item.kind {
                Kind::Movie => span(MOVIES),
                Kind::Series | Kind::Season | Kind::Episode => span(SHOWS),
                _ => None,
            }
            .or_else(|| Some(item.library_id.clone()))
        }
        Route::Requests | Route::MyRequests | Route::RequestList(_) | Route::Request(..) => {
            Some(places::REQUESTS.to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Mode;
    use rune::{Env, Runtime};

    /// The bar's ground fades in as the page scrolls. What is on it keeps its colours then, and
    /// also on a page without a picture.
    #[test]
    fn nothing_on_the_header_changes_colour() {
        for mode in [Mode::Dark, Mode::Light] {
            let mut s = State {
                route: Route::Home,
                session: Session::SignedIn,
                catalog: crate::ui::tv::tests::catalogue(),
                ..State::default()
            };
            s.appearance.mode = mode;
            let mut rt = Runtime::new(s, crate::ui::view, (1280., 720.), Env::default());
            let settle = |rt: &mut Runtime<State>| {
                for _ in 0..12 {
                    rt.frame(0.1);
                }
            };
            settle(&mut rt);
            let colours = |rt: &Runtime<State>| {
                let of = |e: &rune::ElementInfo| (e.path.clone(), e.effective_fill, e.border_color);
                let on_bar = |e: &&rune::ElementInfo| {
                    let mut parts = e.path.split('/');
                    parts.any(|p| matches!(p, "header-search-box" | bar::BELL))
                };
                let all = rt.elements();
                all.iter()
                    .filter(on_bar)
                    .map(|e| (of(e), e.text_color))
                    .collect::<Vec<_>>()
            };
            let top = colours(&rt);
            assert!(top.len() > 4, "{top:?}");
            rt.update(|_, tx| tx.scroll_to(SCROLL_KEY, 0., 600.));
            settle(&mut rt);
            assert!(rt.state.shell.scrolled);
            assert_eq!(top, colours(&rt), "scrolled");
            rt.update(|s, _| s.go(Route::Library("films".into())));
            settle(&mut rt);
            assert_eq!(top, colours(&rt), "without a picture");
        }
    }

    #[test]
    fn each_page_covers_the_one_before() {
        let pile = Pile::default();
        let home = pile.order("home");
        assert_eq!(pile.order("home"), home);
        let films = pile.order("films");
        assert!(films > home);
        assert!(pile.order("home") > films);
    }
}
