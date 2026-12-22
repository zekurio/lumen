//! Discovery, password and browser sign-in, followed by Silo's profile gate.

use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{Key, KeyEvent, TextEdit, Tx};

#[cfg(any(debug_assertions, test))]
use crate::app::{Pairing, Scene};
use crate::app::{Route, Session, State};
use crate::backend::{self, Artwork, Client, DeviceLogin, DeviceStatus, Error};
use crate::i18n::tr;
use crate::model::{Catalog, Profile};
use crate::ui::kit::overlay::Toast;

mod view;

struct Pending {
    request: Arc<DeviceLogin>,
    due: Instant,
    expires: Instant,
    polling: bool,
    opened: bool,
}

#[derive(Default)]
pub struct Screen {
    pub name: TextEdit,
    pub password: TextEdit,
    pub address: TextEdit,
    pub missing: Missing,
    pub problem: Option<String>,
    pub busy: bool,
    browser_only: bool,
    provider: Option<String>,
    pub(super) background: Option<(Artwork, backend::Image)>,
    pending: Option<Pending>,
    profiles: Vec<Profile>,
    choosing: bool,
    locked: Option<Profile>,
    pin: TextEdit,
}

impl Screen {
    pub fn clear_account(&mut self) {
        self.name = TextEdit::default();
        self.password = TextEdit::default();
        self.pin = TextEdit::default();
        self.locked = None;
        self.profiles.clear();
        self.choosing = false;
        self.problem = None;
        self.busy = false;
        self.missing = Missing::default();
    }

    fn fail(&mut self, error: Error) {
        self.busy = false;
        self.problem = Some(error.message());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub name: bool,
    pub password: bool,
    pub address: bool,
}

#[cfg(any(debug_assertions, test))]
fn sample_pairing() -> Pairing {
    Pairing {
        user_code: "48217396".into(),
        verification_uri: "https://media.example.org/activate".into(),
    }
}

pub(super) use view::{form, problem_note};

pub fn connect(s: &mut State, address: String) {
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
            let (client, sign_in) = backend.connect(&address, device)?;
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
            match result {
                Err(error) => {
                    page.fail(error);
                    tx.focus("signin-address-input", false);
                }
                Ok((client, found, saved)) => {
                    s.route = Route::SignIn;
                    page.browser_only = !found.password;
                    page.provider = found.provider;
                    page.background = found.background.filter(|u| !u.is_empty()).map(|url| {
                        let art = Artwork::new(&client);
                        let image = art.image(&url);
                        (art, image)
                    });
                    s.server = Some(found.server);
                    s.client = Some(client);
                    match saved {
                        Err(error) => page.fail(error),
                        Ok(Some(login)) => authenticated(s, login, tx, false),
                        Ok(None) => {}
                    }
                }
            }
        },
    );
}

pub fn submit(s: &mut State, tx: &mut Tx) {
    #[cfg(any(debug_assertions, test))]
    let is_demo = s.is_demo();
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
            page.problem = Some(tr("Enter the PIN for this profile (up to 72 bytes).").into());
            tx.focus("signin-pin-input", true);
            return;
        }
        page.busy = true;
        s.jobs.run(
            move || client.unlock(&person.id, &pin.text),
            |s, result, tx| match result {
                Ok(client) => enter(s, client),
                Err(error) => {
                    s.screens.signin.fail(error);
                    tx.focus("signin-pin-input", true);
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
    #[cfg(any(debug_assertions, test))]
    if is_demo {
        s.screens.signin = Screen::default();
        s.enter_demo();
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
            Err(error) => s.screens.signin.fail(error),
        },
    );
}

fn authenticated(s: &mut State, client: Client, _tx: &mut Tx, save: bool) {
    s.session = Session::SignedOut;
    s.screens.signin.clear_account();
    s.client = Some(client);
    load_profiles(s, save);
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
            page.busy = false;
            match result {
                Ok(list) if list.is_empty() => {
                    page.problem = Some(tr("No profiles are available for this account.").into())
                }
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
    #[cfg(any(debug_assertions, test))]
    if s.is_demo() {
        s.screens.signin.profiles = s.catalog.profiles().to_vec();
        s.clear_profile();
        s.route = Route::SignIn;
        return;
    }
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
    #[cfg(any(debug_assertions, test))]
    if s.is_demo() {
        s.enter_demo();
        s.catalog.set_profile(id);
        return;
    }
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
    #[cfg(any(debug_assertions, test))]
    if s.is_demo() {
        s.session = Session::Pairing(sample_pairing());
        return;
    }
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
                    page.pending = Some(Pending {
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
        page.problem =
            Some(tr("Could not open the browser. Enter the code on a signed-in device.").into());
    }
}

pub fn copy_code(s: &mut State, tx: &mut Tx) {
    if let Session::Pairing(pairing) = &s.session {
        tx.copy(pairing.user_code.clone());
        s.toasts.push(Toast::ok(tr("Code copied")), tx);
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
    s.screens.signin.busy = false;
    s.screens.signin.problem = None;
    s.route = Route::Start;
    tx.focus("signin-address-input", false);
}

pub fn on_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let escape = key.key == Key::Escape
        && !(key.mods.ctrl || key.mods.cmd || key.mods.alt || key.mods.shift || key.mods.logo);
    if !escape && !crate::ui::kit::controls::kbd::is_back_shortcut(key) {
        return false;
    }
    if s.server.is_none() {
        if !s.screens.signin.busy {
            return false;
        }
        cancel_connect(s, tx);
    } else if matches!(s.session, Session::Pairing(_)) {
        cancel_code(s);
    } else if s.screens.signin.locked.is_some() && !s.screens.signin.busy {
        s.screens.signin.locked = None;
        s.screens.signin.pin = TextEdit::default();
        s.screens.signin.problem = None;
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
        s.screens.signin.problem = Some(tr("Code expired. Request a new one to try again.").into());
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

/// The sample's sign-in page with the fields empty.
#[cfg(any(debug_assertions, test))]
fn signed_out(s: &mut State) {
    *s = State::demo();
    s.sign_out();
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("signin", signed_out),
    ("signin-browser", |s| {
        signed_out(s);
        s.demo = false;
        s.screens.signin.browser_only = true;
        s.screens.signin.provider = Some("Pocket ID".into());
    }),
    ("signin-profiles", |s| {
        signed_out(s);
        s.screens.signin.profiles = crate::model::fixtures::catalog().profiles().to_vec();
    }),
    ("signin-pin", |s| {
        signed_out(s);
        s.screens.signin.profiles = crate::model::fixtures::catalog().profiles().to_vec();
        s.screens.signin.locked = s.screens.signin.profiles.first().cloned();
    }),
    ("signin-filled", |s| {
        signed_out(s);
        s.screens.signin.name = TextEdit::new("lena");
        s.screens.signin.password = TextEdit::new("correct horse");
    }),
    ("signin-error", |s| {
        signed_out(s);
        s.demo = false;
        s.screens.signin.name = TextEdit::new("lena");
        s.screens.signin.password = TextEdit::new("correct horse");
        s.screens.signin.problem = Some(Error::Connection.message());
    }),
    ("signin-empty", |s| {
        signed_out(s);
        s.screens.signin.missing = Missing {
            name: true,
            password: true,
            address: false,
        };
    }),
    ("signin-code", |s| {
        signed_out(s);
        s.session = Session::Pairing(sample_pairing());
    }),
    ("signin-busy", |s| {
        signed_out(s);
        s.screens.signin.name = TextEdit::new("lena");
        s.screens.signin.password = TextEdit::new("correct horse");
        s.screens.signin.busy = true;
    }),
    ("signin-address", |s| {
        s.route = Route::SignIn;
    }),
    ("signin-connecting", |s| {
        s.screens.signin.address = TextEdit::new("media.example.org");
        s.screens.signin.busy = true;
    }),
    ("signin-unreachable", |s| {
        s.screens.signin.address = TextEdit::new("media.example.org");
        s.screens.signin.fail(Error::Connection);
    }),
];

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Runtime};

    const SIZE: (f32, f32) = (1280.0, 720.0);

    fn runtime(scene: &str) -> Runtime<State> {
        runtime_at(scene, SIZE)
    }

    fn runtime_at(scene: &str, size: (f32, f32)) -> Runtime<State> {
        let mut state = State::default();
        let (_, set) = SCENES
            .iter()
            .find(|(name, _)| *name == scene)
            .expect("scene");
        set(&mut state);
        let mut rt = Runtime::new(state, crate::ui::view, size, Env::default());
        for font in crate::ui::font::FILES {
            rt.add_font(*font);
        }
        let (body, mono) = crate::ui::font::FAMILIES;
        rt.set_font_families(body, mono);
        rt.frame(0.0);
        rt
    }

    #[test]
    fn discovery_keeps_the_wordmark_heading_and_form_edges_in_place() {
        for size in [
            (2548., 1384.),
            (1552., 908.),
            (1280., 720.),
            (1268., 1384.),
            (640., 360.),
        ] {
            let address = runtime_at("signin-address", size);
            let login = runtime_at("signin-browser", size);
            let mark = address.presented("wordmark").unwrap().0;
            let field = address.presented("signin-address").unwrap().0;
            let button = login.presented("signin-browser").unwrap().0;
            assert_eq!(mark, login.presented("wordmark").unwrap().0, "{size:?}");
            assert_eq!((field[0], field[2]), (button[0], button[2]), "{size:?}");
            let a = address.presented("signin-address-form").unwrap().0;
            let b = login.presented("signin-browser-form").unwrap().0;
            assert_eq!(a[..2], b[..2], "{size:?}");
            let a = address.presented("signin-address-heading").unwrap().0;
            let b = login.presented("signin-server-name").unwrap().0;
            assert_eq!((a[0], a[1], a[3]), (b[0], b[1], b[3]), "{size:?}");
            if size.0 > size.1 * 1.5 && size.1 >= 700. {
                let center = (mark[1] + field[1] + field[3]) / 2.;
                assert!((center - size.1 / 2.).abs() < 45., "{size:?} at {center}");
            }
        }
    }

    #[test]
    fn short_windows_show_the_next_step_without_scrolling() {
        for (scene, target) in [
            ("signin", "signin-use-code"),
            ("signin", "signin-submit"),
            ("signin-error", "signin-submit"),
            ("signin-pin", "signin-submit"),
            ("signin-code", "signin-cancel"),
            ("signin-browser", "signin-use-code"),
            ("signin-profiles", "signin-sign-out"),
        ] {
            let rt = runtime_at(scene, (640., 360.));
            let [x, y, w, h] = rt.presented(target).expect("action").0;
            assert!(
                x >= 0. && x + w <= 640. && y >= 0. && y + h <= 356.,
                "{scene} {target} ends at {} × {}",
                x + w,
                y + h
            );
        }
    }

    fn texts(rt: &Runtime<State>) -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    }

    #[test]
    fn empty_fields_show_the_field_error_and_stay() {
        let mut rt = runtime("signin");
        rt.click("signin-submit");
        rt.frame(0.1);
        assert_eq!(rt.state.route, Route::SignIn);
        assert_eq!(rt.state.session, Session::SignedOut);
        let page = &rt.state.screens.signin;
        assert!(page.missing.name && page.missing.password);
        assert!(texts(&rt).iter().any(|t| t == "Enter your username."));
    }

    #[test]
    fn an_empty_password_is_caught_too() {
        let mut rt = runtime("signin");
        rt.state.screens.signin.name = TextEdit::new("lena");
        rt.frame(0.1);
        rt.click("signin-submit");
        rt.frame(0.2);
        assert_eq!(rt.state.route, Route::SignIn);
        assert!(rt.state.screens.signin.missing.password);
        assert!(texts(&rt).iter().any(|t| t == "Enter your password."));
    }

    #[test]
    fn the_sample_signs_in_with_any_name() {
        let mut rt = runtime("signin-filled");
        rt.click("signin-submit");
        rt.frame(0.1);
        assert_eq!(rt.state.route, Route::Home);
        assert_eq!(rt.state.session, Session::SignedIn);
        assert!(rt.state.screens.signin.password.text.is_empty());
    }

    #[test]
    fn return_in_the_password_field_submits() {
        let mut rt = runtime("signin-filled");
        rt.click("signin-password-input");
        rt.frame(0.1);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.2);
        assert_eq!(rt.state.route, Route::Home);
    }

    #[test]
    fn focus_follows_the_sign_in_method() {
        for (scene, target) in [
            ("signin", "signin-name-input"),
            ("signin-browser", "signin-browser"),
            ("signin-pin", "signin-pin-input"),
        ] {
            let mut rt = runtime(scene);
            rt.frame(0.1);
            assert_eq!(rt.presented_focus_key(), Some(target), "{scene}");
        }
    }

    #[test]
    fn enter_activates_the_focused_browser_button() {
        let mut rt = runtime("signin-browser");
        // Exercise the real button without opening a browser or sending a request.
        rt.update(|s, _| s.demo = true);
        rt.frame(0.1);
        assert_eq!(rt.presented_focus_key(), Some("signin-browser"));
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(0.1);
        assert!(matches!(rt.state.session, Session::Pairing(_)));
    }

    #[test]
    fn tab_moves_from_the_name_to_the_password() {
        let mut rt = runtime("signin");
        rt.frame(0.1);
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(0.2);
        let focused = rt
            .elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key);
        assert_eq!(focused.as_deref(), Some("signin-password-input"));
    }

    #[test]
    fn missing_client_does_not_open_sample_data() {
        let mut rt = runtime("signin-filled");
        rt.state.demo = false;
        rt.frame(0.1);
        rt.click("signin-submit");
        rt.frame(0.2);
        assert_eq!(rt.state.route, Route::SignIn);
        assert_eq!(rt.state.session, Session::SignedOut);
        assert_eq!(
            rt.state.screens.signin.problem,
            Some(Error::Connection.message())
        );
        assert!(texts(&rt).iter().any(|t| t == &Error::Connection.message()));
    }

    #[test]
    fn change_server_returns_to_the_start() {
        let mut rt = runtime("signin");
        rt.update(|s, _| s.screens.signin.address = TextEdit::new("other.example.org"));
        rt.click("signin-change-server");
        rt.frame(0.1);
        assert_eq!(rt.state.route, Route::Start);
        assert!(rt.state.server.is_none());
        assert_eq!(rt.state.screens.signin.address.text, "other.example.org");
        rt.key(KeyEvent::from(Key::Text("new.example.org".into())));
        rt.frame(0.2);
        assert_eq!(rt.state.screens.signin.address.text, "new.example.org");
    }

    #[test]
    fn escape_from_the_profile_chooser_does_not_forget_the_server() {
        let mut rt = runtime("signin-profiles");
        assert!(rt.find("signin-change-server").is_none());
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.1);
        assert!(rt.state.server.is_some());
        assert_eq!(rt.state.route, Route::SignIn);
        assert!(!rt.state.screens.signin.profiles.is_empty());
    }

    #[test]
    fn the_code_copies_with_a_toast() {
        let mut rt = runtime("signin-code");
        rt.click("signin-copy-code");
        rt.frame(0.1);
        let toast = rt.state.toasts.current().expect("a toast");
        assert_eq!(toast.message, "Code copied");
    }

    #[test]
    fn the_sample_shows_a_code_on_request() {
        let mut rt = runtime("signin");
        rt.click("signin-use-code");
        rt.frame(0.1);
        assert!(matches!(rt.state.session, Session::Pairing(_)));
        assert!(texts(&rt).iter().any(|t| t == "4821 7396"));
    }

    #[test]
    fn a_new_profile_pin_immediately_hides_the_old_library() {
        let mut rt = runtime("signin-profiles");
        let id = rt.state.screens.signin.profiles[0].id.clone();
        rt.update(|s, _| {
            s.client = Some(Client::new("https://media.example.org", String::new()).unwrap());
            s.demo = false;
            s.screens.signin.profiles[0].has_pin = false;
            select(s, &id);
            assert_eq!(s.route, Route::Home);
            s.search = TextEdit::new("private");
            s.history.push(Route::Home);
        });
        rt.update(|s, tx| crate::app::online::error(s, Error::Locked, tx));
        rt.frame(0.1);
        assert_eq!(rt.state.route, Route::SignIn);
        assert!(rt.state.client.as_ref().unwrap().profile().is_none());
        assert!(rt.state.catalog.profile().is_none());
        assert!(rt.state.history.is_empty() && rt.state.search.text.is_empty());
        let page = &rt.state.screens.signin;
        assert_eq!(page.locked.as_ref().unwrap().id, id);
        assert!(page.profiles[0].has_pin);
    }

    #[test]
    fn a_temporary_outage_keeps_the_current_device_request() {
        use crate::silo::test_server::Server;
        use serde_json::json;
        let mut polls = 0;
        let server = Server::new(move |path, _, body| {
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
        let mut rt = runtime("signin-browser");
        rt.poll = Some(crate::app::poll);
        rt.update(|s, _| s.client = Some(Client::new(&server.url(), String::new()).unwrap()));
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
    fn without_a_server_the_page_asks_for_the_address() {
        let mut rt = runtime("signin-address");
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
