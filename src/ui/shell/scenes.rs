//! The header's debug scenes. Each draws a sample page through [`super::page`], so the bar
//! shows in every look and with every menu open.

use rune::{Cx, El, TextEdit, col, el, row, text};

use super::{Chrome, Page, bar, margin, places};
use crate::app::{Route, Scene, State};
use crate::model::fixtures;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::picture::Picture;
use crate::ui::{art, font};

pub const SCENES: &[Scene] = &[
    ("header", |s| solid(s, Route::Home)),
    ("header-library", |s| {
        solid(s, Route::Library(fixtures::SERIES.into()))
    }),
    ("header-over-art", |s| {
        s.enter_demo();
        s.debug_view = Some(over_art);
    }),
    ("header-bare", |s| {
        s.enter_demo();
        s.debug_view = Some(bare);
    }),
    ("header-places", |s| {
        solid_over(s);
        let entries = places::place_entries(s);
        s.menus.show(places::PLACES_MENU, &entries);
    }),
    ("header-more", |s| {
        solid(s, Route::Home);
        let entries = places::more_entries(s, 4);
        s.menus.show(places::MORE_MENU, &entries);
    }),
    ("header-search", |s| {
        solid(s, Route::Home);
        typed(s, "the");
    }),
    ("header-search-none", |s| {
        solid(s, Route::Home);
        typed(s, "zeppelin");
    }),
    ("header-avatar", |s| {
        solid(s, Route::Home);
        let entries = bar::profile_entries();
        s.menus.show(bar::PROFILE_MENU, &entries);
    }),
    ("header-inbox", |s| {
        solid(s, Route::Home);
        super::inbox::sample(s);
        s.menus.show(bar::BELL_MENU, &[]);
    }),
    ("header-bell", |s| {
        solid(s, Route::Home);
        s.menus.show(bar::BELL_MENU, &[]);
    }),
];

fn solid(s: &mut State, route: Route) {
    s.enter_demo();
    s.route = route;
    s.debug_view = Some(solid_page);
}

/// Home over its hero, as the folded menu shows on the board.
fn solid_over(s: &mut State) {
    s.enter_demo();
    s.debug_view = Some(over_art);
}

/// Text in the field with the jump list open, as a user who just typed it sees it.
fn typed(s: &mut State, words: &str) {
    s.search = TextEdit::new(words);
    s.search.focused = true;
    s.shell.search_open = true;
    s.shell.jump = true;
}

/// A page of posters under a solid bar.
fn solid_page(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let m = margin(cx.window_width());
    let title = match &s.route {
        Route::Library(id) => s
            .catalog
            .library(id)
            .map_or("Library".to_owned(), |l| l.name.clone()),
        _ => "Home".to_owned(),
    };
    let body = col()
        .w_full()
        .px(m)
        .pt(space::S5)
        .pb(space::S7)
        .gap(space::S5)
        .child(text(title).font(font::HEAD_L).color(t.fg))
        .child(posters(t, 0))
        .child(posters(t, 7));
    super::page(s, t, cx, Page::new(body))
}

/// A wrapping row of sample posters.
fn posters(t: &Theme, from: usize) -> El {
    const TITLES: &[&str] = &[
        "Salt Road",
        "Nachtzug",
        "Orbit Nine",
        "Glashaus",
        "Paper Tigers",
        "Kaltes Wasser",
        "Feldweg",
        "Marrow",
        "Tidewater",
        "Ember Station",
        "Low Tide Club",
        "Die Wache",
        "The Quiet Mile",
        "Moorlicht",
    ];
    row()
        .gap(space::S4)
        .flex_wrap()
        .children(TITLES.iter().skip(from).take(7).map(|title| {
            el().size(136.0, 204.0)
                .clip_rounded(radius::R2)
                .child(Picture::poster(title).el(t, 136.0, 204.0))
                .a11y_hidden()
        }))
}

/// Home's shape: a hero picture under a clear bar, then shelves, tall enough to scroll.
fn over_art(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let w = cx.window_width();
    let m = margin(w);
    let compact = w < crate::theme::tok::size::COMPACT_BELOW;
    let hero_h = if compact { 320.0 } else { 400.0 };
    let hero = el()
        .w_full()
        .h(hero_h)
        .clip_rounded(0.0)
        .child(
            Picture::still("Tidewater")
                .scene(0)
                .el(t, w, hero_h)
                .absolute(0.0, 0.0),
        )
        .child(art::scrim::home_hero(t, w, hero_h).absolute(0.0, 0.0))
        .child(
            col()
                .absolute(m, if compact { 60.0 } else { 64.0 })
                .gap(space::S2)
                .child(
                    text("Tidewater")
                        .font(if compact {
                            font::DISPLAY_L
                        } else {
                            font::DISPLAY_XL
                        })
                        .color(t.hero().fg),
                )
                .child(
                    text("Season 2, episode 7  The Breakwater")
                        .font(font::HEAD_S)
                        .color(t.hero().fg_2),
                ),
        )
        .a11y_hidden();
    let body = col()
        .w_full()
        .pb(space::S7)
        .gap(space::S6)
        .child(hero)
        .child(shelf(t, m, "Recently added in Movies", 0))
        .child(shelf(t, m, "Series", 7))
        .child(shelf(t, m, "More to watch", 3))
        .child(shelf(t, m, "Because you watched Nachtzug", 5));
    super::page(
        s,
        t,
        cx,
        Page::new(body).chrome(Chrome::OverArt).hero(hero_h),
    )
}

fn shelf(t: &Theme, m: f32, title: &str, from: usize) -> El {
    col()
        .px(m)
        .gap(space::S3)
        .child(text(title.to_owned()).font(font::HEAD_M).color(t.fg))
        .child(posters(t, from))
}

/// Sign in's shape: a picture on the left and a panel on the right, under the bare bar.
fn bare(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let panel_w = if w < 960.0 { w * 0.5 } else { 480.0 };
    let art_w = w - panel_w;
    let body = row()
        .w_full()
        .h(h)
        .child(
            el().w(art_w)
                .h(h)
                .clip_rounded(0.0)
                .child(Picture::still("login harbour").scene(3).el(t, art_w, h))
                .child(art::scrim::sign_in(t, art_w, h).absolute(0.0, 0.0))
                .a11y_hidden(),
        )
        .child(
            col()
                .w(panel_w)
                .h(h)
                .fill(t.bg)
                .justify_center()
                .px(space::S6)
                .gap(space::S2)
                .child(text("Sign in").font(font::HEAD_L).color(t.fg))
                .child(text("media.example.org").font(font::BODY).color(t.fg_3)),
        );
    super::page(s, t, cx, Page::new(body).chrome(Chrome::Bare))
}
