//! The way around on a television: one list down the left edge. It shows only its icons while a
//! page is in use and opens over the page when the remote reaches it, so the page keeps its
//! place and nothing in it moves.
use super::{bar, places};
use crate::app::{Route, Session, SettingsPane, State};
use crate::backend::{FAVOURITES, WATCHLIST};
use crate::i18n::{tr, trf};
use crate::model::{Library, LibraryKind};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{
    font, icons,
    kit::{self, tv},
};
use rune::{Current, Cx, El, FocusGroupAxis, Icon, Key, Tx, col, el, icon, row, spacer, text};

/// How wide the closed list is. The page starts beside it and stays there while it is open.
pub const CLOSED: f32 = space::S8;
const OPEN: f32 = 240.;
/// A closed row is as wide as it is tall.
const ROW: f32 = 48.;
const PAD: f32 = (CLOSED - ROW) / 2.;

pub const KEY: &str = "tv-sidebar";
const SEARCH: &str = "tv-search";
const MOVIES: &str = "tv-movies";
const SHOWS: &str = "tv-shows";
/// The first library of a server that has neither movies nor shows.
const LIBRARY: &str = "tv-library";
const FAVOURITES_ROW: &str = "tv-favourites";
const REQUESTS: &str = "tv-requests";
const SETTINGS: &str = "tv-settings";

/// What the page leaves free for the list.
pub fn width(s: &State) -> f32 {
    if s.tv_mode() && s.session == Session::SignedIn {
        CLOSED
    } else {
        0.
    }
}

/// The server's libraries. Silo also represents the two personal lists as movie libraries.
pub fn libraries(s: &State) -> impl Iterator<Item = &Library> {
    places::libraries(s)
        .iter()
        .filter(|lib| !matches!(lib.id.as_str(), FAVOURITES | WATCHLIST))
}

/// The rows for libraries: one for movies and one for shows, however many of each the server
/// has. The page of a library leads to the others.
fn library_rows(s: &State) -> Vec<(&'static str, &Library)> {
    let first = |kind| libraries(s).find(|lib| lib.kind == kind);
    let movies = first(LibraryKind::Movies).map(|lib| (MOVIES, lib));
    let shows = first(LibraryKind::Series).map(|lib| (SHOWS, lib));
    let mut rows: Vec<_> = movies.into_iter().chain(shows).collect();
    if rows.is_empty() {
        rows.extend(libraries(s).next().map(|lib| (LIBRARY, lib)));
    }
    rows
}

/// Whether there are libraries without a row of their own.
pub fn has_more_libraries(s: &State) -> bool {
    libraries(s).count() > library_rows(s).len()
}

/// The row that the open page belongs to. Home has none, since Back leads there.
fn active(s: &State) -> Option<&'static str> {
    match &s.route {
        Route::Settings(_) => return Some(SETTINGS),
        Route::Search => return Some(SEARCH),
        Route::Inbox => return Some(bar::AVATAR),
        Route::Requests | Route::MyRequests | Route::RequestList(_) | Route::Request(..) => {
            return s.requests.available().then_some(REQUESTS);
        }
        _ => {}
    }
    let place = super::current_place(s)?;
    match place.as_str() {
        WATCHLIST => return Some(bar::AVATAR),
        FAVOURITES => return Some(FAVOURITES_ROW),
        _ => {}
    }
    let kind = &s.catalog.library(&place)?.kind;
    library_rows(s)
        .into_iter()
        .find(|(_, lib)| lib.kind == *kind)
        .map(|(key, _)| key)
}

/// Where the remote arrives: at the row of the open page, else at the first one below the
/// profile.
pub fn start(s: &State) -> &'static str {
    active(s).unwrap_or(SEARCH)
}

struct Rail<'a> {
    theme: &'a Theme,
    open: bool,
    active: Option<&'static str>,
}

impl Rail<'_> {
    /// One row. Its words have a fixed place and the list's edge uncovers them, so nothing
    /// shifts or shortens while the list opens.
    fn row(&self, key: &str, name: &str, glyph: El) -> El {
        let t = self.theme;
        let current = self.active == Some(key);
        let mut row = row()
            .key(key.to_owned())
            .w(if self.open { OPEN } else { CLOSED } - 2. * PAD)
            .h(ROW)
            .gap(space::S2)
            .items_center()
            .clip_x()
            .role("link")
            .label(name.to_owned())
            .child(
                rune::row()
                    .size(ROW, ROW)
                    .center()
                    .child(glyph.a11y_hidden()),
            )
            .child(
                tv::ink(
                    text(name.to_owned()),
                    t,
                    if current { t.fg } else { t.fg_2 },
                )
                .font(font::SETTING)
                .w(OPEN - CLOSED - space::S2 - space::S3)
                .truncate()
                .a11y_hidden(),
            );
        if current {
            row = row.fill(t.accent_tint).current(Current::Page);
        }
        tv::lit(row, t)
    }

    fn item(&self, key: &str, name: &str, glyph: &'static Icon) -> El {
        let t = self.theme;
        let rest = if self.active == Some(key) {
            t.accent_text
        } else {
            t.fg_2
        };
        self.row(key, name, tv::ink(icon(glyph, 24.), t, rest))
    }

    fn destination(&self, key: &str, name: &str, glyph: &'static Icon, route: Route) -> El {
        self.item(key, name, glyph)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if s.route == route {
                    crate::ui::tv::resume_page(s, tx);
                } else {
                    s.shell.close_search(true);
                    s.go_section(route.clone());
                }
            })
    }

    /// Who is watching. It opens what belongs to the account rather than to the library.
    fn profile(&self, s: &State) -> El {
        let t = self.theme;
        let profile = s.catalog.profile();
        let name = profile.map_or(tr("common.profile"), |p| p.name.as_str());
        let portrait = profile.map_or_else(
            || tv::ink(icon(&icons::USER, 24.), t, t.fg_2),
            |p| s.avatar(p).look(kit::controls::AvatarLook::Header).build(t),
        );
        let unread = s.shell.notifications.unread;
        let mut face = el()
            .size(size::AVATAR, size::AVATAR)
            .center()
            .child(portrait);
        if unread > 0 {
            face = face.child(
                el().size(10., 10.)
                    .absolute(size::AVATAR - 11., 1.)
                    .radius(radius::FULL)
                    .fill(t.accent)
                    .border(2., t.surface_1),
            );
        }
        let mut row = self.row(bar::AVATAR, name, face).role("button");
        if unread > 0 {
            row = row.description(trf!("header.unread", count = unread));
        }
        kit::overlay::menu::trigger(row, bar::PROFILE_MENU, s.menus.is(bar::PROFILE_MENU)).on_press(
            |s: &mut State| {
                s.tv.choosing = true;
                let entries = bar::profile_entries(s);
                s.menus.toggle(bar::PROFILE_MENU, &entries);
            },
        )
    }
}

/// Whether the sidebar shows its names. It does while the remote is in it, and stays that way
/// behind the sheets its profile opens, which take the focus.
pub fn is_open(s: &State) -> bool {
    s.tv.rail
        || s.menus.is(bar::PROFILE_MENU)
        || s.menus.is(bar::SIGN_OUT_MENU) && s.shell.sign_out_from == bar::AVATAR
}

pub fn view(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let open = is_open(s);
    let nav = Rail {
        theme: t,
        open,
        active: active(s),
    };
    let mut list = col()
        .w_full()
        .grow(1.)
        .gap(space::S2)
        .px(PAD)
        .py(tv::TOP)
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Vertical)
        .focus_group_wrap(false)
        .child(nav.profile(s).mb(space::S4))
        .child(nav.destination(SEARCH, tr("common.search"), &icons::SEARCH, Route::Search));
    for (key, lib) in library_rows(s) {
        let name = match key {
            MOVIES => tr("header.movies"),
            SHOWS => tr("header.shows"),
            _ => &lib.name,
        };
        let glyph = places::library_icon(&lib.kind);
        list = list.child(nav.destination(key, name, glyph, Route::Library(lib.id.clone())));
    }
    if s.catalog.library(FAVOURITES).is_some() {
        list = list.child(nav.destination(
            FAVOURITES_ROW,
            tr("common.favourites"),
            &icons::HEART,
            Route::Library(FAVOURITES.to_owned()),
        ));
    }
    if s.requests.available() {
        list = list.child(nav.destination(
            REQUESTS,
            tr("requests.title"),
            &icons::REQUEST,
            Route::Requests,
        ));
    }
    // What belongs to the app stands apart, at the end.
    list = list.child(spacer()).child(nav.destination(
        SETTINGS,
        tr("common.settings"),
        &icons::SETTINGS,
        Route::Settings(SettingsPane::Appearance),
    ));

    col()
        .key(KEY)
        .animated_changes()
        .animated_width(if open { OPEN } else { CLOSED }, motion::SETTLE)
        .h_full()
        .pt(cx.chrome_insets().top)
        .fill(t.surface_1)
        .border_sides([0., 1., 0., 0.], t.line)
        .clip_x()
        .role("navigation")
        .label(tr("header.sidebar"))
        .on_focus_within_change(|s: &mut State, on: bool, _: &mut Tx| {
            s.tv.rail = on;
            if !on && !is_open(s) {
                s.tv.choosing = false;
            }
        })
        .on_key_preview(|s: &mut State, ev, tx| match ev.key {
            Key::Escape | Key::BrowserBack | Key::Right => {
                crate::ui::tv::leave_sidebar(s, ev.key != Key::Right, tx);
                true
            }
            Key::Up | Key::Down => {
                s.tv.choosing = true;
                false
            }
            _ => false,
        })
        .child(list)
}
