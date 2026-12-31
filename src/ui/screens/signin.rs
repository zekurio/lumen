//! Discovery, password and browser sign-in, followed by Silo's profile gate.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use rune::{Key, KeyEvent, TextEdit, Tx};

use crate::app::{Route, Session, State};
use crate::backend::{self, Artwork, Client, DeviceLogin, DeviceStatus, Error};
use crate::backend::{ErrorMessage, KeyringMessage};
use crate::i18n::tr;
use crate::model::{Catalog, Profile};
use crate::ui::kit::overlay::Toast;

mod tv;
mod view;

struct Pending {
    request: Arc<DeviceLogin>,
    due: Instant,
    expires: Instant,
    polling: bool,
    opened: bool,
    /// The activation link for a phone to scan. `None` when the link is not one to open.
    qr: Option<rune::Pixels>,
}

#[derive(Default)]
pub struct Screen {
    pub name: TextEdit,
    pub password: TextEdit,
    pub address: TextEdit,
    pub missing: Missing,
    pub problem: Option<String>,
    pub busy: bool,
    /// Don't prompt again or overwrite an unreadable login after manual sign-in.
    session_only: bool,
    browser_only: bool,
    provider: Option<String>,
    pub branding: backend::Branding,
    /// Automatic startup only. Give a fast reconnect time to finish without flashing controls.
    pub(super) reconnect_until: Option<SystemTime>,
    pending: Option<Pending>,
    profiles: Vec<Profile>,
    choosing: bool,
    locked: Option<Profile>,
    pin: TextEdit,
    /// On a television the code comes first. The viewer asked for the password instead.
    with_password: bool,
    /// The viewer types the PIN on the keyboard, because it is more than digits.
    letters: bool,
    /// The profile whose PIN was asked for last.
    tried: Option<String>,
}

impl Screen {
    pub fn clear_account(&mut self) {
        self.name = TextEdit::default();
        self.password = TextEdit::default();
        self.pin = TextEdit::default();
        self.locked = None;
        self.profiles.clear();
        self.choosing = false;
        self.reconnect_until = None;
        self.with_password = false;
        self.letters = false;
        self.tried = None;
        self.problem = None;
        self.busy = false;
        self.session_only = false;
        self.missing = Missing::default();
    }

    fn fail(&mut self, error: Error) {
        self.busy = false;
        if error == Error::SavedLoginUnavailable {
            self.session_only = true;
        }
        self.problem = Some(error.message());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub name: bool,
    pub password: bool,
    pub address: bool,
}

pub(super) use tv::view as tv;
pub(super) use view::{form, problem_note};

pub fn reconnect(s: &mut State, address: String) {
    s.route = Route::SignIn;
    let page = &mut s.screens.signin;
    if s.connection.server.as_deref() != Some(&address) {
        // A command-line server must never open with the saved server's picture.
        page.branding = Default::default();
    }
    page.address = TextEdit::new(&address);
    page.reconnect_until = Some(SystemTime::now() + Duration::from_millis(350));
    connect(s, address);
}

fn connect(s: &mut State, address: String) {
    let branding = s.screens.signin.branding.clone();
    let backend = s.connection.backend;
    let device = s.connection.device.clone();
    let saved_server = if s.connection.persistent() && !s.connection.signed_out {
        s.connection.server.clone()
    } else {
        None
    };
    s.screens.signin.busy = true;
    s.jobs.run(
        move || {
            let (client, sign_in) = backend.connect(&address, device, branding)?;
            let saved = if saved_server.as_deref() == Some(client.base()) {
                client.restore()
            } else {
                Ok(None)
            };
            Ok((client, sign_in, saved))
        },
        |s, result, tx| {
            let page = &mut s.screens.signin;
            page.busy = false;
            let reconnect = page.reconnect_until.take();
            match result {
                Err(error) => {
                    page.branding = Default::default();
                    page.fail(error);
                    tx.focus("signin-address-input", false);
                }
                Ok((client, found, saved)) => {
                    s.route = Route::SignIn;
                    page.browser_only = !found.password;
                    page.provider = found.provider;
                    page.branding = found.branding;
                    s.server = Some(found.server);
                    s.client = Some(client);
                    match saved {
                        Err(error) => page.fail(error),
                        Ok(Some(login)) => {
                            authenticated(s, login, tx, false);
                            s.screens.signin.reconnect_until = reconnect;
                        }
                        Ok(None) => {}
                    }
                }
            }
        },
    );
}

pub fn submit(s: &mut State, tx: &mut Tx) {
    let page = &mut s.screens.signin;
    if page.busy {
        return;
    }
    page.problem = None;
    if s.server.is_none() {
        let address = page.address.text.trim().to_owned();
        page.missing.address = address.is_empty();
        if page.missing.address {
            tx.focus("signin-address-input", true);
        } else {
            connect(s, address);
        }
        return;
    }
    if let Some(person) = page.locked.clone() {
        let Some(client) = s.client.clone() else {
            return;
        };
        let pin = std::mem::take(&mut page.pin);
        if pin.text.is_empty() || pin.text.len() > 72 {
            page.problem = Some(tr("signin.pin_help").into());
            focus_pin(s, tx);
            return;
        }
        page.busy = true;
        s.jobs.run(
            move || client.unlock(&person.id, &pin.text),
            |s, result, tx| match result {
                Ok(client) => enter(s, client),
                Err(error) => {
                    s.screens.signin.fail(error);
                    focus_pin(s, tx);
                }
            },
        );
        return;
    }
    if s.client.as_ref().is_some_and(Client::signed_in) {
        load_profiles(s, false);
        return;
    }
    if page.browser_only || page.pending.is_some() {
        return;
    }
    let name = page.name.text.trim().to_owned();
    page.missing = Missing {
        name: name.is_empty(),
        password: page.password.text.is_empty(),
        address: false,
    };
    if page.missing.name {
        tx.focus("signin-name-input", true);
        return;
    }
    if page.missing.password {
        tx.focus("signin-password-input", true);
        return;
    }
    let Some(client) = s.client.clone() else {
        page.fail(Error::Connection);
        return;
    };
    let password = std::mem::take(&mut page.password);
    page.busy = true;
    s.jobs.run(
        move || client.login(&name, &password.text),
        |s, result, tx| match result {
            Ok(login) => authenticated(s, login.accept(), tx, true),
            Err(error) => {
                s.screens.signin.fail(error);
                if s.tv_mode() {
                    tx.focus("signin-password-input", true);
                }
            }
        },
    );
}

/// Where a wrong PIN is corrected.
fn focus_pin(s: &State, tx: &mut Tx) {
    let pad = s.tv_mode() && !s.screens.signin.letters;
    tx.focus(if pad { tv::PAD } else { "signin-pin-input" }, true);
}

/// Adds to the PIN from the pad on a television.
fn type_pin(s: &mut State, typed: &str) {
    let page = &mut s.screens.signin;
    page.problem = None;
    if page.pin.text.len() + typed.len() <= 72 {
        page.pin.insert(typed);
    }
}

fn delete_pin(s: &mut State) {
    let pin = &mut s.screens.signin.pin;
    pin.key(&Key::Backspace.into(), None);
}

/// Back from the password to the code.
fn with_code(s: &mut State) {
    let page = &mut s.screens.signin;
    page.with_password = false;
    page.password = TextEdit::default();
    page.missing = Missing::default();
    page.problem = None;
}

fn authenticated(s: &mut State, client: Client, _tx: &mut Tx, save: bool) {
    s.session = Session::SignedOut;
    let session_only = s.screens.signin.session_only;
    if save && session_only {
        // The unreadable credential may belong to a different account.
        s.connection
            .set_server(Some(client.base().to_owned()), true);
    }
    s.screens.signin.clear_account();
    s.client = Some(client);
    load_profiles(s, save && !session_only);
}

fn load_profiles(s: &mut State, save: bool) {
    let Some(client) = s.client.clone() else {
        return;
    };
    s.screens.signin.busy = true;
    let remember = save && s.connection.persistent();
    s.jobs.run(
        move || {
            let saved = remember.then(|| (client.base().to_owned(), client.remember()));
            (saved, client.profiles())
        },
        |s, (saved, result), tx| {
            let warn = saved.as_ref().and_then(|(_, res)| res.err());
            if let Some((server, res)) = saved {
                s.connection.set_server(Some(server), res.is_err());
            }
            let page = &mut s.screens.signin;
            page.reconnect_until = None;
            page.busy = false;
            match result {
                Ok(list) if list.is_empty() => page.problem = Some(tr("signin.no_profiles").into()),
                Ok(list) => {
                    page.profiles = list;
                    if page.choosing || page.profiles.len() > 1 {
                        s.artwork = s.client.as_ref().map(Artwork::new);
                    } else if let [profile] = page.profiles.as_slice() {
                        let id = profile.id.clone();
                        select(s, &id);
                    }
                }
                Err(Error::Expired) => {
                    s.sign_out();
                    s.screens.signin.fail(Error::Expired);
                }
                Err(error) => page.fail(error),
            }
            if let Some(error) = warn {
                s.toasts.push(Toast::new(error.toast_message()), tx);
            }
        },
    );
}

/// Refresh the account list so newly added profiles and PINs are visible.
pub fn choose_profile(s: &mut State) {
    if let Some(client) = s.client.as_ref().map(Client::account) {
        s.clear_profile();
        s.screens.signin.clear_account();
        s.screens.signin.choosing = true;
        s.client = Some(client);
        s.route = Route::SignIn;
        load_profiles(s, false);
    }
}

/// A PIN may have been set or changed since the profile list arrived.
/// A verification challenge always overrides that cached list.
pub fn lock(s: &mut State, id: &str) {
    if let Some(person) = s.screens.signin.profiles.iter_mut().find(|p| p.id == id) {
        person.has_pin = true;
        select(s, id);
    } else if let Some(client) = s.client.as_ref().map(Client::account) {
        s.clear_profile();
        s.client = Some(client);
        s.route = Route::SignIn;
        load_profiles(s, false);
    }
}

/// Switch from either the account chooser or the header. Discard the previous
/// library, search history and playback state *before* asking for a PIN.
pub fn select(s: &mut State, id: &str) {
    let Some(client) = s.client.as_ref().map(Client::account) else {
        return;
    };
    let Some(profile) = s
        .screens
        .signin
        .profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
    else {
        return;
    };
    s.clear_profile();
    s.route = Route::SignIn;
    s.screens.signin.pin = TextEdit::default();
    s.screens.signin.letters = false;
    s.screens.signin.problem = None;
    if profile.has_pin {
        s.artwork = Some(Artwork::new(&client));
        s.screens.signin.locked = Some(profile);
        s.client = Some(client);
    } else {
        enter(s, client.as_profile(id, None));
    }
}

fn enter(s: &mut State, client: Client) {
    let page = &mut s.screens.signin;
    page.locked = None;
    page.busy = false;
    s.catalog = Catalog::new(vec![], vec![], vec![], page.profiles.clone());
    s.catalog
        .set_profile(client.profile().expect("profile selected"));
    s.artwork = Some(Artwork::new(&client));
    s.client = Some(client);
    s.session = Session::SignedIn;
    s.history.clear();
    s.route = Route::Home;
}

pub fn start_pairing(s: &mut State, tx: &mut Tx) {
    start(s, tx, false);
}

fn start(s: &mut State, _tx: &mut Tx, open: bool) {
    let Some(client) = s.client.clone() else {
        return;
    };
    let page = &mut s.screens.signin;
    if page.busy || page.pending.is_some() {
        return;
    }
    page.problem = None;
    page.password = TextEdit::default();
    page.busy = true;
    s.jobs.run(
        move || client.device_login(),
        move |s, result, tx| {
            let page = &mut s.screens.signin;
            page.busy = false;
            match result {
                Ok(login) => {
                    s.session = Session::Pairing(login.display());
                    let now = Instant::now();
                    let link = s.client.as_ref().and_then(|client| login.link(client));
                    page.pending = Some(Pending {
                        qr: link.and_then(|link| crate::ui::kit::qr::pixels(&link)),
                        due: now + Duration::from_secs(login.interval.clamp(1, 900)),
                        expires: now + Duration::from_secs(login.expires_in.min(1800)),
                        request: Arc::new(login),
                        polling: false,
                        opened: false,
                    });
                    if open {
                        open_browser(s, tx);
                    }
                }
                Err(error) => page.fail(error),
            }
        },
    );
}

fn open_browser(s: &mut State, tx: &mut Tx) {
    let page = &mut s.screens.signin;
    let url = page
        .pending
        .as_ref()
        .and_then(|p| p.request.link(s.client.as_ref()?));
    if url.is_none_or(|url| tx.open_url_redacted(&url).is_err()) {
        page.problem = Some(tr("signin.browser_failed").into());
    }
}

pub fn copy_code(s: &mut State, tx: &mut Tx) {
    if let Session::Pairing(pairing) = &s.session {
        tx.copy(pairing.user_code.clone());
        s.toasts.push(Toast::ok(tr("signin.code_copied")), tx);
    }
}

pub fn cancel_code(s: &mut State) {
    if let Some(pending) = s.screens.signin.pending.take()
        && let Some(client) = s.client.clone()
    {
        s.jobs
            .run(move || client.cancel_device(&pending.request), |_, _, _| {});
    }
    s.screens.signin.problem = None;
    s.session = Session::SignedOut;
}

pub fn leave(s: &mut State) {
    // Changing a mistyped host should take one edit. Select the previous
    // address so pasting a different one works without clearing it first.
    let mut address = std::mem::take(&mut s.screens.signin.address);
    address.set_selection(0, address.text.len());
    s.leave_server();
    s.screens.signin.address = address;
}

/// Drop an outstanding discovery result without forgetting a saved server,
/// revoking its session, or losing the address being edited.
pub fn cancel_connect(s: &mut State, tx: &mut Tx) {
    s.jobs.reset();
    s.screens.signin.reconnect_until = None;
    s.screens.signin.branding = Default::default();
    s.screens.signin.busy = false;
    s.screens.signin.problem = None;
    s.route = Route::Start;
    tx.focus("signin-address-input", false);
}

pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let escape = matches!(key.key, Key::Escape | Key::BrowserBack)
        && !(key.mods.ctrl || key.mods.cmd || key.mods.alt || key.mods.shift || key.mods.logo);
    if !escape && !crate::ui::kit::controls::kbd::is_back_shortcut(key) {
        return false;
    }
    if s.server.is_none() {
        if !s.screens.signin.busy {
            return false;
        }
        cancel_connect(s, tx);
    } else if s.tv_mode() && s.screens.signin.letters {
        s.screens.signin.letters = false;
    } else if s.tv_mode() && s.screens.signin.with_password {
        if s.screens.signin.busy {
            return false;
        }
        with_code(s);
    } else if matches!(s.session, Session::Pairing(_)) {
        cancel_code(s);
        if s.tv_mode() {
            // The code is the first step there, so nothing of this server is left to see.
            leave(s);
        }
    } else if s.screens.signin.locked.is_some() && !s.screens.signin.busy {
        s.screens.signin.locked = None;
        s.screens.signin.pin = TextEdit::default();
        s.screens.signin.problem = None;
    } else if s.tv_mode()
        && s.screens.signin.profiles.is_empty()
        && !s.client.as_ref().is_some_and(Client::signed_in)
    {
        // Also while the code is on its way.
        leave(s);
    } else if !s.screens.signin.profiles.is_empty()
        || s.client.as_ref().is_some_and(Client::signed_in)
        || s.screens.signin.busy
    {
        // A profile chooser has an explicit Sign out action. Escape must
        // never revoke the account, including while profiles are loading.
        return false;
    } else {
        leave(s);
    }
    true
}

pub fn poll(s: &mut State, _now: f64, tx: &mut Tx) -> bool {
    let Some(pending) = &mut s.screens.signin.pending else {
        return false;
    };
    if pending.polling {
        return false;
    }
    let now = Instant::now();
    if now >= pending.expires {
        cancel_code(s);
        s.screens.signin.problem = Some(tr("signin.code_expired").into());
        return true;
    }
    if now < pending.due {
        tx.wake_after(pending.due.min(pending.expires) - now);
        return false;
    }
    let Some(client) = s.client.clone() else {
        return false;
    };
    pending.polling = true;
    let request = pending.request.clone();
    let check = request.clone();
    s.jobs.run(
        move || client.device_status(&check),
        move |s, result, tx| {
            let page = &mut s.screens.signin;
            let Some(pending) = &mut page.pending else {
                return;
            };
            if !Arc::ptr_eq(&request, &pending.request) {
                return;
            }
            let now = Instant::now();
            pending.polling = false;
            match result {
                Ok(DeviceStatus::Pending {
                    after,
                    remaining,
                    opened,
                }) => {
                    pending.due = now + Duration::from_secs(after.min(900));
                    pending.opened |= opened;
                    if let Some(remaining) = remaining {
                        pending.expires = now + Duration::from_secs(remaining.min(1800));
                    }
                }
                Ok(DeviceStatus::Approved(login)) => {
                    page.pending = None;
                    authenticated(s, login.accept(), tx, true);
                }
                Err(Error::Status(429, delay)) => {
                    pending.due = now + Duration::from_secs(delay.unwrap_or(10).clamp(1, 1800));
                }
                Err(Error::Connection | Error::Timeout | Error::Status(408 | 500.., _)) => {
                    // A brief outage shouldn't throw away a browser approval.
                    pending.due = now + Duration::from_secs(request.interval.clamp(5, 900));
                }
                Err(error) => {
                    cancel_code(s);
                    s.screens.signin.fail(error);
                }
            }
        },
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Server;
    use rune::{Env, Key, KeyEvent, Runtime};

    const SIZE: (f32, f32) = (1280.0, 720.0);

    fn texts(rt: &Runtime<State>) -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    }

    #[test]
    fn an_unreadable_login_keeps_manual_sign_in_local_to_this_run() {
        use serde_json::json;
        let server = lumen_silo::test_server::Server::new(|path, _, _| {
            let data = match path {
                "/api/v2/auth/login" => json!({
                    "access_token":"access","refresh_token":"refresh","expires_in":900
                }),
                "/api/v2/profiles" => json!({"items":[]}),
                _ => panic!("unexpected path {path}"),
            };
            (200, data.to_string().into_bytes())
        });
        let client = backend::client(&server.url(), String::new()).unwrap();
        let mut state = State {
            route: Route::SignIn,
            server: Some(Server {
                url: server.url(),
                name: "Silo".into(),
                login_subtitle: String::new(),
                accent: None,
            }),
            client: Some(client),
            ..State::default()
        };
        let page = &mut state.screens.signin;
        page.fail(Error::SavedLoginUnavailable);
        page.name.insert("viewer");
        page.password.insert("password");
        let mut rt = Runtime::new(state, crate::ui::view, SIZE, Env::default());
        rt.poll = Some(crate::app::poll);
        rt.frame(0.);
        assert!(texts(&rt).contains(&Error::SavedLoginUnavailable.message()));
        rt.click("signin-submit");
        let start = Instant::now();
        while !rt.state.client.as_ref().unwrap().signed_in() {
            rt.frame(0.01);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rt.state.connection.signed_out);
        assert!(!rt.state.screens.signin.session_only);
    }

    #[test]
    fn a_temporary_outage_keeps_the_current_device_request() {
        use lumen_silo::test_server::Server as MockServer;
        use serde_json::json;
        let mut polls = 0;
        let server = MockServer::new(move |path, _, body| {
            let data = match path {
                "/api/v2/auth/device/start" => json!({
                    "device_code":"exchange-secret","user_code":"1234-5678",
                    "verification_uri":"https://media.example.org/activate",
                    "verification_uri_complete":"https://media.example.org/activate?code=12345678",
                    "interval":25,"expires_in":300
                }),
                "/api/v2/auth/device/poll" => {
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(body).unwrap()["device_code"],
                        "exchange-secret"
                    );
                    polls += 1;
                    if polls == 1 {
                        return (503, Vec::new());
                    }
                    if polls == 2 {
                        return (
                            200,
                            json!({"status":"pending","poll_after":20,"opened":true})
                                .to_string()
                                .into_bytes(),
                        );
                    }
                    json!({"status":"approved","poll_after":0,"tokens":{
                        "access_token":"access","refresh_token":"refresh","expires_in":900
                    }})
                }
                "/api/v2/profiles" => {
                    json!({"items":[{"id":"locked","name":"Viewer","is_primary":true,"is_child":false,"has_pin":true}]})
                }
                _ => panic!("unexpected path {path}"),
            };
            (200, data.to_string().into_bytes())
        });
        let mut state = State {
            route: Route::SignIn,
            server: Some(Server {
                url: server.url(),
                name: "Silo".into(),
                login_subtitle: String::new(),
                accent: None,
            }),
            client: Some(crate::backend::client(&server.url(), String::new()).unwrap()),
            ..State::default()
        };
        state.screens.signin.browser_only = true;
        let mut rt = Runtime::new(state, crate::ui::view, SIZE, Env::default());
        rt.poll = Some(crate::app::poll);
        rt.frame(0.05);
        rt.click("signin-use-code");
        let wait = |rt: &mut Runtime<State>, done: fn(&Screen) -> bool| {
            let start = Instant::now();
            loop {
                rt.frame(0.05);
                let page = &rt.state.screens.signin;
                assert!(page.problem.is_none(), "{:?}", page.problem);
                if done(page) {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait(&mut rt, |p| p.pending.is_some());
        assert!(!texts(&rt).join(" ").contains("exchange-secret"));
        let fire = |rt: &mut Runtime<State>| {
            rt.update(|s, _| s.screens.signin.pending.as_mut().unwrap().due = Instant::now());
        };
        fire(&mut rt);
        wait(&mut rt, |p| {
            p.pending
                .as_ref()
                .is_some_and(|p| !p.polling && p.due > Instant::now())
        });
        assert!(matches!(rt.state.session, Session::Pairing(_)));
        fire(&mut rt);
        wait(&mut rt, |p| p.pending.as_ref().is_some_and(|p| p.opened));
        assert!(
            texts(&rt)
                .iter()
                .any(|t| t.contains("Waiting for approval"))
        );
        fire(&mut rt);
        wait(&mut rt, |p| p.locked.is_some());
        assert_eq!(
            rt.state.screens.signin.locked.as_ref().unwrap().id,
            "locked"
        );
        assert!(rt.state.client.as_ref().unwrap().signed_in());
        assert!(rt.state.screens.signin.pending.is_none());
    }

    #[test]
    fn a_restart_skips_the_address_form_and_can_still_be_cancelled() {
        let server = lumen_silo::test_server::Server::new(|_, _, _| (503, Vec::new()));
        for tv in [false, true] {
            let mut s = State::default();
            s.connection.tv_mode = tv;
            s.connection.server = Some(server.url());
            assert!(s.use_theme("Server"));
            let accent = rune::hex("#3366ff");
            s.screens.signin.branding.accent = accent;
            let expected = crate::theme::resolve(s.appearance.variant(true), true, accent);
            reconnect(&mut s, server.url());
            let until = s.screens.signin.reconnect_until.unwrap();
            // Hold completions in the jobs mailbox until the first frames have been drawn.
            let mut rt = Runtime::new(s, crate::ui::view, SIZE, Env::default());
            rt.on_key = Some(crate::app::on_key);
            rt.set_wall_time(until - Duration::from_millis(100));
            rt.frame(0.);
            assert_eq!(rt.state.theme(true).accent, expected.accent);
            assert!(rt.find("signin-reconnecting").is_some());
            for key in [
                "signin-address",
                "signin-halftone",
                "signin-back",
                "tv-keyboard",
            ] {
                assert!(rt.find(key).is_none(), "{key}");
            }
            rt.advance_wall_time(Duration::from_millis(200));
            rt.frame(0.);
            assert!(rt.find("signin-back").is_some());
            assert!(rt.find("signin-address").is_none());
            if tv {
                rt.key(Key::Escape.into());
                // Unlike click, key only queues the input. Cancel before polling the 503.
                rt.frame(0.);
            } else {
                rt.click("signin-back");
            }
            rt.poll = Some(crate::app::poll);
            rt.frame(0.1);
            assert!(rt.find("signin-address").is_some());
            assert!(rt.find("signin-halftone").is_some());
            assert!(rt.state.screens.signin.branding.accent.is_none());
            assert_eq!(rt.state.screens.signin.address.text, server.url());
            assert_eq!(rt.state.connection.server, Some(server.url()));
            assert!(rt.state.screens.signin.problem.is_none());
        }
    }

    #[test]
    fn an_override_uses_its_own_branding_or_returns_to_the_address_on_error() {
        use serde_json::json;
        for succeeds in [true, false] {
            let server = lumen_silo::test_server::Server::new(move |path, _, _| {
                let data = match path {
                    "/background.png" => {
                        let mut png = std::io::Cursor::new(Vec::new());
                        image::RgbaImage::new(8, 6)
                            .write_to(&mut png, image::ImageFormat::Png)
                            .unwrap();
                        return (200, png.into_inner());
                    }
                    "/api/v2/theme/branding" if succeeds => json!({
                        "server_name": "Attic", "login_subtitle": "", "accent_color": "#008877",
                        "login_bg_url": "/background.png"
                    }),
                    "/api/v2/auth/providers" => json!({"password_login": true, "items": []}),
                    _ => return (404, Vec::new()),
                };
                (200, data.to_string().into_bytes())
            });
            let mut s = State::default();
            s.connection.server = Some("https://other.example.org".into());
            s.screens.signin.branding.accent = rune::hex("#3366ff");
            reconnect(&mut s, server.url());
            assert!(s.screens.signin.branding.accent.is_none());
            let mut rt = Runtime::new(s, crate::ui::view, SIZE, Env::default());
            rt.poll = Some(crate::app::poll);
            let start = Instant::now();
            while rt.state.screens.signin.busy
                || (succeeds
                    && !rt
                        .state
                        .screens
                        .signin
                        .branding
                        .pixels()
                        .is_some_and(|p| p.size() == (8, 6)))
            {
                rt.frame(0.01);
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(5));
            }
            rt.frame(0.01);
            assert!(rt.find("signin-reconnecting").is_none());
            if succeeds {
                assert!(rt.find("signin-name-input").is_some());
                assert!(rt.find("signin-background").is_some());
                assert!(rt.find("signin-halftone").is_none());
                assert_eq!(
                    rt.state.server.as_ref().unwrap().accent,
                    rune::hex("#008877")
                );
            } else {
                assert!(rt.find("signin-address").is_some());
                assert!(rt.state.screens.signin.problem.is_some());
            }
        }
    }

    #[test]
    fn without_a_server_the_page_asks_for_the_address() {
        let state = State {
            route: Route::SignIn,
            ..State::default()
        };
        let mut rt = Runtime::new(state, crate::ui::view, SIZE, Env::default());
        rt.frame(0.0);
        rt.click("signin-submit");
        rt.frame(0.1);
        assert!(rt.state.screens.signin.missing.address);
        rt.key(KeyEvent::from(Key::Text("file:///invalid".into())));
        rt.frame(0.2);
        assert!(!rt.state.screens.signin.missing.address);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.3);
        assert!(rt.state.screens.signin.busy);
        assert!(rt.state.server.is_none());
        rt.click("signin-back");
        rt.frame(0.4);
        assert_eq!(rt.state.route, Route::Start);
        assert_eq!(rt.state.screens.signin.address.text, "file:///invalid");
        assert!(!rt.state.screens.signin.busy);
        assert!(rt.state.screens.signin.problem.is_none());
    }
}
