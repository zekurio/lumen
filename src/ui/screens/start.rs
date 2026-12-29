//! Server onboarding and sign-in share a calm halftone backdrop and a centred card.

use rune::{Cx, El, InputMode, ScrollSpec, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};

use super::signin;
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::kit::controls::TextField;
use crate::ui::kit::{self, Button, button::Size};
use crate::ui::shell::{self, Chrome, Page};
use crate::ui::{art, font, icons};

const CARD_WIDTH: f32 = 420.0;
const INPUT: &str = "signin-address-input";

pub(super) fn backdrop(s: &State, t: &Theme) -> El {
    let page = &s.screens.signin;
    let ground = if let Some(pixels) = page.branding.pixels() {
        el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
            .a11y_hidden()
            .inert()
            .fill(t.bg)
            .child(
                el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
                    .key("signin-background")
                    .pixels_fit(&pixels, SurfaceFit::Fill),
            )
            .child(
                el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
                    .fill(t.bg.alpha(if t.dark { 0.68 } else { 0.52 })),
            )
    } else if page.reconnect_until.is_some() {
        // Don't flash the halftone while discovering a server or going straight to Home.
        el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
            .inert()
            .a11y_hidden()
    } else {
        art::halftone::backdrop(t).key("signin-halftone").inert()
    };
    if t.tv {
        // On a television the words stand on the picture without a card.
        ground.child(
            el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .fill(t.bg.alpha(0.82)),
        )
    } else {
        ground
    }
}

pub(super) fn heading_style(short: bool) -> TextStyle {
    if short { font::HEAD_M } else { font::HEAD_L }
}

/// The field for the server's address.
pub(super) fn address_field(page: &signin::Screen) -> TextField<'_> {
    TextField::new("signin-address", tr("start.address"), &page.address, |s| {
        &mut s.screens.signin.address
    })
    .placeholder("media.example.org")
    .input_mode(InputMode::Url)
    .disabled(page.busy)
    .action(tr("start.connect"))
    .on_change(|s, _| {
        s.screens.signin.missing.address = false;
        s.screens.signin.problem = None;
    })
    .on_submit(signin::submit)
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    if let Some(until) = s.screens.signin.reconnect_until {
        let quiet = cx.wall_time() < until;
        if quiet {
            cx.wake_at_wall_time(until);
        }
        if quiet || s.server.is_none() {
            return reconnecting(s, t, cx, quiet);
        }
    }
    if t.tv {
        return signin::tv(s, t, cx);
    }
    let (w, h) = cx.window_size();
    let insets = cx.chrome_insets();
    let m = shell::margin(w);
    let top = size::HEADER + insets.top;
    let short = h < 460.;

    let mut card = col()
        .key("signin-card")
        .w_full()
        .max_w(CARD_WIDTH)
        .px(if short { 18. } else { 28. })
        .py(if short { 14. } else { 28. })
        .radius(radius::R4)
        .fill(t.surface_1)
        .border(1.0, t.line_2)
        .child(match &s.server {
            None => address(s, t, short),
            Some(server) => signin::form(s, t, cx, server, short),
        });
    if let Err(why) = &s.engine {
        card = card.child(
            row()
                .key("engine")
                .role("alert")
                .w_full()
                .mt(space::S3)
                .gap(space::S2)
                .items_start()
                .child(icon(&icons::INFO, 16.).color(t.danger).a11y_hidden())
                .child(
                    text(trf!("start.no_player", why))
                        .font(font::SMALL)
                        .color(t.danger)
                        .wrap()
                        .shrink(),
                ),
        );
    }

    let inner = col()
        .w_full()
        .min_h((h - top).max(0.))
        .px(m)
        .center()
        .pb(if short { space::S1 } else { size::HEADER })
        .child(kit::pop_shadow(card, t));

    let body = col()
        .key(if s.server.is_none() {
            "start"
        } else {
            "signin"
        })
        .w(w)
        .h(h)
        .fill(t.bg)
        .child(backdrop(s, t))
        .child(
            col()
                .key("signin-panel")
                .w_full()
                .mt(top)
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(inner),
        );
    shell::page(s, t, cx, Page::new(body).chrome(Chrome::Bare).own_scroll())
}

fn reconnecting(s: &State, t: &Theme, cx: &mut Cx<State>, quiet: bool) -> El {
    let mut body = col()
        .key("signin-reconnecting")
        .w_full()
        .h_full()
        .center()
        .gap(space::S4)
        .fill(t.bg)
        .child(backdrop(s, t));
    if !quiet {
        body = body
            .child(
                text(tr("start.connecting"))
                    .role("status")
                    .font(font::STRONG)
                    .color(t.fg),
            )
            .child(
                Button::new(tr("common.cancel"))
                    .build(t)
                    .key("signin-back")
                    .on_mount(|s: &mut State, tx: &mut Tx| tx.focus("signin-back", s.tv_mode()))
                    .on_press(signin::cancel_connect),
            );
    }
    shell::page(s, t, cx, Page::new(body).chrome(Chrome::Bare).own_scroll())
}

fn address(s: &State, t: &Theme, short: bool) -> El {
    let page = &s.screens.signin;
    let busy = page.busy;
    let error = if page.missing.address {
        Some(tr("start.address_missing"))
    } else {
        page.problem.as_deref()
    };
    let field_h = if short { 38. } else { 42. };
    let action_size = if short { Size::Md } else { Size::Lg };

    let mut input =
        address_field(page)
            .height(field_h)
            .build(t)
            .on_mount(|s: &mut State, tx: &mut Tx| {
                if !s.screens.signin.busy {
                    tx.focus(INPUT, false);
                }
            });
    if error.is_some() && !busy {
        input = input.border(1., t.danger);
    }

    // While it connects, the status takes the label's place, so that nothing moves.
    let label = if busy {
        text(tr("start.connecting")).role("status")
    } else {
        text(tr("start.address")).a11y_hidden()
    };
    let field = col()
        .w_full()
        .gap(6.)
        .child(label.font(font::STRONG).color(t.fg_2))
        .child(input);

    let action = if busy {
        Button::new(tr("common.cancel"))
            .size(action_size)
            .ghost()
            .build(t)
            .w_full()
            .key("signin-back")
            .on_press(signin::cancel_connect)
    } else {
        Button::new(tr("start.connect"))
            .size(action_size)
            .primary()
            .build(t)
            .w_full()
            .key("signin-submit")
            .on_press(signin::submit)
    };

    let mut form = col()
        .w_full()
        .key("signin-address-form")
        .child(
            text(trf!("start.title", backend = s.connection.backend.name()))
                .key("signin-address-heading")
                .font(heading_style(short))
                .wrap()
                .color(t.fg)
                .role("heading"),
        )
        .child(field.mt(if short { space::S3 } else { space::S4 }));
    if let Some(note) = error.filter(|_| !busy) {
        form = form.child(signin::problem_note(t, note).mt(space::S3).mb(0.));
    }
    form.child(action.mt(if short { space::S3 } else { space::S4 }))
}
