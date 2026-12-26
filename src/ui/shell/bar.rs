//! The header row: the mark, the places, search, the bell, the avatar and the window buttons,
//! and the overlays they open.

use rune::{Color, Cx, DecorationMode, El, HasPopup, Icon, TiledEdges, Tx, col, el, row, spacer};

use super::{margin, places, search};
use crate::app::{Route, SettingsPane, State, keys::Act};
use crate::backend::WATCHLIST;
use crate::i18n::{tr, trf};

use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::kit::controls::AvatarLook;
use crate::ui::kit::overlay::{self, Entry, Item, Menu, menu};
use crate::ui::kit::{self, IconButton, brand};
use crate::ui::{art, icons};

/// The menu keys the header opens in `s.menus`. One menu at a time, window-wide.
pub const PROFILE_MENU: &str = "shell-profile";
/// The bell's popover. It is not a menu, but it shares the one-at-a-time rule.
pub const BELL_MENU: &str = "shell-bell";

/// Element keys a test or a script can use.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const HOME_MARK: &str = "header-home";
/// macOS keeps its native traffic lights in the top-left of the header, so the round app mark
/// is omitted there to keep the leading chrome uncluttered.
pub(super) const SHOW_MARK: bool = !cfg!(target_os = "macos");
pub const BELL: &str = "header-bell";
pub const AVATAR: &str = "header-avatar";
pub const SEARCH_OPEN: &str = "header-search-open";
/// The way back, on the bar's leading edge while signed out and beside search otherwise.
pub const BACK: &str = "header-back";

/// The right padding of the bar behind Lumen's own window buttons.
const PAD_END: f32 = 12.0;
/// The avatar's margin on its right.
const AVATAR_END: f32 = 4.0;
/// The gap between the bar's items, `.k-header` 4.
const GAP: f32 = 4.0;
/// What search, the discs and the avatar keep between them on top of that gap.
const APART: f32 = 4.0;
/// An icon button's disc, as tall as the search field and the avatar beside it.
const DISC: f32 = size::AVATAR;
/// An icon button with its margin.
const BUTTON: f32 = APART + DISC;
/// The window buttons after the bar's gap: the rest of their 10 margin, 10 padding behind
/// the hairline, three 28s and two 2s.
const WINDOW_BUTTONS: f32 = (10.0 - GAP) + 10.0 + 3.0 * size::CONTROL_SM + 2.0 * 2.0;

/// The bar's colours: the fixed night roles in a dark theme and the theme's own in a light one.
/// Both read on a picture and on the solid bar, so nothing on it flips as a page scrolls.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub clear: bool,
    /// The current place, hovered controls, the place button's label.
    pub ink: Color,
    /// Places that are not current.
    pub quiet: Color,
    /// The ground of the current place.
    pub current: Color,
    /// The chevron on More.
    pub faint: Color,
    /// The hover wash on clear controls.
    pub wash: Color,
    /// The pressed wash.
    pub press: Color,
    /// The hairline before the window buttons.
    pub line: Color,
}

impl Look {
    pub fn new(t: &Theme, clear: bool) -> Self {
        if clear {
            let pane = |a: f32| Color::WHITE.alpha(a);
            Look {
                clear,
                ink: t.on_ink,
                quiet: t.on_ink_2,
                current: pane(0.16),
                faint: t.on_ink_2,
                wash: pane(0.14),
                press: pane(0.22),
                line: pane(0.14),
            }
        } else {
            Look {
                clear,
                ink: t.fg,
                quiet: t.fg_3,
                current: t.accent_tint,
                faint: t.fg_4,
                wash: t.line,
                press: t.line_2,
                line: t.line,
            }
        }
    }
}

/// Leading padding for the header row, reserving room for native window controls (such as
/// macOS traffic lights) when present.
pub(super) fn leading_pad(width: f32, insets: rune::ChromeInsets) -> f32 {
    let m = margin(width);
    let clearance = if SHOW_MARK { 12.0 } else { 16.0 };
    if insets.leading > 0.0 {
        m.max(insets.leading + clearance)
    } else {
        m
    }
}

/// Trailing padding for the header row, reserving room for native controls on the trailing edge
/// when present. Without window buttons the avatar ends where the page below it does.
pub(super) fn trailing_pad(cx: &Cx<State>) -> f32 {
    let insets = cx.chrome_insets();
    if insets.trailing > 0.0 {
        PAD_END.max(insets.trailing + 12.0)
    } else if frame_buttons(cx) {
        PAD_END
    } else {
        margin(cx.window_width()) - AVATAR_END
    }
}

/// Field and results use the same width, including with native window controls.
pub(super) fn search_width(s: &State, cx: &Cx<State>) -> f32 {
    let width = cx.window_width();
    if width >= size::COMPACT_BELOW {
        return search::field_width(width);
    }
    let rest = right_width(s, cx, false) - GAP - BUTTON;
    let leading =
        leading_pad(width, cx.chrome_insets()) + if SHOW_MARK { 28. + GAP + 8. } else { 0. };
    (width - leading - rest).max(120.)
}

/// Whether the bar offers Back beside search, the same on every platform. The places in the
/// bar are where a visit starts, so they have none. Every other page opens from another.
fn opened_from_a_page(route: &Route) -> bool {
    matches!(
        route,
        Route::Detail(_)
            | Route::Person(_)
            | Route::Settings(_)
            | Route::RequestList(_)
            | Route::Request(..)
    )
}

pub(super) fn right_width(s: &State, cx: &Cx<State>, search_field: bool) -> f32 {
    let back = if search_field && opened_from_a_page(&s.route) {
        GAP + BUTTON
    } else {
        0.0
    };
    let search = if search_field {
        APART + search::field_width(cx.window_width())
    } else {
        BUTTON
    };
    let buttons = if frame_buttons(cx) {
        GAP + WINDOW_BUTTONS
    } else {
        0.0
    };
    // Search, the bell, and the avatar with its margins.
    back + if s.screens.party.available() {
        GAP + BUTTON
    } else {
        0.
    } + GAP
        + search
        + GAP
        + BUTTON
        + GAP
        + APART
        + size::AVATAR
        + AVATAR_END
        + buttons
        + trailing_pad(cx)
}

/// The header for a page that starts under it, or `over_art`, with a picture behind it.
pub(super) fn header(s: &State, t: &Theme, cx: &mut Cx<State>, over_art: bool) -> El {
    let width = cx.window_width();
    let insets = cx.chrome_insets();
    let left_pad = leading_pad(width, insets);
    let right_pad = trailing_pad(cx);
    let top = insets.top;
    let clear = t.dark;
    let mut look = Look::new(t, clear);
    if !over_art {
        look.current = t.accent_tint;
    } else if !clear {
        // The wash over a dark picture is greyer than the page.
        look.quiet = t.fg_2;
        look.faint = t.fg_3;
    }
    let compact = width < size::COMPACT_BELOW;

    let mut bar = row()
        .key("header")
        .h(size::HEADER)
        .w_full()
        .pl(left_pad)
        .pr(right_pad)
        .gap(GAP)
        .items_center()
        .window_drag()
        .role("banner");
    if SHOW_MARK {
        bar = bar.child(mark(t, look));
    }
    if compact && s.shell.search_open {
        // The folded field opens across the bar, in place of the places and the spacer.
        // What is left of the bar after the leading chrome and the bell, the avatar and
        // the window buttons, which the folded search icon no longer sits beside.
        let field = search::field(s, t, clear, search_width(s, cx));
        bar = bar.child(if SHOW_MARK { field.ml(8.0) } else { field });
    } else {
        bar = bar.child(places::nav(s, t, cx, look)).child(spacer());
        if opened_from_a_page(&s.route) {
            bar = bar.child(
                icon_button(t, look, &icons::ARROW_LEFT, tr("common.back"), BACK).on_press(
                    |s: &mut State| {
                        s.shell.close_search(true);
                        s.back_or_home();
                    },
                ),
            );
        }
        bar = if compact {
            bar.child(
                icon_button(t, look, &icons::SEARCH, tr("common.search"), SEARCH_OPEN)
                    .help_keys(
                        s.connection
                            .keys(Act::Search)
                            .map(|keys| keys.keycaps_on(rune::KeyPlatform::current()))
                            .unwrap_or_default(),
                    )
                    .on_press(|s: &mut State, tx: &mut Tx| search::focus(s, tx)),
            )
        } else {
            bar.child(search::field(s, t, clear, search::field_width(width)).ml(APART))
        };
    }
    if s.screens.party.available() {
        let party = &s.screens.party;
        let mut button = icon_button(t, look, &icons::USERS, tr("party.title"), "party-open");
        if party.room.is_some() {
            button = button.child(dot(t));
        }
        bar = bar.child(button.on_press(crate::ui::screens::party::open));
    }
    bar = bar.child(bell(s, t, look)).child(avatar(s, t, look));
    if let Some(buttons) = buttons(t, cx, clear, true) {
        bar = bar.child(buttons);
    }

    let band_h = size::HEADER + top;
    // The grounds are always there and trade places as the hero scrolls away. Mounting them in
    // turn cuts from one to the other, and Rune repaints the page under the bar while one
    // leaves.
    let ground = |key: &'static str, shown: &rune::Live<f32>| {
        el().key(key)
            .absolute(0.0, 0.0)
            .live_opacity(shown.smooth(super::Fade::FOLLOW))
            .inert()
            .a11y_hidden()
    };
    col()
        .key("header-band")
        .w_full()
        .h(band_h)
        // The scrim lets the bar read on any picture.
        .child(
            ground("header-clear", &s.shell.fade.scrim).child(art::scrim::header(
                t,
                width,
                size::HEADER * 1.6 + top,
            )),
        )
        .child(
            ground("header-solid", &s.shell.fade.solid)
                .size(width, band_h)
                .fill(t.bg),
        )
        .child(
            ground("header-line", &s.shell.fade.line)
                .mt(band_h - 1.0)
                .size(width, 1.0)
                .fill(t.line),
        )
        .child(if top > 0.0 { bar.mt(top) } else { bar })
}

/// The bar while nobody is signed in, as when Settings opens from the start screen: a way
/// back, the mark with the wordmark where [`SHOW_MARK`] allows it, and the window buttons. The
/// places, search, the bell and the profile all need a server, so the bar leaves them out.
pub(super) fn guest(t: &Theme, cx: &mut Cx<State>) -> El {
    let width = cx.window_width();
    let insets = cx.chrome_insets();
    let left_pad = if insets.leading > 0.0 {
        (margin(width) - 8.0).max(insets.leading + 16.0)
    } else {
        margin(width) - 8.0
    };
    let top = insets.top;
    let band_h = size::HEADER + top;
    let back = kit::Button::new(tr("common.back"))
        .quiet()
        .sm()
        .icon(&icons::ARROW_LEFT)
        .build(t)
        .key(BACK)
        .no_window_drag()
        .on_press(|s: &mut State| {
            if !s.back() {
                s.go(Route::Start);
            }
        });
    let mut bar = row()
        .key("header")
        .h(size::HEADER)
        .w_full()
        .pl(left_pad)
        .pr(trailing_pad(cx))
        .gap(space::S3)
        .items_center()
        .window_drag()
        .role("banner")
        .child(back);
    if SHOW_MARK {
        bar = bar.child(
            row()
                .gap(space::S2)
                .items_center()
                .role("img")
                .label(crate::NAME)
                .child(brand::mark(t, 24.0).a11y_hidden())
                .child(brand::wordmark(t, 22.0).a11y_hidden()),
        );
    }
    bar = bar.child(spacer());
    if let Some(buttons) = buttons(t, cx, false, true) {
        bar = bar.child(buttons);
    }
    col()
        .w_full()
        .h(band_h)
        .fill(t.bg)
        .child(if top > 0.0 { bar.mt(top) } else { bar })
        .child(
            el().absolute(0.0, band_h - 1.0)
                .w(width)
                .h(1.0)
                .fill(t.line)
                .a11y_hidden(),
        )
}

/// The start page has its lockup in the card, leaving the title bar free to drag.
pub(super) fn bare(t: &Theme, cx: &mut Cx<State>) -> El {
    let insets = cx.chrome_insets();
    let bar = row()
        .key("header")
        .h(size::HEADER)
        .w_full()
        .pl(insets.leading)
        .pr(trailing_pad(cx))
        .items_center()
        .window_drag()
        .child(spacer())
        .child(window_buttons(t, cx, false, false));
    if insets.top > 0.0 {
        col()
            .w_full()
            .h(size::HEADER + insets.top)
            .pt(insets.top)
            .child(bar)
    } else {
        bar
    }
}

/// The mark, which opens Home. It sits on the page margin, so its round press target reaches
/// 4 points past it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn mark(t: &Theme, look: Look) -> El {
    kit::focus_ring(
        row()
            .key(HOME_MARK)
            .size(size::CONTROL, size::CONTROL)
            .ml(-4.0)
            .center()
            .radius(radius::FULL)
            .role("link")
            .label(tr("common.home"))
            .help(tr("common.home"))
            .focusable(true)
            .no_window_drag()
            .hover_fill(look.wash)
            .press_scale(0.96)
            .hover_motion(motion::SNAP, motion::SNAP)
            .child(brand::mark(t, 28.0).a11y_hidden())
            .on_press(|s: &mut State| go(s, Route::Home)),
        t,
    )
}

/// Opens a page from the header and closes the search.
pub(super) fn go(s: &mut State, route: Route) {
    s.shell
        .close_search(s.tv_mode() || s.search.text.is_empty());
    s.go(route);
}

/// An icon button in the bar. It has a disc of its own, because thin strokes get lost on a picture
/// even where words still read.
fn icon_button(t: &Theme, look: Look, glyph: &'static Icon, label: &str, key: &str) -> El {
    IconButton::new(glyph, label)
        .lg()
        .tonal(true)
        .on_art(look.clear)
        .build(t)
        .size(DISC, DISC)
        .ml(APART)
        .key(key.to_owned())
        .no_window_drag()
}

/// Says that something is going on behind an icon button.
fn dot(t: &Theme) -> El {
    el().size(8., 8.)
        .absolute(DISC - 10., 2.)
        .radius(radius::FULL)
        .fill(t.accent)
        .a11y_hidden()
}

pub(super) fn bell(s: &State, t: &Theme, look: Look) -> El {
    let mut button = icon_button(t, look, &icons::BELL, tr("common.notifications"), BELL);
    let count = s.shell.notifications.unread;
    if count > 0 {
        button = button.label(trf!("header.unread", count)).child(dot(t));
    }
    menu::trigger(button, BELL_MENU, s.menus.is(BELL_MENU))
        .has_popup(HasPopup::Dialog)
        .on_press(super::inbox::toggle)
}

fn avatar(s: &State, t: &Theme, look: Look) -> El {
    let open = s.menus.is(PROFILE_MENU);
    let toggle = |s: &mut State| {
        let entries = profile_entries(s);
        s.menus.toggle(PROFILE_MENU, &entries);
    };
    let Some(profile) = s.catalog.profile() else {
        return menu::trigger(
            icon_button(t, look, &icons::USER, tr("common.profile"), AVATAR),
            PROFILE_MENU,
            open,
        )
        .on_press(toggle);
    };
    let label = trf!("header.profile", name = profile.name);
    let circle = s
        .avatar(profile)
        .look(if look.clear {
            AvatarLook::OnArt
        } else {
            AvatarLook::Header
        })
        .build(t)
        .a11y_hidden();
    let button = row()
        .key(AVATAR)
        .size(size::AVATAR, size::AVATAR)
        .center()
        .ml(APART)
        .mr(AVATAR_END)
        .radius(radius::FULL)
        .role("button")
        .label(label)
        .help(tr("header.account"))
        .focusable(true)
        .no_window_drag()
        .press_scale(0.96)
        .hover_scale(1.04)
        .hover_motion(motion::SNAP, motion::SNAP)
        .child(circle);
    menu::trigger(kit::focus_ring(button, t), PROFILE_MENU, open).on_press(toggle)
}

/// The question before signing out on a television, where typing a password again is slow.
pub(super) const SIGN_OUT_MENU: &str = "shell-sign-out";

/// What belongs to the account on a television, which has no header for it, and the way out of
/// an app that fills the screen.
fn tv_profile_entries(s: &State) -> Vec<Entry> {
    let mut inbox = Item::new("inbox", tr("common.notifications")).icon(&icons::BELL);
    let unread = s.shell.notifications.unread;
    if unread > 0 {
        inbox = inbox.hint(trf!("header.new", count = unread));
    }
    let mut entries: Vec<Entry> = vec![inbox.into()];
    if s.catalog.library(WATCHLIST).is_some() {
        entries.push(
            Item::new("watchlist", tr("common.watchlist"))
                .icon(&icons::BOOKMARK)
                .into(),
        );
    }
    if s.screens.party.available() {
        entries.push(
            Item::new("party", tr("party.title"))
                .icon(&icons::USERS)
                .into(),
        );
    }
    entries.extend([
        Item::new("switch", tr("common.switch_profile"))
            .icon(&icons::USER)
            .into(),
        Entry::Separator,
        Item::new("desktop", tr("header.leave_tv"))
            .icon(&icons::RESTORE)
            .into(),
        Item::new("quit", tr("header.quit")).icon(&icons::X).into(),
        Entry::Separator,
        Item::new("sign-out", tr("common.sign_out"))
            .icon(&icons::SIGN_OUT)
            .danger()
            .into(),
    ]);
    entries
}

fn sign_out_entries() -> Vec<Entry> {
    vec![
        Item::new("stay", tr("header.stay")).into(),
        Item::new("sign-out", tr("common.sign_out"))
            .icon(&icons::SIGN_OUT)
            .danger()
            .into(),
    ]
}

/// Asks before signing out on a television, and signs out right away at a desk. `from` is the
/// element that asked and gets focus back when the answer is no.
pub(crate) fn sign_out(s: &mut State, from: &'static str) {
    if s.tv_mode() {
        s.shell.sign_out_from = from;
        s.menus.show(SIGN_OUT_MENU, &sign_out_entries());
    } else {
        s.shell.close_search(true);
        s.sign_out();
    }
}

/// The question [`sign_out`] asks. `return_to` takes the focus back.
pub(crate) fn sign_out_sheet(s: &State, t: &Theme) -> Vec<El> {
    if !s.menus.is(SIGN_OUT_MENU) {
        return Vec::new();
    }
    Menu::new(SIGN_OUT_MENU, s.shell.sign_out_from, &sign_out_entries())
        .label(tr("header.sign_out_question"))
        .build(
            t,
            &s.menus,
            |s: &mut State| &mut s.menus,
            |s, id, _| {
                if id == "sign-out" {
                    s.shell.close_search(true);
                    s.sign_out();
                }
            },
        )
        .into_iter()
        .collect()
}

/// Keep even a large household one action away from the profile chooser.
pub(super) fn profile_entries(s: &State) -> Vec<Entry> {
    if s.tv_mode() {
        return tv_profile_entries(s);
    }
    vec![
        Item::new("switch", tr("common.switch_profile"))
            .icon(&icons::USERS)
            .into(),
        Item::new("settings", tr("common.settings"))
            .icon(&icons::SETTINGS)
            .into(),
        Entry::Separator,
        Item::new("sign-out", tr("common.sign_out"))
            .icon(&icons::SIGN_OUT)
            .danger()
            .into(),
    ]
}

pub(super) fn switch_profile(s: &mut State, id: &str, _tx: &mut Tx) {
    crate::ui::screens::signin::select(s, id);
}

fn pick_profile(s: &mut State, id: &str, tx: &mut Tx) {
    match id {
        "inbox" => go(s, Route::Inbox),
        "watchlist" => s.go_section(Route::Library(WATCHLIST.to_owned())),
        "party" => crate::ui::screens::party::open(s),
        "desktop" => s.toggle_tv(tx),
        "quit" => tx.quit(),
        "settings" => go(s, Route::Settings(SettingsPane::Appearance)),
        "sign-out" => sign_out(s, AVATAR),
        "switch" => crate::ui::screens::signin::choose_profile(s),
        _ => {}
    }
}

/// What the header lays over the page: its menus, the bell's popover and the jump list.
pub(super) fn overlays(s: &State, t: &Theme, cx: &mut Cx<State>, _clear: bool) -> Vec<El> {
    let mut layer = Vec::new();
    if !s.tv_mode() {
        layer.extend(places::menus(s, t, cx));
    }
    if s.menus.is(PROFILE_MENU) {
        let entries = profile_entries(s);
        let name = s.catalog.profile().map_or("", |p| p.name.as_str());
        layer.extend(
            Menu::new(PROFILE_MENU, AVATAR, &entries)
                .label(tr("common.profile"))
                .subject(name)
                .width(240.0)
                .place(rune::Side::Bottom, rune::Align::End)
                .build(t, &s.menus, |s| &mut s.menus, pick_profile),
        );
    }
    layer.extend(sign_out_sheet(s, t));
    if s.menus.is(BELL_MENU) {
        layer.push(
            overlay::popover(
                t,
                "header-bell-popover",
                BELL,
                tr("common.notifications"),
                super::inbox::view(s, t, cx.window_height()),
                |s: &mut State| s.menus.close(),
            )
            .anchored(BELL, rune::Side::Bottom, rune::Align::End, space::S2),
        );
    }
    layer.extend(search::jump_list(s, t, cx));
    layer
}

/// Whether Lumen draws its own window buttons: not where the window manager draws a frame with
/// its own, not where Rune draws them over the bar, and not on a tiling window manager, which
/// has none.
pub(super) fn frame_buttons(cx: &Cx<State>) -> bool {
    if cfg!(target_os = "macos")
        || cx.is_full_screen()
        || cx.decoration_mode() == DecorationMode::Server
    {
        return false;
    }
    let insets = cx.chrome_insets();
    if insets.leading > 0.0 || insets.trailing > 0.0 || insets.top > 0.0 {
        return false;
    }
    !(cx.tiled_edges() == Some(TiledEdges::ALL) && !cx.is_maximized())
}

/// Minimise, maximise or restore, and close, behind a hairline. `None` where Lumen draws no
/// window buttons.
pub(super) fn buttons(t: &Theme, cx: &mut Cx<State>, on_art: bool, in_bar: bool) -> Option<El> {
    if !frame_buttons(cx) {
        return None;
    }
    let look = Look::new(t, on_art);
    let actions = cx.window_actions();
    let maximized = cx.is_maximized();
    let button = |glyph: &'static Icon, label: &str, key: &'static str| {
        IconButton::new(glyph, label)
            .sm()
            .on_art(on_art)
            .build(t)
            .key(key)
            .focusable(in_bar)
            .no_window_drag()
    };
    let mut group = row().key("window-buttons").gap(2.0).items_center();
    if in_bar {
        group = group.pl(10.0).ml(10.0 - GAP).child(
            el().absolute(0.0, 0.0)
                .w(1.0)
                .h(size::CONTROL_SM)
                .fill(look.line)
                .a11y_hidden(),
        );
    }
    if actions.minimize != Some(false) {
        group = group.child(
            button(&icons::MINIMIZE, tr("header.minimise"), "window-minimize")
                .on_press(|_: &mut State, tx: &mut Tx| tx.minimize()),
        );
    }
    if actions.maximize != Some(false) {
        let (glyph, label) = if maximized {
            (&icons::RESTORE, tr("header.restore"))
        } else {
            (&icons::MAXIMIZE, tr("header.maximise"))
        };
        group = group.child(
            button(glyph, label, "window-maximize")
                .on_press(|_: &mut State, tx: &mut Tx| tx.toggle_maximized()),
        );
    }
    if actions.close != Some(false) {
        group = group.child(
            button(&icons::X, tr("common.close"), "window-close")
                .on_press(|_: &mut State, tx: &mut Tx| tx.close_window()),
        );
    }
    Some(group)
}

/// [`super::window_buttons`]: the buttons alone, or an empty element.
pub(super) fn window_buttons(t: &Theme, cx: &mut Cx<State>, on_art: bool, in_bar: bool) -> El {
    buttons(t, cx, on_art, in_bar).unwrap_or_else(el)
}
