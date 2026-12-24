//! TV navigation. Keep the destinations in a fixed column while the page scrolls.
use super::{bar, places, search};
use crate::app::{Route, Session, SettingsPane, State};
use crate::backend::{FAVOURITES, WATCHLIST};
use crate::i18n::tr;
use crate::model::LibraryKind;
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::{font, icons, kit, tv};
use rune::{Current, Cx, El, Icon, Key, Tx, col, el, icon, row, text};

const WIDE: f32 = 204.;
pub const KEY: &str = "tv-sidebar";
pub const HOME: &str = "tv-home";
const SETTINGS: &str = "tv-settings";

pub fn width(s: &State, cx: &Cx<State>) -> f32 {
    if !s.tv_mode() || s.session != Session::SignedIn {
        0.
    } else if cx.window_width() < 900. || matches!(s.route, Route::Settings(_)) {
        space::S8
    } else {
        WIDE
    }
}

fn library_key(id: &str) -> String {
    format!("tv-library-{id}")
}

pub fn active(s: &State) -> String {
    if matches!(s.route, Route::Settings(_)) {
        SETTINGS.into()
    } else if let Some(id) = super::current_place(s)
        && s.catalog.library(&id).is_some()
    {
        library_key(&id)
    } else {
        HOME.into()
    }
}

struct Rail<'a> {
    theme: &'a Theme,
    wide: bool,
    active: String,
}

impl Rail<'_> {
    fn item(&self, key: &str, name: &str, glyph: &'static Icon) -> El {
        let t = self.theme;
        let selected = key == self.active;
        let ink = if selected { t.accent_text } else { t.fg_2 };
        let mut button = row()
            .key(key)
            .w_full()
            .h(size::CONTROL_XL)
            .items_center()
            .radius(radius::R3)
            .role("link")
            .label(name)
            .focusable(true)
            .focus_fill(t.surface_3)
            .hover_fill(t.surface_2)
            .press_fill(t.line_2)
            .child(
                row()
                    .size(size::CONTROL_XL, size::CONTROL_XL)
                    .center()
                    .child(icon(glyph, 22.).color(ink).a11y_hidden()),
            );
        if self.wide {
            button = button.pr(space::S2).child(
                text(name)
                    .font(font::SETTING)
                    .color(if selected { t.fg } else { ink })
                    .shrink()
                    .truncate()
                    .a11y_hidden(),
            );
        } else {
            button = button.help(name);
        }
        if selected {
            button = button.fill(t.accent_tint).current(Current::Page).child(
                el().absolute(0., space::S3)
                    .size(space::S1, space::S5)
                    .radius(radius::FULL)
                    .fill(t.accent)
                    .a11y_hidden(),
            );
        }
        button
    }

    fn destination(&self, key: &str, name: &str, glyph: &'static Icon, route: Route) -> El {
        self.item(key, name, glyph)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if s.route == route {
                    tv::resume_page(s, tx);
                } else {
                    bar::go(s, route.clone());
                }
            })
    }

    fn profile(&self, s: &State) -> El {
        let t = self.theme;
        let profile = s.catalog.profile();
        let name = profile.map_or(tr("common.profile"), |p| p.name.as_str());
        let portrait = profile.map_or_else(
            || icon(&icons::USER, 24.).color(t.fg),
            |p| s.avatar(p).look(kit::controls::AvatarLook::Header).build(t),
        );
        let mut button = row()
            .key(bar::AVATAR)
            .w_full()
            .h(size::CONTROL_XL)
            .items_center()
            .radius(radius::R3)
            .focusable(true)
            .label(name)
            .help(tr("header.account"))
            .hover_fill(t.line)
            .child(
                row()
                    .size(size::CONTROL_XL, size::CONTROL_XL)
                    .center()
                    .child(portrait.a11y_hidden()),
            );
        if self.wide {
            button = button
                .pr(space::S2)
                .child(
                    text(name)
                        .font(font::SETTING)
                        .grow(1.)
                        .shrink()
                        .truncate()
                        .color(t.fg),
                )
                .child(icon(&icons::CHEVRON_DOWN, 16.).color(t.fg_3).a11y_hidden());
        }
        kit::overlay::menu::trigger(button, bar::PROFILE_MENU, s.menus.is(bar::PROFILE_MENU))
            .on_press(|s: &mut State| s.menus.toggle(bar::PROFILE_MENU, &bar::profile_entries()))
    }
}

pub fn view(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let w = width(s, cx);
    let nav = Rail {
        theme: t,
        wide: w == WIDE,
        active: active(s),
    };
    let pad = if nav.wide { space::S3 } else { space::S2 };
    let inset = cx.chrome_insets();
    let top = inset.top
        + if inset.leading > 0. {
            size::HEADER
        } else {
            space::S4
        };
    let mut list = col()
        .w_full()
        .gap(space::S1)
        .child(nav.profile(s))
        .child(el().w_full().h(1.).fill(t.line).my(space::S3))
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
    if s.catalog.library(FAVOURITES).is_some() {
        list = list.child(nav.destination(
            &library_key(FAVOURITES),
            tr("common.favourites"),
            &icons::HEART,
            Route::Library(FAVOURITES.into()),
        ));
    }

    let look = bar::Look::new(t, false);
    let mut tools = if nav.wide {
        row().justify_between()
    } else {
        col().gap(space::S2)
    };
    tools = tools.key("tv-tools").w_full().items_center().child(
        bar::icon_button(
            t,
            look,
            &icons::SEARCH,
            tr("common.search"),
            bar::SEARCH_OPEN,
        )
        .on_press(search::focus),
    );
    if s.catalog.library(WATCHLIST).is_some() {
        let key = library_key(WATCHLIST);
        let mut mark = bar::icon_button(t, look, &icons::BOOKMARK, tr("common.watchlist"), &key);
        if key == nav.active {
            mark = mark.current(Current::Page).fill(t.accent_tint);
        }
        tools = tools
            .child(mark.on_press(|s: &mut State| bar::go(s, Route::Library(WATCHLIST.into()))));
    }
    tools = tools.child(bar::bell(s, t, look));
    if s.screens.party.available() {
        tools = tools.child(
            bar::icon_button(t, look, &icons::USERS, tr("party.title"), "party-open")
                .on_press(crate::ui::screens::party::open),
        );
    }

    col()
        .key(KEY)
        .w(w)
        .h_full()
        .fill(t.surface_1)
        .role("navigation")
        .label(tr("header.sidebar"))
        .pt(top)
        .pb(space::S4)
        .px(pad)
        .scroll(rune::ScrollSpec::default())
        .scroll_padding_sides([space::S2, 0., space::S2, 0.])
        .on_key_preview(move |s: &mut State, ev, tx| {
            if ev.key == Key::Escape
                && matches!(&s.route, Route::Library(id) if !s.catalog.has_library_items(id))
            {
                return false;
            }
            if ev.key == Key::Escape
                || (ev.key == Key::Right && (w != WIDE || !tx.focus_within("tv-tools")))
            {
                tv::resume_page(s, tx);
                return true;
            }
            false
        })
        .child(list)
        .child(el().grow(1.).min_h(space::S4).window_drag())
        .child(nav.destination(
            SETTINGS,
            tr("common.settings"),
            &icons::SETTINGS,
            Route::Settings(SettingsPane::Appearance),
        ))
        .child(el().w_full().h(1.).fill(t.line).my(space::S3))
        .child(tools.px(if nav.wide { space::S2 } else { 0. }))
}
