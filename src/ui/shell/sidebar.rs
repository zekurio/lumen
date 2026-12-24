//! The way around on a television: one list down the left edge. It shows only its icons while a
//! page is in use and opens over the page when the remote reaches it, so the page keeps its
//! place and nothing in it moves.
use super::{bar, places};
use crate::app::{Route, Session, SettingsPane, State};
use crate::backend::{FAVOURITES, WATCHLIST};
use crate::i18n::{tr, trf};
use crate::model::LibraryKind;
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{
    font, icons,
    kit::{self, tv},
};
use rune::{Current, Cx, El, FocusGroupAxis, Icon, Key, ScrollSpec, Tx, col, el, icon, row, text};

/// How wide the closed list is. The page starts beside it and stays there while it is open.
const CLOSED: f32 = space::S8;
const OPEN: f32 = 224.;
const ROW: f32 = 44.;
const PAD: f32 = space::S2;

pub const KEY: &str = "tv-sidebar";
pub const HOME: &str = "tv-home";
const SEARCH: &str = "tv-search";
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

fn library_key(id: &str) -> String {
    format!("tv-library-{id}")
}

/// The row for the page that is open.
pub fn active(s: &State) -> String {
    match &s.route {
        Route::Settings(_) => return SETTINGS.into(),
        Route::Search => return SEARCH.into(),
        Route::Inbox => return bar::AVATAR.into(),
        Route::Requests | Route::MyRequests | Route::RequestList(_) | Route::Request(..) => {
            return REQUESTS.into();
        }
        _ => {}
    }
    match super::current_place(s) {
        Some(id) if s.catalog.library(&id).is_some() => library_key(&id),
        _ => HOME.into(),
    }
}

struct Rail<'a> {
    theme: &'a Theme,
    open: bool,
    active: String,
}

impl Rail<'_> {
    /// One row. Its words have a fixed place and the list's edge uncovers them, so nothing
    /// shifts or shortens while the list opens.
    fn row(&self, key: &str, name: &str, glyph: El) -> El {
        let t = self.theme;
        let current = key == self.active;
        let mut row = row()
            .key(key.to_owned())
            .w(if self.open { OPEN } else { CLOSED } - 2. * PAD)
            .h(ROW)
            .items_center()
            .clip_x()
            .role("link")
            .label(name.to_owned())
            .child(
                rune::row()
                    .size(CLOSED - 2. * PAD, ROW)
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
                .w(OPEN - CLOSED - PAD)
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
        let rest = if key == self.active {
            t.accent_text
        } else {
            t.fg_2
        };
        self.row(key, name, tv::ink(icon(glyph, 22.), t, rest))
    }

    fn destination(&self, key: &str, name: &str, glyph: &'static Icon, route: Route) -> El {
        self.item(key, name, glyph)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if s.route == route {
                    crate::ui::tv::resume_page(s, tx);
                } else {
                    bar::go(s, route.clone());
                }
            })
    }

    /// Who is watching. It opens what belongs to the account rather than to the library.
    fn profile(&self, s: &State) -> El {
        let t = self.theme;
        let profile = s.catalog.profile();
        let name = profile.map_or(tr("common.profile"), |p| p.name.as_str());
        let portrait = profile.map_or_else(
            || tv::ink(icon(&icons::USER, 22.), t, t.fg_2),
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
                let entries = bar::profile_entries(s);
                s.menus.toggle(bar::PROFILE_MENU, &entries);
            },
        )
    }
}

pub fn view(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let open = s.tv.rail;
    let nav = Rail {
        theme: t,
        open,
        active: active(s),
    };
    let mut list = col()
        .w_full()
        .gap(2.)
        .px(PAD)
        .py(space::S4)
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Vertical)
        .focus_group_wrap(false)
        .child(nav.profile(s).mb(space::S3))
        .child(nav.destination(SEARCH, tr("common.search"), &icons::SEARCH, Route::Search))
        .child(nav.destination(HOME, tr("common.home"), &icons::HOME, Route::Home));

    // Silo also represents the two personal lists as movie libraries.
    let mut libraries: Vec<_> = places::libraries(s)
        .iter()
        .filter(|lib| !matches!(lib.id.as_str(), FAVOURITES | WATCHLIST))
        .collect();
    libraries.sort_by_key(|lib| match lib.kind {
        LibraryKind::Series => 0,
        LibraryKind::Movies => 1,
        _ => 2,
    });
    let count = |kind| libraries.iter().filter(|l| l.kind == kind).count();
    let shows = count(LibraryKind::Series);
    let movies = count(LibraryKind::Movies);
    for lib in libraries {
        let name = match lib.kind {
            LibraryKind::Series if shows == 1 => tr("header.shows"),
            LibraryKind::Movies if movies == 1 => tr("header.movies"),
            _ => &lib.name,
        };
        list = list.child(nav.destination(
            &library_key(&lib.id),
            name,
            places::library_icon(&lib.kind),
            Route::Library(lib.id.clone()),
        ));
    }
    for (id, name, glyph) in [
        (WATCHLIST, tr("common.watchlist"), &icons::BOOKMARK),
        (FAVOURITES, tr("common.favourites"), &icons::HEART),
    ] {
        if s.catalog.library(id).is_some() {
            let route = Route::Library(id.to_owned());
            list = list.child(nav.destination(&library_key(id), name, glyph, route));
        }
    }
    if s.requests.available() {
        list = list.child(nav.destination(
            REQUESTS,
            tr("requests.title"),
            &icons::REQUEST,
            Route::Requests,
        ));
    }
    list = list.child(nav.destination(
        SETTINGS,
        tr("common.settings"),
        &icons::SETTINGS,
        Route::Settings(SettingsPane::Appearance),
    ));

    col()
        .key(KEY)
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
            s.tv.choosing = false;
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
        .child(
            col()
                .key("tv-sidebar-scroll")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .scroll_margin(space::S6)
                .scroll_edge_fade(space::S5)
                .child(list),
        )
}
