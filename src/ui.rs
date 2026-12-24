//! The window. [`view`] resolves the theme once a frame and hands it to the page the route
//! names. Toasts sit above every page.

#[allow(dead_code, unused_imports)]
pub mod art;
#[allow(dead_code, unused_imports)]
pub mod font;
#[allow(dead_code, unused_imports)]
pub mod icons;
#[allow(dead_code, unused_imports)]
pub mod kit;
pub mod picture;
pub mod screens;
pub mod shell;
pub mod tv;

use rune::{Cx, El, col};

use crate::app::State;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    tv::configure(s, cx);
    let full = cx.is_full_screen();
    s.fullscreen.set(full);
    s.menu.sync(s, full);
    s.system_dark.set(cx.system_dark());
    let mut t = s.theme(cx.system_dark());
    t.scale = cx.env().scale;
    // Rune normally reserves Return for a window's default button. Lumen
    // follows the visible focus, including in the sign-in flow and library.
    cx.press_on_return();
    cx.foreground(t.fg);
    cx.focus_ring(if s.tv_mode() { 3. } else { 2. }, 2., t.accent_text);
    cx.help_look(kit::overlay::help_look(&t));
    let page = screens::view(s, &t, cx);
    let toasts =
        kit::overlay::toast::layer(&t, &s.toasts, |s: &mut State| &mut s.toasts, |_, _, _| {});
    let mut root = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(t.bg)
        .child(page.grow(1.0).min_h(0.0))
        .children(
            s.screens
                .party
                .open
                .then(|| screens::party::dialog(s, &t, cx.window_height())),
        )
        .children(toasts)
        .children(tv::keyboard(s, &t, cx))
        .on_key_preview(tv::preview);
    if s.tv_mode() && (!matches!(s.route, crate::app::Route::Player(_)) || s.screens.party.open) {
        root = root.directional_focus();
    }
    root
}
