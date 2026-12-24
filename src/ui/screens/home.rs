//! Home: the hero and the shelves the server sends.

mod empty;
mod hero;
mod layout;
pub mod shelves;

use rune::{Cx, El, KeyEvent, Tx, col};

use crate::app::State;
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::shell::{self, Chrome, Page};

use layout::Metrics;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen;

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let w = shell::content_width(s, cx);
    let h = cx.window_height();
    let m = Metrics::on(t, w, h);
    let c = &s.catalog;
    let Some(hero) = hero::item(c) else {
        // Nothing at all to show: say so under a solid header.
        let body = empty::empty(t, m.margin, h - size::HEADER);
        return shell::page(s, t, cx, Page::new(body));
    };
    let rev = t.fingerprint() ^ c.change_seq().rotate_left(17);
    let hero_id = hero.id.clone();
    let body = col()
        .key("home")
        .w_full()
        .pb(space::S7)
        .child(
            col()
                .w_full()
                .fill(t.hero().bg)
                .pb(m.section_gap)
                .child(hero::art(s, hero, t, &m, rev))
                .child(hero::copy(s, hero, t, &m, rev, cx)),
        )
        .children(shelves::shelves(s, Some(&hero_id), t, &m, rev, cx));
    let menus = hero::menu(s, t);
    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .chrome(Chrome::OverArt)
            .hero(m.hero_h)
            .overlays(menus),
    )
}

/// Where the remote starts on a television.
pub fn enter(s: &State, tx: &mut Tx) {
    let start = if hero::item(&s.catalog).is_some() {
        "home-hero-actions"
    } else {
        "home-empty"
    };
    tx.focus(start, true);
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(_s: &mut State, _key: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// The page's turn between frames. True when it changed something.
pub fn poll(_s: &mut State, _now: f64, _tx: &mut Tx) -> bool {
    false
}
