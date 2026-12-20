//! What the sign-in page draws. `.si` in `design/kit.css`.
//!
//! A wide window splits in two: the server's picture and name on the left, the panel with the
//! form on the right, 480 wide. A small window stacks them: a band of the picture with the
//! server's name, then the form, and the page scrolls.

use rune::{Cx, El, ScrollSpec, Span, col, el, icon, rich, row, spacer, text};

use crate::app::{Session, State};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::kit::controls::TextField;
use crate::ui::kit::{self, Button, brand};
use crate::ui::picture::Picture;
use crate::ui::shell::{self, Chrome, Page};
use crate::ui::{art, font, icons};

/// The panel beside the picture. `.si-panel`.
const PANEL: f32 = 480.0;
/// The panel's side padding.
const PANEL_PAD: f32 = 64.0;
/// The window must be at least this wide and tall for the two halves.
const SPLIT_W: f32 = 880.0;
const SPLIT_H: f32 = 540.0;
/// The picture band above the form in a small window.
const BAND_H: f32 = 168.0;
/// The form never grows wider than this in a small window.
const FORM_MAX: f32 = 400.0;
/// Field names and the line above the server's name: 13 at 500. `.si-lbl`.
const LABEL: rune::TextStyle = rune::TextStyle {
    weight: 500.0,
    ..font::SMALL
};

pub fn page(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let body = if w >= SPLIT_W && h >= SPLIT_H {
        split(s, t, cx, w, h)
    } else {
        stacked(s, t, cx, w)
    };
    shell::page(s, t, cx, Page::new(body.key("signin")).chrome(Chrome::Bare))
}

/// Two halves, window high.
fn split(s: &State, t: &Theme, cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let art_w = w - PANEL;
    let art = picture(s, t, art_w, h).child(
        col()
            .w(art_w)
            .h(h)
            .px(40.0)
            .pb(40.0)
            .justify_end()
            .child(server_block(s, t, art_w - 80.0, false)),
    );
    // The form sits in the middle and the version at the foot. When an error and a pairing
    // code make the form taller than the window, the panel scrolls.
    let inner = col()
        .w_full()
        .min_h(h)
        .px(PANEL_PAD)
        .pt(size::HEADER)
        .pb(18.0)
        .child(spacer())
        .child(form(s, t, cx))
        .child(spacer())
        .child(
            text(format!("korn {}", env!("CARGO_PKG_VERSION")))
                .font(font::CAPTION)
                .color(t.fg_4)
                .mt(space::S5),
        );
    let panel = col()
        .key("signin-panel")
        .w(PANEL)
        .h(h)
        .min_h(0.0)
        .fill(t.bg)
        .border_sides([0.0, 0.0, 0.0, 1.0], t.line)
        .scroll(ScrollSpec::default())
        .child(inner);
    row().w(w).h(h).child(art).child(panel)
}

/// A picture band with the server's name, then the form. The shell scrolls it.
fn stacked(s: &State, t: &Theme, cx: &mut Cx<State>, w: f32) -> El {
    let m = shell::margin(w);
    let band = picture(s, t, w, BAND_H).child(
        col()
            .w(w)
            .h(BAND_H)
            .px(m)
            .pb(space::S4)
            .justify_end()
            .child(server_block(s, t, w - 2.0 * m, true)),
    );
    let version = text(format!("korn {}", env!("CARGO_PKG_VERSION")))
        .font(font::CAPTION)
        .color(t.fg_4)
        .mt(space::S6);
    let form = col()
        .w_full()
        .max_w(FORM_MAX)
        .self_center()
        .child(form(s, t, cx))
        .child(version);
    col()
        .w(w)
        .fill(t.bg)
        .child(band)
        .child(col().w_full().px(m).pt(space::S5).pb(space::S5).child(form))
}

/// The placeholder artwork under its scrim, `w` by `h`. Children go on top.
fn picture(s: &State, t: &Theme, w: f32, h: f32) -> El {
    let scrim = art::scrim::sign_in(t, w, h);
    let scrim = if s.appearance.grain {
        art::scrim::with_grain(scrim, w, h)
    } else {
        scrim
    };
    let mut image = Picture::still("login harbour").scene(3);
    if let Some((_, remote)) = &s.screens.signin.background {
        image.remote = Some(remote.clone());
    }
    el().w(w)
        .h(h)
        .fill(t.ink)
        .clip_rounded(0.0)
        .child(image.el(t, w, h).absolute(0.0, 0.0))
        .child(scrim.absolute(0.0, 0.0))
}

/// "You are connecting to", the server's name and its sign-in line. `.si-server`.
fn server_block(s: &State, t: &Theme, w: f32, compact: bool) -> El {
    let (from, name, line) = match &s.server {
        Some(server) => (
            "You are connecting to",
            server.name.as_str(),
            server.login_subtitle.as_str(),
        ),
        None => (
            "Korn is a client for",
            "Silo",
            "Enter your server's address to see its sign-in page.",
        ),
    };
    let long = name.chars().count() > 14;
    let display = match (compact, long) {
        (true, false) => font::DISPLAY_M,
        (true, true) => font::DISPLAY_S,
        (false, false) => font::DISPLAY_XL,
        (false, true) => font::DISPLAY_L,
    };
    let mut block = col()
        .w(w)
        .child(text(from).font(LABEL).color(t.on_ink_2).mb(6.0))
        .child(
            text(name.to_owned())
                .font(display)
                .color(t.on_ink)
                .wrap()
                .key("signin-server-name"),
        );
    if !line.is_empty() {
        block = block.child(
            text(line.to_owned())
                .font(if compact { font::BODY } else { font::BODY_L })
                .color(t.on_ink_2)
                .wrap()
                .max_w(420.0)
                .mt(if compact { 6.0 } else { 10.0 }),
        );
    }
    block
}

/// The form for whichever step the page is at.
fn form(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    match &s.server {
        Some(server) => credentials(s, t, cx, server.host()),
        None => address(s, t, cx),
    }
}

/// Name, password, the button, then the code. `.si-panel`.
fn credentials(s: &State, t: &Theme, cx: &mut Cx<State>, host: &str) -> El {
    let page = &s.screens.signin;
    let busy = page.busy;
    let addr = row()
        .key("signin-current-server")
        .w_full()
        .gap(space::S2)
        .items_center()
        .mt(6.0)
        .mb(22.0)
        .child(
            el().size(7.0, 7.0)
                .radius(radius::FULL)
                .fill(t.ok)
                .a11y_hidden(),
        )
        .child(
            text(host.to_owned())
                .font(font::BODY)
                .color(t.fg_3)
                .shrink()
                .key("signin-host"),
        )
        .child(spacer())
        .child(
            link(t, "Change server")
                .key("signin-change-server")
                .on_press(|s: &mut State| super::leave(s)),
        );

    if !page.profiles.is_empty()
        || s.client
            .as_ref()
            .is_some_and(crate::silo::Client::signed_in)
    {
        return profiles(s, t, cx, addr);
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
            .child(
                text(if pairing {
                    "Approve sign-in"
                } else {
                    "Sign in"
                })
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
            )
            .child(addr);
        if let Some(problem) = &page.problem {
            form = form.child(problem_note(t, problem));
        }
        if pairing {
            return form.child(alternative(s, t, host, busy));
        }
        let label = page
            .provider
            .as_deref()
            .map(|name| format!("Continue with {name}"))
            .unwrap_or_else(|| "Sign in with browser".into());
        return form
            .child(
                text("Approve Korn in your browser, then return to this window.")
                    .font(font::BODY)
                    .color(t.fg_2)
                    .wrap()
                    .mb(space::S4),
            )
            .child(
                Button::new(if busy { "Connecting…" } else { &label })
                    .primary()
                    .lg()
                    .disabled(busy)
                    .build(t)
                    .w_full()
                    .key("signin-browser")
                    .on_press(|s: &mut State, tx: &mut rune::Tx| super::start(s, tx, true)),
            )
            .child(alternative(s, t, host, busy));
    }

    let name = TextField::new("signin-name", "Username", &page.name, |s| {
        &mut s.screens.signin.name
    })
    .placeholder("Username")
    .height(36.0)
    .disabled(busy)
    .on_change(|s, _| s.screens.signin.missing.name = false)
    .on_submit(super::submit);
    let password = TextField::new("signin-password", "Password", &page.password, |s| {
        &mut s.screens.signin.password
    })
    .placeholder("Password")
    .secret(true)
    .height(36.0)
    .disabled(busy)
    .on_change(|s, _| s.screens.signin.missing.password = false)
    .on_submit(super::submit);

    let mut form = col()
        .w_full()
        .key("signin-form")
        .child(
            text("Sign in")
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
        )
        .child(addr)
        .child(label(t, "Username").key("signin-name-label"))
        .child(field(t, name, page.missing.name, "Enter your username."))
        .child(label(t, "Password").key("signin-password-label"))
        .child(field(
            t,
            password,
            page.missing.password,
            "Enter your password.",
        ));
    if let Some(problem) = &page.problem {
        form = form.child(problem_note(t, problem));
    }
    form = form.child(submit_button(t, cx, "Sign in", "Signing in", busy));
    if s.demo {
        form = form.child(sample_note(t));
    }
    form.child(alternative(s, t, host, busy))
}

fn profiles(s: &State, t: &Theme, cx: &mut Cx<State>, addr: El) -> El {
    let page = &s.screens.signin;
    let title = page
        .locked
        .as_ref()
        .map(|p| format!("Unlock {}", p.name))
        .unwrap_or_else(|| "Who’s watching?".into());
    let mut form = col()
        .w_full()
        .key(if page.locked.is_some() {
            "signin-pin-form"
        } else {
            "signin-profiles"
        })
        .child(
            text(title)
                .font(font::HEAD_L)
                .color(t.fg)
                .wrap()
                .role("heading"),
        )
        .child(addr);
    if let Some(problem) = &page.problem {
        form = form.child(problem_note(t, problem));
    }
    if page.locked.is_some() {
        let pin = TextField::new("signin-pin", "Profile PIN", &page.pin, |s| {
            &mut s.screens.signin.pin
        })
        .secret(true)
        .height(36.0)
        .placeholder("PIN")
        .disabled(page.busy)
        .on_submit(super::submit);
        form = form
            .child(label(t, "Profile PIN"))
            .child(pin.build(t).mb(space::S3))
            .child(submit_button(t, cx, "Unlock", "Unlocking", page.busy));
        if page.profiles.len() > 1 {
            form = form.child(
                Button::new("Choose another profile")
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
            "Try again",
            "Loading profiles",
            page.busy,
        ));
    } else {
        for p in &page.profiles {
            let id = p.id.clone();
            form = form.child(
                Button::new(&p.name)
                    .lg()
                    .icon(if p.has_pin {
                        &icons::LOCK
                    } else {
                        &icons::USER
                    })
                    .build(t)
                    .w_full()
                    .mb(space::S2)
                    .key(format!("signin-profile-{id}"))
                    .on_press(move |s: &mut State| super::select(s, &id)),
            );
        }
    }
    form.child(
        Button::new("Sign out")
            .quiet()
            .build(t)
            .key("signin-sign-out")
            .w_full()
            .mt(space::S4)
            .on_press(|s: &mut State| s.sign_out()),
    )
}

/// The address step, while korn knows no server. Built like the sign-in form.
fn address(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let page = &s.screens.signin;
    let busy = page.busy;
    let field_el = TextField::new("signin-address", "Server address", &page.address, |s| {
        &mut s.screens.signin.address
    })
    .placeholder("media.example.org")
    .height(36.0)
    .disabled(busy)
    .on_change(|s, _| s.screens.signin.missing.address = false)
    .on_submit(super::submit);
    let mut form = col()
        .w_full()
        .key("signin-address-form")
        .child(
            text("Connect to a server")
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading"),
        )
        .child(
            text("Enter the address you open Silo at in a browser.")
                .font(font::BODY)
                .color(t.fg_3)
                .wrap()
                .mt(6.0)
                .mb(22.0),
        )
        .child(label(t, "Server address"))
        .child(field(
            t,
            field_el,
            page.missing.address,
            "Enter your server's address.",
        ));
    if let Some(problem) = &page.problem {
        form = form.child(problem_note(t, problem));
    }
    form.child(submit_button(t, cx, "Continue", "Connecting", busy))
        .child(
            Button::new("Back")
                .quiet()
                .icon(&icons::ARROW_LEFT)
                .build(t)
                .key("signin-back")
                .self_center()
                .mt(space::S3)
                .on_press(|s: &mut State| super::leave(s)),
        )
}

/// A field's name above it. `.si-lbl`.
fn label(t: &Theme, name: &'static str) -> El {
    text(name).font(LABEL).color(t.fg_2).mb(6.0).a11y_hidden()
}

/// A field with the space under it, or with its error under it when it was left empty.
fn field(t: &Theme, field: TextField<'_>, missing: bool, error: &'static str) -> El {
    let built = field.build(t);
    if !missing {
        return built.mb(14.0);
    }
    col()
        .w_full()
        .mb(14.0)
        .gap(6.0)
        .child(built.border(1.0, t.danger))
        .child(
            row()
                .gap(6.0)
                .items_center()
                .role("alert")
                .child(icon(&icons::INFO, 14.0).color(t.danger).a11y_hidden())
                .child(text(error).font(font::SMALL).color(t.danger)),
        )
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
fn problem_note(t: &Theme, problem: &str) -> El {
    row()
        .key("signin-problem")
        .role("alert")
        .w_full()
        .gap(10.0)
        .items_start()
        .padding(space::S3)
        .mb(space::S3)
        .radius(radius::R3)
        .fill(t.danger.alpha(0.1))
        .border(1.0, t.danger.alpha(0.35))
        .child(icon(&icons::INFO, 16.0).color(t.danger).a11y_hidden())
        .child(
            text(problem.to_owned())
                .font(font::SMALL)
                .color(t.fg)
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
        .mt(space::S3)
        .child(icon(&icons::INFO, 14.0).color(t.fg_3).a11y_hidden())
        .child(
            text("This is sample data. Any name and password sign in.")
                .font(font::SMALL)
                .color(t.fg_3)
                .wrap()
                .shrink(),
        )
}

/// Below the rule: the pairing code, or the button that asks for one. `.si-alt`.
fn alternative(s: &State, t: &Theme, host: &str, busy: bool) -> El {
    let content = match &s.session {
        Session::Pairing(pairing) => {
            let mut section = col().w_full().gap(space::S3).child(code(
                t,
                &pairing.user_code,
                verification_address(&pairing.verification_uri, host),
            ));
            if let Some(pending) = &s.screens.signin.pending {
                section = section.child(
                    text(if pending.opened {
                        "Waiting for approval. Check that the eight digits match in your browser."
                    } else {
                        "Check that the eight digits match before you approve Korn."
                    })
                    .key("signin-approval-status")
                    .role("status")
                    .font(font::BODY)
                    .color(t.fg_2)
                    .wrap(),
                );
                section = section.child(
                    Button::new("Open browser")
                        .primary()
                        .lg()
                        .build(t)
                        .key("signin-open")
                        .w_full()
                        .on_press(super::open_browser),
                );
            }
            section
                .child(
                    Button::new("Copy code")
                        .ghost()
                        .icon(&icons::COPY)
                        .build(t)
                        .key("signin-copy-code")
                        .w_full()
                        .on_press(super::copy_code),
                )
                .child(
                    Button::new("Cancel")
                        .quiet()
                        .build(t)
                        .key("signin-cancel")
                        .w_full()
                        .on_press(super::cancel_code),
                )
        }
        _ => {
            let button = Button::new("Sign in with a code")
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
        .mt(space::S5)
        .pt(22.0)
        .gap(10.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.line)
        .child(content)
}

/// The pairing code, where to enter it and a button that copies it. `.si-code`.
fn code(t: &Theme, digits: &str, host: &str) -> El {
    let how = format!("Enter this code at {host} on a signed-in device.");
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
