//! Starting and signing in on a television: one question at a time in one column. The code for a
//! phone comes before the password, because a password is a lot of work with a remote.

use rune::{Cx, El, Key, KeyEvent, Tx, col, el, icon, row, text};

use super::{
    cancel_code, cancel_connect, delete_pin, leave, select, start_pairing, submit, type_pin,
};
use crate::app::{Pairing, Server, Session, State};
use crate::i18n::{tr, trf};
use crate::model::Profile;
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::kit::controls::TextField;
use crate::ui::kit::{self, Button, brand, tv as remote};
use crate::ui::shell::{self, Chrome, Page};
use crate::ui::tv::keyboard;
use crate::ui::{font, icons};

const COLUMN: f32 = 520.;
/// Steps that type stay above the on-screen keyboard.
const TOP: f32 = 84.;
const FACE: f32 = 112.;
const PAD_W: f32 = 96.;
const PAD_H: f32 = 48.;
/// The key a PIN starts from. Every other one is at most two steps away.
pub(super) const PAD: &str = "signin-key-5";
/// More dots than this say nothing new.
const DOTS: usize = 16;
/// The words beside the QR code. Everything in them starts at the same left edge.
const WORDS: f32 = 384.;
/// Large enough to scan from a sofa.
const QR: f32 = 320.;
/// How tall the address, the code and the status are, so that nothing moves when they arrive.
const INVITATION: f32 = 236.;
const LOGO: f32 = 26.;

pub(in crate::ui::screens) fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let page = &s.screens.signin;
    let account = !page.profiles.is_empty()
        || s.client
            .as_ref()
            .is_some_and(crate::backend::Client::signed_in);
    let logo = || brand::lockup(t, LOGO).key("wordmark");
    let (types, step) = match (&s.server, &page.locked) {
        (None, _) => (true, address(s, t, cx)),
        (_, Some(person)) => (page.letters, pin(s, t, cx, person)),
        _ if account && page.profiles.is_empty() => (false, loading(s, t, cx)),
        _ if account => (false, profiles(s, t)),
        _ if page.with_password && !page.browser_only => (true, password(s, t, cx)),
        (Some(server), _) => (false, code(s, t, cx, server)),
    };
    let step = match &s.engine {
        Ok(_) => step,
        Err(why) => step.child(note(t, &trf!("start.no_player", why)).mt(space::S5)),
    };
    // The code has the logo over its words. A form has it over its left edge, and what stands in
    // the middle has it there. No step has it in the corner, where macOS puts the window's buttons.
    let logo = match &s.server {
        Some(_) if !types && !account => None,
        _ if types => Some(row().w(COLUMN).child(logo())),
        _ => Some(logo()),
    };
    let mut stage = col()
        .key("signin-panel")
        .w_full()
        .h_full()
        .items_center()
        .child(step);
    stage = if types {
        stage.pt(TOP)
    } else {
        stage.justify_center()
    };
    let body = col()
        .key(if s.server.is_none() {
            "start"
        } else {
            "signin"
        })
        .size(w, h)
        .fill(t.bg)
        .child(crate::ui::screens::start::backdrop(s, t))
        // There is no card, so the words stand on the picture itself.
        .child(
            el().absolute(0., 0.)
                .size(w, h)
                .fill(t.bg.alpha(0.82))
                .inert()
                .a11y_hidden(),
        )
        .children(logo.map(|logo| {
            row()
                .absolute(0., remote::TOP)
                .w(w)
                .justify_center()
                .child(logo)
        }))
        .child(stage);
    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .chrome(Chrome::Bare)
            .own_scroll()
            .overlays(shell::sign_out_sheet(s, t)),
    )
}

fn title(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .key("signin-title")
        .font(font::PANE)
        .color(t.fg)
        .wrap()
        .max_lines(2)
        .role("heading")
}

fn words(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::quiet(font::SETTING))
        .color(t.fg_2)
        .wrap()
}

/// What went wrong, next to what it is about.
fn note(t: &Theme, problem: &str) -> El {
    row()
        .key("signin-problem")
        .role("alert")
        .gap(space::S2)
        .items_center()
        .child(icon(&icons::INFO, 20.).color(t.danger).a11y_hidden())
        .child(words(t, problem).color(t.fg).shrink())
}

/// Something is on its way.
fn waiting(t: &Theme, cx: &Cx<State>, about: &str) -> El {
    row()
        .key("signin-status")
        .role("status")
        .gap(space::S3)
        .items_center()
        .child(brand::loader(t, cx, 24.).a11y_hidden())
        .child(words(t, about).shrink())
}

/// The button a step waits at.
fn first(button: El, key: &'static str) -> El {
    button
        .key(key)
        .on_mount(move |_: &mut State, tx: &mut Tx| tx.focus(key, true))
}

fn address(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let page = &s.screens.signin;
    let error = if page.missing.address {
        Some(tr("start.address_missing"))
    } else {
        page.problem.as_deref()
    };
    let mut form = col()
        .key("signin-address-form")
        .w(COLUMN)
        .gap(space::S4)
        .child(title(
            t,
            &trf!("start.title", backend = s.connection.backend.name()),
        ))
        .child(crate::ui::screens::start::address_field(page).build(t))
        .on_mount(|s: &mut State, tx: &mut Tx| {
            if !s.screens.signin.busy {
                keyboard::arrive(s, "signin-address", tx);
            }
        });
    if page.busy {
        return form.child(waiting(t, cx, tr("start.connecting"))).child(
            first(Button::new(tr("common.cancel")).build(t), "signin-back")
                .on_press(cancel_connect),
        );
    }
    form = form.children(error.map(|error| note(t, error)));
    form.child(
        row()
            .gap(remote::BUTTONS)
            // Clear of the on-screen keyboard, which would cut the buttons in half.
            .mt(space::S7)
            .child(
                Button::new(tr("start.connect"))
                    .primary()
                    .build(t)
                    .key("signin-submit")
                    .on_press(submit),
            )
            .child(
                Button::new(tr("header.leave_tv"))
                    .quiet()
                    .build(t)
                    .key("signin-leave-tv")
                    .on_press(|s: &mut State, tx: &mut Tx| s.toggle_tv(tx)),
            )
            .child(
                Button::new(tr("header.quit"))
                    .quiet()
                    .build(t)
                    .key("signin-quit")
                    .on_press(|_: &mut State, tx: &mut Tx| tx.quit()),
            ),
    )
}

fn code(s: &State, t: &Theme, cx: &mut Cx<State>, server: &Server) -> El {
    let page = &s.screens.signin;
    let pairing = match &s.session {
        Session::Pairing(pairing) => Some(pairing),
        _ => None,
    };
    let middle = match pairing {
        Some(pairing) => invitation(s, t, cx, pairing, server.host()).min_h(INVITATION),
        None if page.busy => {
            col()
                .min_h(INVITATION)
                .child(waiting(t, cx, tr("signin.getting_code")))
        }
        None => col()
            .items_start()
            .gap(space::S5)
            .children(page.problem.as_deref().map(|p| note(t, p)))
            .child(
                first(
                    Button::new(tr("signin.new_code")).primary().build(t),
                    "signin-use-code",
                )
                .on_press(start_pairing),
            ),
    };
    let password = (!page.browser_only).then(|| {
        Button::new(tr("signin.with_password"))
            .build(t)
            .key("signin-use-password")
            .on_press(|s: &mut State| {
                s.jobs.reset();
                cancel_code(s);
                let page = &mut s.screens.signin;
                page.busy = false;
                page.with_password = true;
            })
    });
    let ways = row()
        .key("signin-ways")
        .gap(remote::BUTTONS)
        .children(password)
        .child(
            Button::new(tr("common.change_server"))
                .quiet()
                .build(t)
                .key("signin-change-server")
                .on_press(|s: &mut State| leave(s)),
        )
        .on_mount(|_: &mut State, tx: &mut Tx| tx.focus("signin-ways", true));
    let words = col()
        .w(WORDS)
        .items_start()
        .child(brand::lockup(t, LOGO).key("wordmark"))
        .child(title(t, &trf!("signin.title", server = server.name)).mt(space::S5))
        .child(middle.mt(space::S5))
        .child(ways.mt(space::S5));
    let qr = page.pending.as_ref().and_then(|p| p.qr.as_ref());
    let picture = match qr.filter(|_| pairing.is_some()) {
        Some(qr) => Some(kit::qr::view(t, qr, QR, tr("signin.qr_code")).key("signin-qr")),
        // Keeps the place of the code that is on its way.
        None => (pairing.is_none() && page.busy).then(|| {
            el().size(QR, QR)
                .radius(radius::R3)
                .fill(t.surface_1)
                .a11y_hidden()
        }),
    };
    row()
        .key("signin-device-form")
        .items_center()
        .gap(space::S8)
        .child(words)
        .children(picture)
        .on_mount(|s: &mut State, tx: &mut Tx| {
            // What went wrong before, such as with the keyring, still has to be read.
            let problem = s.screens.signin.problem.take();
            start_pairing(s, tx);
            s.screens.signin.problem = problem;
        })
}

/// Where to go with the phone, and what to enter there. Scanning the QR code does both.
fn invitation(s: &State, t: &Theme, cx: &Cx<State>, pairing: &Pairing, host: &str) -> El {
    let page = &s.screens.signin;
    let place = super::view::verification_address(&pairing.verification_uri, host);
    let scans = page.pending.as_ref().is_some_and(|p| p.qr.is_some());
    let digits = super::view::spaced(&pairing.user_code);
    let digits = digits.split([' ', '-']).map(|part| {
        text(part.to_owned())
            .font(font::num(font::DISPLAY_XL))
            .color(t.fg)
    });
    let open = if scans {
        tr("signin.scan_or_open")
    } else {
        tr("signin.open_on")
    };
    col()
        .key("signin-code")
        .items_start()
        .child(words(t, open))
        .child(
            text(place.to_owned())
                .key("signin-code-place")
                .font(font::DISPLAY_S)
                .color(t.accent_text)
                .mt(space::S1),
        )
        .child(words(t, tr("signin.type_code")).mt(space::S4))
        .child(
            row()
                .key("signin-code-digits")
                .label(pairing.user_code.clone())
                .gap(space::S5)
                .mt(space::S2)
                .children(digits),
        )
        .child(match page.problem.as_deref() {
            Some(problem) => note(t, problem).mt(space::S3),
            None => waiting(t, cx, tr("signin.waiting")).mt(space::S3),
        })
}

fn label(t: &Theme, words: &'static str) -> El {
    text(words)
        .font(font::BODY_L)
        .color(t.fg_2)
        .mb(space::S2)
        .a11y_hidden()
}

fn password(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let page = &s.screens.signin;
    let name = TextField::new("signin-name", tr("signin.username"), &page.name, |s| {
        &mut s.screens.signin.name
    })
    .disabled(page.busy)
    .action(tr("signin.next"))
    .on_change(|s, _| s.screens.signin.missing.name = false)
    .on_submit(|s, tx| {
        let page = &mut s.screens.signin;
        page.missing.name = page.name.text.trim().is_empty();
        if page.missing.name {
            tx.focus("signin-name-input", true);
        } else {
            keyboard::arrive(s, "signin-password", tx);
        }
    });
    let secret = super::view::password_field(page).action(tr("common.sign_in"));
    let missing = |on: bool, words| on.then(|| note(t, words).mt(space::S2));
    let problem = page
        .problem
        .as_deref()
        .map(|problem| note(t, problem).mt(space::S2));
    let button = if page.busy {
        waiting(t, cx, tr("signin.busy"))
    } else {
        row()
            .gap(remote::BUTTONS)
            .child(
                Button::new(tr("common.sign_in"))
                    .primary()
                    .build(t)
                    .key("signin-submit")
                    .on_press(submit),
            )
            .child(
                Button::new(tr("signin.with_code"))
                    .quiet()
                    .build(t)
                    .key("signin-use-code")
                    .on_press(|s: &mut State| super::with_code(s)),
            )
    };
    col()
        .key("signin-form")
        .w(COLUMN)
        .child(title(t, tr("signin.with_password")).mb(space::S4))
        .child(label(t, tr("signin.username")))
        .child(name.build(t))
        .children(missing(page.missing.name, tr("signin.username_missing")))
        // The next field starts below the on-screen keyboard's edge.
        .child(label(t, tr("signin.password")).mt(space::S5))
        .child(secret.build(t))
        .children(missing(
            page.missing.password,
            tr("signin.password_missing"),
        ))
        .children(problem)
        .child(button.mt(space::S5))
        .on_mount(|s: &mut State, tx: &mut Tx| {
            // On the way back from a phone the name may already be there.
            let known = !s.screens.signin.name.text.is_empty();
            keyboard::arrive(
                s,
                if known {
                    "signin-password"
                } else {
                    "signin-name"
                },
                tx,
            );
        })
}

const SIGN_OUT: &str = "signin-sign-out";

fn sign_out(t: &Theme) -> El {
    Button::new(tr("common.sign_out"))
        .quiet()
        .build(t)
        .key(SIGN_OUT)
        .on_press(|s: &mut State| shell::sign_out(s, SIGN_OUT))
}

fn loading(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let page = &s.screens.signin;
    let step = col()
        .key("signin-profiles-loading")
        .items_center()
        .gap(space::S5);
    if page.busy {
        return step.child(waiting(t, cx, tr("signin.loading_profiles")));
    }
    step.children(page.problem.as_deref().map(|p| note(t, p)))
        .child(
            row()
                .gap(remote::BUTTONS)
                .child(
                    first(
                        Button::new(tr("common.try_again")).primary().build(t),
                        "signin-submit",
                    )
                    .on_press(submit),
                )
                .child(sign_out(t)),
        )
}

fn profiles(s: &State, t: &Theme) -> El {
    let page = &s.screens.signin;
    let faces = page.profiles.iter().map(|p| face(s, t, p));
    col()
        .key("signin-profiles")
        .w_full()
        .items_center()
        .gap(space::S6)
        .child(title(t, tr("signin.who")))
        .children(page.problem.as_deref().map(|p| note(t, p)))
        .child(
            row()
                .flex_wrap()
                .justify_center()
                .max_w(6. * (FACE + space::S6))
                .gap(space::S5)
                .children(faces),
        )
        .child(sign_out(t))
        .on_mount(|s: &mut State, tx: &mut Tx| {
            let page = &s.screens.signin;
            let id = page
                .profiles
                .iter()
                .find(|p| page.tried.as_ref() == Some(&p.id))
                .or(page.profiles.first())
                .map(|p| format!("signin-profile-{}", p.id));
            if let Some(id) = id {
                tx.focus(id, true);
            }
        })
}

fn face(s: &State, t: &Theme, person: &Profile) -> El {
    let (width, gap) = kit::ring(t);
    let id = person.id.clone();
    let lock = person.has_pin.then(|| {
        icon(&icons::LOCK, 16.)
            .color(t.fg_3)
            .label(tr("signin.pin_required"))
    });
    col()
        .key(format!("signin-profile-{id}"))
        .w(FACE + space::S5)
        .items_center()
        .gap(space::S3)
        .role("button")
        .label(person.name.clone())
        .focusable(true)
        .no_focus_ring()
        .hover_group()
        .hover_motion(motion::SETTLE, motion::SETTLE)
        .disabled(s.screens.signin.busy)
        .child(
            s.avatar(person)
                .side(FACE)
                .build(t)
                .a11y_hidden()
                .focus_ring(width, gap, t.accent_text)
                .group_scale(1.05),
        )
        .child(
            row()
                .max_w_full()
                .gap(space::S2)
                .items_center()
                .child(
                    text(person.name.clone())
                        .font(font::SETTING)
                        .color(t.fg_2)
                        .group_color(t.fg)
                        .truncate()
                        .shrink(),
                )
                .children(lock),
        )
        .on_press(move |s: &mut State| {
            s.screens.signin.tried = Some(id.clone());
            select(s, &id);
        })
}

fn pin(s: &State, t: &Theme, cx: &Cx<State>, person: &Profile) -> El {
    let page = &s.screens.signin;
    let head = row()
        .gap(space::S4)
        .items_center()
        .child(s.avatar(person).side(64.).build(t).a11y_hidden())
        .child(title(t, &trf!("signin.unlock_name", name = person.name)).shrink());
    let unlock = Button::new(tr("signin.unlock"))
        .primary()
        .disabled(page.busy)
        .build(t)
        .key("signin-submit")
        .on_press(submit);
    let state = if page.busy {
        waiting(t, cx, tr("signin.unlocking"))
    } else if let Some(problem) = &page.problem {
        note(t, problem)
    } else {
        el()
    };
    if page.letters {
        let field = super::view::pin_field(page).action(tr("signin.unlock"));
        return col()
            .key("signin-pin-form")
            .w(COLUMN)
            .gap(space::S4)
            .child(head)
            .child(field.build(t))
            // Keeps the buttons clear of the on-screen keyboard.
            .child(row().h(space::S6).items_center().child(state))
            .child(
                row().gap(remote::BUTTONS).child(unlock).child(
                    Button::new(tr("signin.number_pad"))
                        .quiet()
                        .build(t)
                        .key("signin-key-digits")
                        .on_press(|s: &mut State| s.screens.signin.letters = false),
                ),
            )
            .on_mount(|s: &mut State, tx: &mut Tx| keyboard::arrive(s, "signin-pin", tx));
    }
    let typed = page.pin.text.chars().count().min(DOTS);
    let dots = row()
        .key("signin-pin-dots")
        .h(space::S5)
        .gap(space::S3)
        .items_center()
        .label(tr("signin.profile_pin"))
        .children((0..typed).map(|_| el().size(12., 12.).radius(radius::FULL).fill(t.fg)))
        .children((typed == 0).then(|| words(t, tr("signin.pin")).color(t.fg_3)));
    let digit = |d: char| {
        key(t, &d.to_string(), &format!("signin-key-{d}"), page.busy)
            .on_press(move |s: &mut State| type_pin(s, d.encode_utf8(&mut [0; 4])))
    };
    let line = |keys: [El; 3]| row().gap(space::S2).children(keys);
    let pad = col()
        .key("signin-pad")
        .gap(space::S2)
        .child(line(['1', '2', '3'].map(digit)))
        .child(line(['4', '5', '6'].map(digit)))
        .child(line(['7', '8', '9'].map(digit)))
        .child(line([
            key(t, "ABC", "signin-key-letters", page.busy)
                .on_press(|s: &mut State| s.screens.signin.letters = true),
            digit('0'),
            key(t, tr("keyboard.delete"), "signin-key-delete", page.busy)
                .on_press(|s: &mut State| delete_pin(s)),
        ]))
        .child(unlock.w_full().mt(space::S2));
    col()
        .key("signin-pin-pad")
        .items_center()
        .gap(space::S3)
        .child(head)
        .child(dots)
        .child(row().h(space::S6).items_center().child(state))
        .child(pad)
        .on_mount(|_: &mut State, tx: &mut Tx| tx.focus(PAD, true))
        .on_key_preview(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if s.screens.signin.busy || s.screens.signin.letters {
                return false;
            }
            match &ev.key {
                // Digits from a real keyboard, or from a remote that has them.
                Key::Text(typed) => {
                    type_pin(s, typed);
                    tx.focus("signin-submit", true);
                }
                Key::Backspace | Key::ContextMenu => delete_pin(s),
                _ => return false,
            }
            true
        })
}

fn key(t: &Theme, words: &str, key: &str, disabled: bool) -> El {
    remote::lit(
        row()
            .key(key.to_owned())
            .size(PAD_W, PAD_H)
            .center()
            .fill(t.surface_3)
            .role("button")
            .label(words.to_owned())
            .disabled(disabled),
        t,
    )
    .child(remote::ink(
        text(words.to_owned()).font(if words.len() == 1 {
            font::HEAD_L
        } else {
            font::SETTING
        }),
        t,
        t.fg,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Route;
    use crate::ui::tv::{keyboard::Cap, testing::Remote};
    use lumen_silo::test_server::Server as MockServer;
    use serde_json::{Value, json};

    /// A Silo that knows one account: the second password and the PIN 25 are right.
    fn silo() -> MockServer {
        let mut logins = 0;
        MockServer::new(move |path, _, body| {
            let data = match path {
                "/api/v2/theme/branding" => json!({"server_name": "Attic", "login_subtitle": ""}),
                "/api/v2/auth/providers" => json!({"password_login": true, "items": []}),
                "/api/v2/auth/device/start" => json!({
                    "device_code": "exchange-secret", "user_code": "1234-5678",
                    "verification_uri": "https://media.example.org/activate",
                    "verification_uri_complete": "https://media.example.org/activate?code=12345678",
                    "interval": 25, "expires_in": 300
                }),
                "/api/v2/auth/device/cancel" => return (204, Vec::new()),
                "/api/v2/auth/login" => {
                    logins += 1;
                    if logins == 1 {
                        return (401, Vec::new());
                    }
                    json!({"access_token": "a", "refresh_token": "r", "expires_in": 900})
                }
                "/api/v2/profiles" => json!({"items": [
                    {"id": "ada", "name": "Ada", "is_primary": true, "is_child": false,
                     "has_pin": false},
                    {"id": "ben", "name": "Ben", "is_primary": false, "is_child": false,
                     "has_pin": true},
                ]}),
                "/api/v2/profiles/ben/verify-pin" => {
                    let sent: Value = serde_json::from_slice(body).unwrap();
                    let valid = sent["pin"] == "25";
                    json!({"valid": valid, "profile_token": valid.then_some("proof")})
                }
                _ => return (404, Vec::new()),
            };
            (200, data.to_string().into_bytes())
        })
    }

    fn state(server: &MockServer) -> State {
        State {
            route: Route::SignIn,
            server: Some(Server {
                url: server.url(),
                name: "Attic".into(),
                login_subtitle: String::new(),
                accent: None,
            }),
            client: Some(crate::backend::client(&server.url(), String::new()).unwrap()),
            ..State::default()
        }
    }

    fn page(s: &State) -> &super::super::Screen {
        &s.screens.signin
    }

    fn paired(s: &State) -> bool {
        matches!(s.session, Session::Pairing(_))
    }

    #[test]
    fn from_the_address_to_the_first_page_with_arrows_alone() {
        let silo = silo();
        let mut remote = Remote::new(State::default());
        // An address that leads nowhere is corrected in its field.
        remote.tap(Cap::Char('/'));
        remote.tap(Cap::Done);
        remote.wait(|s| page(s).problem.is_some());
        assert_eq!(remote.focus(), "signin-address-input");
        assert!(!remote.rt.state.tv.typing());
        assert!(remote.shows("signin-problem"));
        remote.rt.update(|s, _| {
            let address = &mut s.screens.signin.address;
            address.clear();
            address.insert(&silo.url());
        });
        remote.press(Key::Down);
        assert_eq!(remote.focus(), "signin-submit");
        remote.press(Key::Enter);

        remote.wait(paired);
        let words = remote.words();
        assert!(words.contains("media.example.org/activate"), "{words}");
        assert!(words.contains("1234\n5678"), "{words}");
        assert!(remote.shows("signin-qr"));
        assert!(!words.contains("exchange-secret"));
        assert_eq!(remote.focus(), "signin-use-password");
        remote.press(Key::Enter);

        assert_eq!(remote.focus(), "signin-name-input");
        remote.tap(Cap::Char('g'));
        remote.tap(Cap::Done);
        assert_eq!(remote.focus(), "signin-password-input");
        assert!(remote.rt.state.tv.typing());
        remote.tap(Cap::Char('g'));
        remote.tap(Cap::Done);
        remote.wait(|s| page(s).problem.is_some());
        assert_eq!(remote.focus(), "signin-password-input");
        assert_eq!(page(&remote.rt.state).name.text, "g");
        assert!(!remote.rt.state.tv.typing());
        remote.press(Key::Enter);
        remote.tap(Cap::Char('g'));
        remote.tap(Cap::Done);

        remote.wait(|s| !page(s).profiles.is_empty());
        assert_eq!(remote.focus(), "signin-profile-ada");
        remote.walk([Key::Down, Key::Up, Key::Right, Key::Left, Key::Left]);
        assert_eq!(remote.focus(), "signin-profile-ada");
        remote.press(Key::Enter);
        assert_eq!(remote.rt.state.session, Session::SignedIn);
        assert_eq!(remote.rt.state.route, Route::Home);
    }

    #[test]
    fn a_pin_from_the_pad() {
        let silo = silo();
        let mut s = state(&silo);
        s.screens.signin.profiles = vec![
            person("ada", false),
            person("ben", true),
            person("cam", false),
        ];
        let mut remote = Remote::new(s);
        remote.walk([Key::Right, Key::Enter]);
        assert_eq!(remote.focus(), PAD);
        remote.walk([
            Key::Enter,
            Key::ContextMenu,
            Key::Up,
            Key::Enter,
            Key::Enter,
        ]);
        assert_eq!(page(&remote.rt.state).pin.text, "22");
        remote.walk([Key::Down, Key::Down, Key::Down, Key::Down]);
        assert_eq!(remote.focus(), "signin-submit");
        remote.press(Key::Enter);
        remote.wait(|s| page(s).problem.is_some());
        assert_eq!(remote.focus(), PAD);
        assert!(page(&remote.rt.state).pin.text.is_empty());

        // A PIN with letters takes the keyboard instead. Back leads out one step at a time.
        remote.walk([Key::Down, Key::Down, Key::Left, Key::Enter]);
        assert_eq!(remote.focus(), "signin-pin-input");
        assert!(remote.rt.state.tv.typing());
        remote.press(Key::Escape);
        assert!(!remote.rt.state.tv.typing());
        remote.press(Key::Escape);
        assert_eq!(remote.focus(), PAD);
        remote.press(Key::Escape);
        assert_eq!(remote.focus(), "signin-profile-ben");
        remote.press(Key::Enter);

        // Digits from a real keyboard go in as well, and Enter then means Unlock.
        remote.walk([Key::Text("2".into()), Key::Text("5".into())]);
        assert!(!remote.words().contains("25"));
        remote.press(Key::Enter);
        remote.wait(|s| s.session == Session::SignedIn);
    }

    fn person(id: &str, has_pin: bool) -> Profile {
        Profile {
            id: id.into(),
            name: id.into(),
            avatar: None,
            hue: 0.,
            is_primary: false,
            is_child: false,
            has_pin,
        }
    }

    #[test]
    fn back_leads_out_step_by_step() {
        let silo = silo();
        let mut s = state(&silo);
        s.screens.signin.address = rune::TextEdit::new("attic.example.org");
        let mut remote = Remote::new(s);
        remote.wait(paired);
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "signin-name-input");
        remote.walk([Key::Escape, Key::Escape]);
        remote.wait(paired);
        assert_eq!(remote.focus(), "signin-use-password");
        remote.press(Key::Escape);
        assert_eq!(remote.rt.state.route, Route::Start);
        assert_eq!(remote.focus(), "signin-address-input");
        assert_eq!(page(&remote.rt.state).address.text, "attic.example.org");
        // The first page has nothing before it, and the remote stays on it.
        remote.walk([Key::Escape, Key::Escape]);
        assert_eq!(remote.focus(), "signin-address-input");
        for next in ["signin-submit", "signin-leave-tv", "signin-quit"] {
            remote.press(if next == "signin-submit" {
                Key::Down
            } else {
                Key::Right
            });
            assert_eq!(remote.focus(), next);
        }
    }

    #[test]
    fn a_code_that_does_not_come_can_be_asked_for_again() {
        let silo = MockServer::new(|_, _, _| (500, Vec::new()));
        let mut remote = Remote::new(state(&silo));
        remote.wait(|s| page(s).problem.is_some());
        assert_eq!(remote.focus(), "signin-use-code");
        remote.press(Key::Down);
        assert_eq!(remote.focus(), "signin-use-password");
    }

    #[test]
    fn signing_out_of_the_profiles_asks_first() {
        let silo = silo();
        let mut s = state(&silo);
        s.screens.signin.profiles = vec![person("ada", false), person("ben", true)];
        let mut remote = Remote::new(s);
        remote.walk([Key::Down, Key::Enter]);
        assert_eq!(remote.focus(), "shell-sign-out-item-stay");
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "signin-sign-out");
        assert_eq!(page(&remote.rt.state).profiles.len(), 2);
    }

    /// The key of a remote, which has no Escape.
    #[test]
    fn the_back_key_leads_out_of_every_step() {
        let silo = silo();
        let mut s = state(&silo);
        s.screens.signin.profiles = vec![person("ada", false), person("ben", true)];
        let mut remote = Remote::new(s);
        remote.walk([Key::Right, Key::Enter]);
        assert_eq!(remote.focus(), PAD);
        remote.press(Key::BrowserBack);
        assert_eq!(remote.focus(), "signin-profile-ben");

        let mut remote = Remote::new(state(&silo));
        remote.wait(paired);
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "signin-name-input");
        remote.press(Key::BrowserBack);
        assert!(!remote.rt.state.tv.typing());
        remote.press(Key::BrowserBack);
        remote.wait(paired);
        remote.press(Key::BrowserBack);
        assert_eq!(remote.rt.state.route, Route::Start);
    }
}
