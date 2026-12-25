//! One module per page. Each exposes the same four things:
//!
//! - `pub struct Screen`: what the page keeps between frames. `State::screens` holds one.
//! - `pub fn view(s, t, cx) -> El`: the page, window-sized.
//! - `pub fn on_key(s, key, tx) -> bool`: keys no focused control took while the page is open.
//! - `pub fn poll(s, now, tx) -> bool`: the page's turn between frames. True when it changed
//!   something.

use rune::{Cx, El, KeyEvent, Tx};

use crate::app::{Route, State};
use crate::i18n::tr;
use crate::theme::Theme;

pub mod start;

pub(super) mod cards;
pub mod detail;
pub mod home;
pub mod inbox;
pub mod library;
pub mod party;
pub mod requests;
pub mod search;
pub mod settings;
pub mod signin;
pub mod watch;

/// What each page keeps between frames.
#[derive(Default)]
pub struct Screens {
    pub detail: detail::Screen,
    pub home: home::Screen,
    pub inbox: inbox::Screen,
    pub library: library::Screen,
    pub requests: requests::Screen,
    pub search: search::Screen,
    pub settings: settings::Screen,
    pub signin: signin::Screen,
    pub watch: watch::Screen,
    pub party: party::Party,
    /// File searches and editable input stay separate from the cloned playback snapshot.
    pub subtitles: watch::Finder,
}

/// The page the route names.
pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    if let Some(state) = crate::app::online::page_state(s) {
        use crate::theme::tok::{size, space};
        use crate::ui::{font, kit, shell};
        let mut body = rune::col()
            .w_full()
            .min_h(cx.window_height() - size::HEADER)
            .center()
            .gap(space::S4);
        if state.is_ok() && s.tv_mode() {
            // The next control would be the sidebar's, which opens over the page.
            cx.no_focus_rescue();
        }
        body = match state {
            Ok(()) => body
                .key("page-loading")
                .role("status")
                // Most pages arrive within a blink. A mark that only shows for that long is a flicker.
                .child(
                    kit::brand::loader(t, cx, 28.)
                        .animated_changes()
                        .transition(rune::Transition::opacity())
                        .enter_delay(0.3),
                ),
            Err(message) => {
                let retry = kit::Button::new(tr("common.try_again"))
                    .primary()
                    .build(t)
                    .key("page-retry")
                    .on_press(crate::app::online::retry);
                body.key("page-error")
                    .role("alert")
                    .child(
                        rune::text(message.to_owned())
                            .wrap()
                            .max_w(520.)
                            .color(t.fg)
                            .font(font::BODY),
                    )
                    .child(retry)
                    // It is all a remote can press here.
                    .on_mount(|s: &mut State, tx: &mut Tx| {
                        if super::tv::can_enter(s) {
                            tx.focus("page-retry", true);
                        }
                    })
            }
        };
        let mut page = shell::Page::new(body).loading();
        if state.is_ok() && matches!(s.route, Route::Home | Route::Detail(_)) {
            // The header is clear from the start, as it will be over the hero.
            page = page.chrome(shell::Chrome::OverArt);
        }
        return shell::page(s, t, cx, page);
    }
    match &s.route {
        Route::Start | Route::SignIn => start::view(s, t, cx),
        Route::Home => home::view(s, t, cx),
        Route::Library(_) => library::view(s, t, cx),
        Route::Person(id) => detail::person(s, t, cx, id),
        Route::Detail(_) => detail::view(s, t, cx),
        Route::Player(_) => watch::view(s, t, cx),
        Route::Settings(_) => settings::view(s, t, cx),
        Route::Search => search::view(s, t, cx),
        Route::Inbox => inbox::view(s, t, cx),
        Route::Requests => requests::hub::view(s, t, cx),
        Route::MyRequests => requests::mine::view(s, t, cx),
        Route::RequestList(list) => requests::list::view(s, t, cx, list),
        Route::Request(media, id) => requests::title::view(s, t, cx, *media, *id),
    }
}

/// Keys no focused control took, for the open page.
pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    match &s.route {
        Route::Start | Route::SignIn => signin::on_key(s, key, tx),
        Route::Home => home::on_key(s, key, tx),
        Route::Library(_) => library::on_key(s, key, tx),
        Route::Detail(_) | Route::Person(_) => detail::on_key(s, key, tx),
        Route::Player(_) => watch::on_key(s, key, tx),
        Route::Settings(_) => settings::on_key(s, key),
        Route::Search | Route::Inbox => false,
        Route::Requests | Route::MyRequests | Route::RequestList(_) | Route::Request(..) => {
            requests::on_key(s, key, tx)
        }
    }
}

/// The open page's turn between frames.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let changed = watch::retire_finished(s, tx);
    changed
        | match &s.route {
            Route::SignIn => signin::poll(s, now, tx),
            Route::Home => home::poll(s, now, tx),
            Route::Library(_) => library::poll(s, now, tx),
            Route::Detail(_) | Route::Person(_) => detail::poll(s, now, tx),
            Route::Player(_) => watch::poll(s, now, tx),
            Route::Settings(_) => settings::poll(s, now, tx),
            Route::Inbox => {
                inbox::poll(s, tx);
                false
            }
            Route::Requests => requests::poll_hub(s),
            Route::Request(..) => requests::poll(s),
            _ => false,
        }
}
