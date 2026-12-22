//! The forms shown in place of the server field after discovery.

use rune::{Cx, El, Span, col, icon, rich, row, spacer, text};

use crate::app::{Server, Session, State};
use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::kit::controls::{Avatar, AvatarLook, TextField};
use crate::ui::kit::{self, Button, brand, button::Size};
use crate::ui::{font, icons};

const LABEL: rune::TextStyle = rune::TextStyle {
    weight: 550.0,
    ..font::BODY
};

pub fn form(s: &State, t: &Theme, cx: &mut Cx<State>, server: &Server, short: bool) -> El {
    let host = server.host();
    let (w, h) = cx.window_size();
    let compact = w < 900. || h < 570.;
    let body = if short { font::BODY } else { font::BODY_L };
    let primary = if compact { Size::Lg } else { Size::Xl };
    let page = &s.screens.signin;
    let busy = page.busy;
    let heading = |pairing: bool| {
        let title = if pairing {
            tr("signin.approve").to_owned()
        } else {
            trf!("signin.title", server = server.name)
        };
        let mut block = col().w_full().child(
            text(title)
                .key("signin-server-name")
                .font(crate::ui::screens::start::heading_style(cx))
                .color(t.on_ink)
                .wrap()
                .role("heading"),
        );
        if !pairing && !server.login_subtitle.is_empty() {
            block = block.child(
                text(server.login_subtitle.clone())
                    .font(body)
                    .color(t.on_ink_2)
                    .wrap()
                    .mt(if short { space::S1 } else { space::S2 }),
            );
        }
        block
    };
    let account = !page.profiles.is_empty()
        || s.client
            .as_ref()
            .is_some_and(crate::backend::Client::signed_in);
    let mut addr = row()
        .key("signin-current-server")
        .child(icon(&icons::SERVER, 16.).color(t.on_ink_2).a11y_hidden())
        .w_full()
        .gap(space::S2)
        .items_center()
        .mt(if short { space::S1 } else { space::S3 })
        .mb(if short { space::S2 } else { space::S5 })
        .child(
            text(
                if account && !server.name.is_empty() && server.name != host {
                    format!("{} · {host}", server.name)
                } else {
                    host.to_owned()
                },
            )
            .font(body)
            .color(t.on_ink)
            .truncate()
            .shrink()
            .key("signin-host"),
        )
        .child(spacer());
    if !account {
        addr = addr.child(
            link(t, tr("common.change_server"))
                .key("signin-change-server")
                .on_press(|s: &mut State| super::leave(s)),
        );
    } else {
        return profiles(s, t, cx, addr, short);
    }
    let pairing = matches!(&s.session, Session::Pairing(_));
    if page.browser_only || pairing {
        let mut form = col()
            .w_full()
            .key(if pairing {
                "signin-device-form"
            } else {
                "signin-browser-form"
            })
            .child(heading(pairing))
            .child(addr);
        if let Some(problem) = &page.problem {
            form = form.child(problem_note(t, problem));
        }
        if pairing {
            return form.child(alternative(s, t, host, busy, short));
        }
        let label = page
            .provider
            .as_deref()
            .map(|name| trf!("signin.continue_with", provider = name))
            .unwrap_or_else(|| tr("signin.with_browser").into());
        return form
            .child(
                text(tr("signin.approve_help"))
                    .font(if compact { font::BODY } else { font::BODY_L })
                    .color(t.fg_2)
                    .wrap()
                    .mb(space::S4),
            )
            .child(
                Button::new(if busy {
                    tr("signin.connecting")
                } else {
                    &label
                })
                .primary()
                .size(primary)
                .disabled(busy)
                .build(t)
                .w_full()
                .key("signin-browser")
                .on_mount(|s: &mut State, tx: &mut rune::Tx| {
                    if !s.screens.signin.busy {
                        tx.focus("signin-browser", false);
                    }
                })
                .on_press(|s: &mut State, tx: &mut rune::Tx| super::start(s, tx, true)),
            )
            .child(alternative(s, t, host, busy, short));
    }

    let name = TextField::new("signin-name", tr("signin.username"), &page.name, |s| {
        &mut s.screens.signin.name
    })
    .height(if short { 40. } else { 44. })
    .disabled(busy)
    .on_change(|s, _| s.screens.signin.missing.name = false)
    .on_submit(super::submit);
    let password = TextField::new(
        "signin-password",
        tr("signin.password"),
        &page.password,
        |s| &mut s.screens.signin.password,
    )
    .secret(true)
    .height(if short { 40. } else { 44. })
    .disabled(busy)
    .on_change(|s, _| s.screens.signin.missing.password = false)
    .on_submit(super::submit);

    let mut form = col()
        .w_full()
        .key("signin-form")
        .on_mount(|s: &mut State, tx: &mut rune::Tx| {
            if !s.screens.signin.busy {
                tx.focus("signin-name-input", false);
            }
        })
        .child(heading(false))
        .child(addr)
        .child(field(
            t,
            tr("signin.username"),
            name,
            page.missing.name.then_some(tr("signin.username_missing")),
            short,
        ))
        .child(field(
            t,
            tr("signin.password"),
            password,
            page.missing
                .password
                .then_some(tr("signin.password_missing")),
            short,
        ));
    if let Some(problem) = &page.problem {
        form = form.child(problem_note(t, problem));
    }
    form = form.child(submit_button(
        t,
        cx,
        tr("common.sign_in"),
        tr("signin.busy"),
        busy,
    ));
    form = form.child(alternative(s, t, host, busy, short));
    if s.is_demo() {
        form = form.child(sample_note(t));
    }
    form
}

fn profiles(s: &State, t: &Theme, cx: &mut Cx<State>, addr: El, short: bool) -> El {
    let page = &s.screens.signin;
    let title = page
        .locked
        .as_ref()
        .map(|p| trf!("signin.unlock_name", name = p.name))
        .unwrap_or_else(|| tr("signin.who").into());
    let mut heading = row().w_full().gap(space::S3).items_center();
    if let Some(profile) = &page.locked {
        heading = heading.child(
            Avatar::profile(profile, s.artwork.as_ref())
                .look(AvatarLook::OnArt)
                .build(t)
                .a11y_hidden(),
        );
    }
    let mut form = col()
        .w_full()
        .key(if page.locked.is_some() {
            "signin-pin-form"
        } else {
            "signin-profiles"
        })
        .child(
            heading.child(
                text(title)
                    .font(if short {
                        font::DISPLAY_S
                    } else {
                        font::DISPLAY_M
                    })
                    .color(t.fg)
                    .shrink()
                    .wrap()
                    .role("heading"),
            ),
        )
        .child(addr);
    if let Some(problem) = &page.problem {
        form = form.child(problem_note(t, problem));
    }
    if page.locked.is_some() {
        let pin = TextField::new("signin-pin", tr("signin.profile_pin"), &page.pin, |s| {
            &mut s.screens.signin.pin
        })
        .secret(true)
        .height(44.0)
        .placeholder(tr("signin.pin"))
        .disabled(page.busy)
        .on_submit(super::submit);
        form = form
            .child(
                field(t, tr("signin.profile_pin"), pin, None, short).on_mount(
                    |_: &mut State, tx: &mut rune::Tx| {
                        tx.focus("signin-pin-input", false);
                    },
                ),
            )
            .child(submit_button(
                t,
                cx,
                tr("signin.unlock"),
                tr("signin.unlocking"),
                page.busy,
            ));
        if page.profiles.len() > 1 {
            form = form.child(
                Button::new(tr("signin.other_profile"))
                    .quiet()
                    .disabled(page.busy)
                    .build(t)
                    .key("signin-profiles-back")
                    .w_full()
                    .mt(space::S2)
                    .on_press(|s: &mut State| {
                        let page = &mut s.screens.signin;
                        page.pin = Default::default();
                        page.locked = None;
                        page.problem = None;
                    }),
            );
        }
    } else if page.profiles.is_empty() {
        form = form.child(submit_button(
            t,
            cx,
            tr("common.try_again"),
            tr("signin.loading_profiles"),
            page.busy,
        ));
    } else {
        for p in &page.profiles {
            let id = p.id.clone();
            let mut choice = row()
                .w_full()
                .h(if short { 44. } else { 56. })
                .gap(space::S3)
                .pl(space::S2)
                .pr(space::S4)
                .items_center()
                .role("button")
                .label(p.name.clone())
                .fill(t.on_ink.alpha(0.10))
                .radius(radius::R3)
                .hover_fill(t.on_ink.alpha(0.20))
                .focusable(true)
                .disabled(page.busy)
                .child(
                    Avatar::profile(p, s.artwork.as_ref())
                        .build(t)
                        .a11y_hidden(),
                )
                .child(
                    text(p.name.clone())
                        .font(font::STRONG)
                        .color(t.on_ink)
                        .truncate()
                        .grow(1.)
                        .shrink(),
                );
            if p.has_pin {
                choice = choice.child(
                    icon(&icons::LOCK, 18.)
                        .color(t.on_ink_2)
                        .label(tr("signin.pin_required")),
                );
            }
            form = form.child(
                kit::focus_ring(choice, t)
                    .mb(if short { space::S1 } else { space::S2 })
                    .key(format!("signin-profile-{id}"))
                    .on_press(move |s: &mut State| super::select(s, &id)),
            );
        }
    }
    form.child(
        Button::new(tr("common.sign_out"))
            .quiet()
            .build(t)
            .key("signin-sign-out")
            .w_full()
            .mt(if short { space::S1 } else { space::S4 })
            .on_press(|s: &mut State| s.sign_out()),
    )
}

/// Keep labels visible after typing. In short windows they move to the
/// left of the input, saving both lines for the submit action.
fn field(
    t: &Theme,
    label: &'static str,
    field: TextField<'_>,
    error: Option<&'static str>,
    short: bool,
) -> El {
    let label = text(label).font(LABEL).color(t.fg_2).a11y_hidden();
    let mut built = field.build(t);
    if error.is_some() {
        built = built.border(1., t.danger);
    }
    let mut pair = if short {
        row()
            .w_full()
            .items_center()
            .gap(space::S2)
            .child(label.w(76.))
            .child(built)
    } else {
        col().w_full().gap(6.).child(label).child(built)
    };
    if let Some(message) = error {
        pair = col().w_full().gap(6.).child(pair).child(
            row()
                .gap(6.)
                .items_center()
                .role("alert")
                .child(icon(&icons::INFO, 16.).color(t.danger).a11y_hidden())
                .child(text(message).font(font::BODY).color(t.on_ink)),
        );
    }
    pair.mb(if short { space::S2 } else { 14. })
}

/// The primary button, full width. While busy it waits, with the loader beside its label.
fn submit_button(
    t: &Theme,
    cx: &mut Cx<State>,
    label: &'static str,
    busy_label: &'static str,
    busy: bool,
) -> El {
    let button = if busy {
        Button::new(busy_label)
            .primary()
            .lg()
            .disabled(true)
            .build(t)
            .child(brand::loader(t, cx, 14.0))
    } else {
        Button::new(label)
            .primary()
            .lg()
            .build(t)
            .on_press(super::submit)
    };
    button.key("signin-submit").w_full().mt(4.0)
}

/// What went wrong, and what to do instead.
pub(in crate::ui::screens) fn problem_note(t: &Theme, problem: &str) -> El {
    row()
        .key("signin-problem")
        .role("alert")
        .w_full()
        .gap(10.0)
        .items_start()
        .px(space::S3)
        .py(space::S2)
        .mb(space::S2)
        .radius(radius::R3)
        .fill(t.ink.alpha(0.80))
        .border(1.0, t.danger.alpha(0.35))
        .child(icon(&icons::INFO, 16.0).color(t.danger).a11y_hidden())
        .child(
            text(problem.to_owned())
                .font(font::BODY)
                .color(t.on_ink)
                .wrap()
                .shrink(),
        )
}

/// The line under the button in the sample.
fn sample_note(t: &Theme) -> El {
    row()
        .key("signin-sample-note")
        .w_full()
        .gap(6.0)
        .items_center()
        .justify_center()
        .mt(space::S2)
        .child(icon(&icons::INFO, 14.0).color(t.fg_3).a11y_hidden())
        .child(
            text(tr("signin.demo"))
                .font(font::SMALL)
                .color(t.fg_3)
                .wrap()
                .shrink(),
        )
}

/// Below the rule: the pairing code, or the button that asks for one. `.si-alt`.
fn alternative(s: &State, t: &Theme, host: &str, busy: bool, short: bool) -> El {
    let content = match &s.session {
        Session::Pairing(pairing) => {
            let mut section = col()
                .w_full()
                .gap(if short { space::S2 } else { space::S3 })
                .child(code(
                    t,
                    &pairing.user_code,
                    verification_address(&pairing.verification_uri, host),
                ));
            if let Some(pending) = &s.screens.signin.pending {
                section = section.child(
                    text(if pending.opened {
                        tr("signin.waiting")
                    } else {
                        tr("signin.check_code")
                    })
                    .key("signin-approval-status")
                    .role("status")
                    .font(font::BODY)
                    .color(t.fg_2)
                    .wrap(),
                );
                section = section.child(
                    Button::new(tr("signin.open_browser"))
                        .primary()
                        .lg()
                        .build(t)
                        .key("signin-open")
                        .w_full()
                        .on_press(super::open_browser),
                );
            }
            let copy = Button::new(tr("signin.copy_code"))
                .ghost()
                .icon(&icons::COPY)
                .build(t)
                .key("signin-copy-code")
                .on_press(super::copy_code);
            let cancel = Button::new(tr("common.cancel"))
                .quiet()
                .build(t)
                .key("signin-cancel")
                .on_press(super::cancel_code);
            if short {
                section.child(
                    row()
                        .gap(space::S2)
                        .w_full()
                        .child(copy.grow(1.))
                        .child(cancel),
                )
            } else {
                section.child(copy.w_full()).child(cancel.w_full())
            }
        }
        _ => {
            let button = Button::new(tr("signin.with_code"))
                .lg()
                .ghost()
                .disabled(busy)
                .build(t)
                .key("signin-use-code")
                .w_full();
            if busy {
                button
            } else {
                button.on_press(super::start_pairing)
            }
        }
    };
    col()
        .w_full()
        .mt(if short { space::S2 } else { space::S3 })
        .child(content)
}

/// The pairing code, where to enter it and a button that copies it. `.si-code`.
fn code(t: &Theme, digits: &str, host: &str) -> El {
    let how = trf!("signin.enter_code", host);
    let at = how.find(host).unwrap_or(0);
    let how = rich(
        how.clone(),
        vec![Span::new(at, at + host.len()).weight(650.0).color(t.fg)],
    )
    .font(font::SMALL)
    .color(t.fg_3)
    .wrap()
    .grow(1.0)
    .shrink()
    .key("signin-code-how");
    row()
        .key("signin-code")
        .w_full()
        .gap(14.0)
        .items_center()
        .px(14.0)
        .py(space::S3)
        .radius(radius::R3)
        .fill(t.surface_1)
        .border(1.0, t.line)
        .child(
            text(spaced(digits))
                .font(font::num(rune::TextStyle {
                    size: 30.0,
                    line_height: 30.0,
                    weight: 750.0,
                    tracking: 1.2,
                    ..font::DISPLAY_S
                }))
                .color(t.fg)
                .key("signin-code-digits"),
        )
        .child(how)
}

/// Eight digits as four and four.
fn spaced(digits: &str) -> String {
    let chars: Vec<char> = digits.chars().collect();
    if chars.len() == 8 {
        let (a, b) = chars.split_at(4);
        format!(
            "{} {}",
            a.iter().collect::<String>(),
            b.iter().collect::<String>()
        )
    } else {
        digits.to_owned()
    }
}

/// Keep the activation path visible for manual sign-in on another device.
fn verification_address<'a>(uri: &'a str, fallback: &'a str) -> &'a str {
    let destination = uri.strip_prefix("https://").unwrap_or(uri);
    let address = destination.split(['?', '#']).next().unwrap_or("");
    if address.is_empty() {
        fallback
    } else {
        address
    }
}

/// Accent text that does something. `.si-addr a`.
fn link(t: &Theme, label: &'static str) -> El {
    let el = text(label)
        .font(font::STRONG)
        .color(t.accent_text)
        .hover_group()
        .group_color(t.fg)
        .role("link")
        .label(label)
        .focusable(true)
        .radius(radius::R1);
    kit::focus_ring(el, t)
}
