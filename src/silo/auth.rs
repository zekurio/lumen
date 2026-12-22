//! Public discovery, account sign-in and the profile gate.

use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::app::{Pairing, Server};
use crate::backend::SignIn;
use crate::i18n::tr;
use crate::model::Profile;

use super::{Client, Error, Result};

#[derive(Deserialize)]
pub(super) struct Credentials {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

/// A successful password or device exchange creates a real session before
/// Rune receives the reply. If the user left or cancelled in the meantime,
/// the old mailbox drops the unused grant and we revoke just that session.
pub struct NewLogin(Option<Client>);

impl NewLogin {
    fn new(client: Client) -> Self {
        Self(Some(client))
    }

    pub fn accept(mut self) -> Client {
        self.0.take().expect("fresh login")
    }
}

impl Drop for NewLogin {
    fn drop(&mut self) {
        if let Some(client) = self.0.take() {
            let _ = std::thread::Builder::new().spawn(move || {
                let _ = client.logout();
            });
        }
    }
}

#[derive(Deserialize)]
struct Branding {
    server_name: String,
    login_subtitle: String,
    accent_color: Option<String>,
    login_bg_url: Option<String>,
}

#[derive(Deserialize)]
struct Providers {
    password_login: bool,
    items: Vec<Provider>,
}

#[derive(Deserialize)]
struct Provider {
    mode: String,
    display_name: String,
}

#[derive(Deserialize)]
struct Profiles {
    items: Vec<Person>,
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: String,
    avatar_url: Option<String>,
    is_primary: bool,
    is_child: bool,
    has_pin: bool,
}

#[derive(Deserialize)]
struct Verification {
    valid: bool,
    profile_token: Option<String>,
}

/// The exchange secret deliberately lives outside the view's copy of the code.
#[derive(Deserialize)]
pub struct DeviceLogin {
    device_code: String,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: String,
    pub interval: u64,
    pub expires_in: u64,
}

impl DeviceLogin {
    pub fn display(&self) -> Pairing {
        Pairing {
            user_code: self
                .user_code
                .chars()
                .filter(char::is_ascii_digit)
                .collect(),
            verification_uri: self.verification_uri.clone(),
        }
    }

    /// The configured public URL can differ from a LAN server's address.
    /// Only open a web URL. Never supply it with account or device secrets.
    pub fn link(&self, client: &Client) -> Option<String> {
        let url = client.resolve(&self.verification_uri_complete).ok()?;
        let verify = client.resolve(&self.verification_uri).ok()?;
        let digits = self.display().user_code;
        if url.origin() != verify.origin()
            || url.path() != verify.path()
            || !verify.path().ends_with("/activate")
            || verify.query().is_some()
            || verify.fragment().is_some()
            || url.fragment().is_some()
            || digits.len() != 8
            || url.query()? != format!("code={digits}")
        {
            return None;
        }
        Some(url.to_string())
    }
}

#[derive(Deserialize)]
struct Poll {
    status: String,
    poll_after: u64,
    #[serde(default)]
    opened: bool,
    expires_at: Option<String>,
    tokens: Option<Credentials>,
}

pub enum DeviceStatus {
    Pending {
        after: u64,
        remaining: Option<u64>,
        opened: bool,
    },
    Approved(NewLogin),
}

impl Client {
    pub fn discover(&self) -> Result<SignIn> {
        let branding: Branding = self.get(&["theme", "branding"], &[])?;
        let providers: Providers = self.get(&["auth", "providers"], &[])?;
        Ok(SignIn {
            server: Server {
                url: self.base().to_owned(),
                name: branding.server_name,
                login_subtitle: branding.login_subtitle,
                accent: branding.accent_color.as_deref().and_then(rune::hex),
            },
            password: providers.password_login
                || providers.items.iter().any(|p| p.mode == "credentials"),
            provider: providers
                .items
                .into_iter()
                .find(|p| p.mode == "oauth")
                .map(|p| p.display_name),
            background: branding.login_bg_url,
        })
    }

    pub fn login(&self, username: &str, password: &str) -> Result<NewLogin> {
        let pair = self.post(
            &["auth", "login"],
            json!({ "username": username, "password": password }),
        )?;
        self.with_login(pair).map(NewLogin::new)
    }

    pub fn device_login(&self) -> Result<DeviceLogin> {
        let request: DeviceLogin = self.post(
            &["auth", "device", "start"],
            json!({
                "device_name": crate::NAME, "device_platform": std::env::consts::OS,
            }),
        )?;
        if request.device_code.is_empty() || request.display().user_code.len() != 8 {
            return Err(Error::Response);
        }
        Ok(request)
    }

    pub fn device_status(&self, login: &DeviceLogin) -> Result<DeviceStatus> {
        let response: Poll = self.post(
            &["auth", "device", "poll"],
            json!({ "device_code":login.device_code }),
        )?;
        match response.status.as_str() {
            "approved" => self
                .with_login(response.tokens.ok_or(Error::Response)?)
                .map(NewLogin::new)
                .map(DeviceStatus::Approved),
            "pending" => {
                let remaining = response.expires_at.and_then(|stamp| {
                    let end = time::OffsetDateTime::parse(
                        &stamp,
                        &time::format_description::well_known::Rfc3339,
                    )
                    .ok()?;
                    Some(
                        (end - time::OffsetDateTime::now_utc())
                            .whole_seconds()
                            .max(0) as u64,
                    )
                });
                Ok(DeviceStatus::Pending {
                    after: response.poll_after.max(1),
                    remaining,
                    opened: response.opened,
                })
            }
            "denied" => Err(Error::Message(
                tr("Sign-in was declined. Request another code to try again.").into(),
            )),
            "consumed" | "canceled" | "expired" => Err(Error::Message(
                tr("This code is no longer active. Request another code.").into(),
            )),
            _ => Err(Error::Response),
        }
    }

    pub fn cancel_device(&self, login: &DeviceLogin) -> Result<()> {
        self.mutate(
            Method::POST,
            &["auth", "device", "cancel"],
            Some(json!({ "device_code":login.device_code })),
        )
    }

    pub fn profiles(&self) -> Result<Vec<Profile>> {
        let rows: Profiles = self.account().get(&["profiles"], &[])?;
        Ok(rows
            .items
            .into_iter()
            .map(|p| Profile {
                id: p.id,
                name: p.name,
                avatar_url: p.avatar_url.filter(|url| !url.trim().is_empty()),
                is_primary: p.is_primary,
                is_child: p.is_child,
                has_pin: p.has_pin,
                hue: 0.0,
            })
            .collect())
    }

    pub fn unlock(&self, profile: &str, pin: &str) -> Result<Self> {
        let response: Verification = self
            .account()
            .post(&["profiles", profile, "verify-pin"], json!({"pin":pin}))?;
        if !response.valid {
            return Err(Error::Message(tr("Incorrect PIN. Try again.").into()));
        }
        let proof = response
            .profile_token
            .filter(|s| !s.is_empty())
            .ok_or(Error::Response)?;
        Ok(self.as_profile(profile, Some(proof)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silo::test_server::Server;
    use std::{sync::mpsc, time::Duration};

    fn request() -> DeviceLogin {
        DeviceLogin {
            device_code: "private".into(),
            user_code: "1234-5678".into(),
            verification_uri: "https://public.example.org/silo/activate".into(),
            verification_uri_complete: "https://public.example.org/silo/activate?code=12345678"
                .into(),
            interval: 5,
            expires_in: 900,
        }
    }

    #[test]
    fn profiles_retain_silo_photos_and_allow_fallbacks() {
        let server = Server::new(|path, _, _| {
            assert_eq!(path, "/api/v2/profiles");
            let items = json!({"items": [
                {"id":"a", "name":"Ada", "is_primary":true, "is_child":false, "has_pin":true,
                 "avatar_url":"/profile-avatars/farm-cow.png"},
                {"id":"b", "name":"Ben", "is_primary":false, "is_child":true, "has_pin":false},
                {"id":"c", "name":"Cam", "is_primary":false, "is_child":false, "has_pin":false,
                 "avatar_url":""}
            ]});
            (200, items.to_string().into_bytes())
        });
        let client = Client::new(&server.url(), "device".into()).unwrap();
        let profiles = client.profiles().unwrap();
        assert_eq!(
            profiles[0].avatar_url.as_deref(),
            Some("/profile-avatars/farm-cow.png")
        );
        assert_eq!(profiles[1].avatar_url, None);
        assert_eq!(profiles[2].avatar_url, None);
    }

    #[test]
    fn only_open_the_activation_page_for_the_code_in_our_window() {
        let client = Client::new("https://silo.local/", "device".into()).unwrap();
        let mut login = request();
        assert_eq!(
            login.link(&client).as_deref(),
            Some(login.verification_uri_complete.as_str())
        );
        for invalid in [
            "https://other.example.org/silo/activate?code=12345678",
            "https://public.example.org/silo/activate?code=87654321",
            "https://public.example.org/silo/activate?code=12345678&device_code=private",
            "https://public.example.org/silo/activate?code=12345678#private",
            "https://public.example.org/silo/another?code=12345678",
            "file:///tmp/activate?code=12345678",
        ] {
            login.verification_uri_complete = invalid.into();
            assert!(login.link(&client).is_none());
        }
    }

    #[test]
    fn an_approval_that_arrives_after_cancellation_is_revoked() {
        let (send, received) = mpsc::channel();
        let server =
            Server::new(move |path, headers, _| {
                match path {
            "/api/v2/auth/device/poll" => (200, json!({
                "status":"approved", "poll_after":0,
                "tokens":{"access_token":"unused", "refresh_token":"discard", "expires_in":900}
            }).to_string().into_bytes()),
            "/api/v2/auth/logout" => {
                assert!(headers.to_ascii_lowercase().contains("authorization: bearer unused"));
                send.send(()).unwrap();
                (204, Vec::new())
            }
            _ => panic!("unexpected endpoint"),
        }
            });
        let client = Client::new(&server.url(), "device".into()).unwrap();
        let reply = client.device_status(&request()).unwrap();
        drop(reply);
        received.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
