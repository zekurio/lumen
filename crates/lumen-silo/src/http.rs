use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::blocking::{Client as Http, Response};
use reqwest::{Method, Url, redirect};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::auth::Credentials;
use super::requests::{self, Quota};

// Different logins for the same address have different Login locks. Keep
// compare-and-replace atomic even when a previous sign-out is still running.
static KEYRING: Mutex<()> = Mutex::new(());

/// Windows Credential Manager caps `CREDENTIALW::UserName` at 513 UTF-16 code
/// units (and `keyring` checks byte length against the same constant) and
/// `CREDENTIALW::CredentialBlobSize` at 2,560 bytes (~1,280 UTF-16 code units).
#[cfg(any(target_os = "windows", test))]
const WINDOWS_MAX_USERNAME: usize = 513;
#[cfg(any(target_os = "windows", test))]
const WINDOWS_MAX_CREDENTIAL_BLOB_BYTES: usize = 2560;

/// Classified keyring / Keychain failure without any credential material or raw URLs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyringError {
    TooLong,
    Denied,
    Unavailable,
    Other,
}

impl KeyringError {
    fn from_keyring(error: &keyring::Error) -> Self {
        match error {
            keyring::Error::TooLong(_, _) => Self::TooLong,
            keyring::Error::NoStorageAccess(inner) | keyring::Error::PlatformFailure(inner) => {
                if looks_denied(&inner.to_string()) {
                    Self::Denied
                } else {
                    Self::Unavailable
                }
            }
            _ => Self::Other,
        }
    }

    fn log_reason(self) -> &'static str {
        match self {
            Self::TooLong => "credential exceeds platform storage size limit",
            Self::Denied => "access denied or cancelled",
            Self::Unavailable => "secure storage unavailable",
            Self::Other => "unexpected storage error",
        }
    }
}

/// On Windows, keep human-readable exact URLs when they fit `CRED_MAX_USERNAME_LENGTH`
/// and fall back to a deterministic SHA-256 key when a long reverse-proxy URL exceeds it.
#[cfg(any(target_os = "windows", test))]
fn windows_credential_account(base: &str) -> Cow<'_, str> {
    if base.len() <= WINDOWS_MAX_USERNAME && base.encode_utf16().count() <= WINDOWS_MAX_USERNAME {
        Cow::Borrowed(base)
    } else {
        Cow::Owned(format!("url-sha256:{}", sha256_hex(base.as_bytes())))
    }
}

#[cfg(any(target_os = "windows", test))]
fn windows_secret_fits(secret: &str) -> bool {
    secret.encode_utf16().count().saturating_mul(2) <= WINDOWS_MAX_CREDENTIAL_BLOB_BYTES
}

#[cfg(any(target_os = "windows", test))]
fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(data))
}

fn looks_denied(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    [
        "denied",
        "cancel",
        "auth",
        "not allowed",
        "locked",
        "permission",
        "-25293", // errSecAuthFailed
        "-128",   // errSecUserCanceled
        "-25308", // errSecInteractionNotAllowed
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn log_keyring_error(action: &str, error: KeyringError) {
    let store = if cfg!(target_os = "macos") {
        "Keychain"
    } else {
        "keyring"
    };
    eprintln!(
        "lumen: could not {action} saved session in {store}: {}",
        error.log_reason()
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SecretChangeError {
    Mismatch,
    Keyring(KeyringError),
}

fn change_secret_on(
    entry: &keyring::Entry,
    expected: Option<&str>,
    replacement: Option<&str>,
) -> std::result::Result<(), SecretChangeError> {
    if let Some(old) = expected {
        match entry.get_password() {
            Ok(current) if current == old => {}
            Ok(_) | Err(keyring::Error::NoEntry) => return Err(SecretChangeError::Mismatch),
            Err(error) => {
                return Err(SecretChangeError::Keyring(KeyringError::from_keyring(
                    &error,
                )));
            }
        }
    }
    match replacement {
        #[cfg(target_os = "windows")]
        Some(secret) if !windows_secret_fits(secret) => {
            Err(SecretChangeError::Keyring(KeyringError::TooLong))
        }
        Some(secret) => entry
            .set_password(secret)
            .map_err(|error| SecretChangeError::Keyring(KeyringError::from_keyring(&error))),
        None => match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(SecretChangeError::Keyring(KeyringError::from_keyring(
                &error,
            ))),
        },
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Never pass raw HTTP errors, URLs, response bodies or credentials to the UI
/// or the log. Silo stream URLs can themselves contain a playback grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Address,
    Connection,
    Timeout,
    Response,
    Status(u16, Option<u64>),
    SavedLoginUnavailable,
    Expired,
    Locked,
    InstallationChanged,
    PausedTimeout,
    Terminal(String),
    Rejected(Rejection),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Connection
        }
    }
}

struct Site {
    application: crate::Application,
    http: Http,
    base: Url,
    device: String,
    home_include_max: OnceLock<usize>,
    avoid_duplicates: OnceLock<HashSet<String>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Persistence {
    SessionOnly,
    Stored,
    SaveFailed(KeyringError),
}

impl Persistence {
    fn after_rotation(result: std::result::Result<(), SecretChangeError>) -> Self {
        match result {
            Ok(()) => Self::Stored,
            // A different login owns this entry now. Leave it alone.
            Err(SecretChangeError::Mismatch) => Self::SessionOnly,
            Err(SecretChangeError::Keyring(error)) => Self::SaveFailed(error),
        }
    }
}

struct Login {
    tokens: Credentials,
    expires: Instant,
    persistence: Persistence,
    ended: bool,
}

impl Login {
    fn new(tokens: Credentials) -> Result<Self> {
        if tokens.access_token.is_empty() || tokens.refresh_token.is_empty() {
            return Err(Error::Response);
        }
        let seconds = tokens.expires_in.clamp(1, 86_400);
        let expires = Instant::now() + Duration::from_secs(seconds - (seconds / 5).min(60));
        Ok(Self {
            tokens,
            expires,
            persistence: Persistence::SessionOnly,
            ended: false,
        })
    }
}

/// A profile selection is local to this handle. Switching profiles can never
/// retarget a request that was queued for the previous one.
#[derive(Clone)]
pub struct Client {
    site: Arc<Site>,
    login: Option<Arc<Mutex<Login>>>,
    profile: Option<(String, Option<String>)>,
}

pub fn address(input: &str) -> Result<Url> {
    let input = input.trim();
    if input.is_empty() || input.starts_with('/') || input.contains(['\\', '\n', '\r', '\t']) {
        return Err(Error::Address);
    }
    let raw = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let mut url = Url::parse(&raw).map_err(|_| Error::Address)?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::Address);
    }
    let path = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/api/v2")
        .trim_end_matches('/');
    url.set_path(&format!("{path}/"));
    Ok(url)
}

/// Migrate the previous desktop identity only when the new entry is
/// definitely absent. A locked keyring or a newer login wins. Confirm the
/// copy before removing the old credential. The caller holds KEYRING.
fn read_saved(
    current: &keyring::Entry,
    previous: Option<&keyring::Entry>,
) -> Result<Option<String>> {
    fn read(entry: &keyring::Entry) -> Result<Option<String>> {
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => {
                log_keyring_error("read", KeyringError::from_keyring(&error));
                Err(Error::SavedLoginUnavailable)
            }
        }
    }
    if let Some(secret) = read(current)? {
        return Ok(Some(secret));
    }
    let Some(previous) = previous else {
        return Ok(None);
    };
    let Some(secret) = read(previous)? else {
        return Ok(None);
    };
    current.set_password(&secret).map_err(|error| {
        log_keyring_error("store", KeyringError::from_keyring(&error));
        Error::SavedLoginUnavailable
    })?;
    if read(current)?.as_ref() != Some(&secret) {
        return Err(Error::SavedLoginUnavailable);
    }
    if previous.get_password().ok().as_ref() == Some(&secret) {
        let _ = previous.delete_credential();
    }
    Ok(Some(secret))
}

impl Client {
    #[cfg(test)]
    pub(crate) fn for_test(input: &str, device: String) -> Result<Self> {
        Self::new(
            input,
            device,
            crate::Application {
                name: "Lumen",
                version: "0.1.0",
                id: "dev.zekurio.Lumen.Test",
            },
        )
    }

    pub(crate) fn application(&self) -> crate::Application {
        self.site.application
    }

    pub fn new(input: &str, device: String, application: crate::Application) -> Result<Self> {
        let base = address(input)?;
        let http = Http::builder()
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .user_agent(format!("{}/{}", application.name, application.version))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .pool_idle_timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            site: Arc::new(Site {
                application,
                http,
                base,
                device,
                home_include_max: OnceLock::new(),
                avoid_duplicates: OnceLock::new(),
            }),
            login: None,
            profile: None,
        })
    }

    pub(super) fn home_include_max(&self) -> &OnceLock<usize> {
        &self.site.home_include_max
    }

    pub(super) fn avoid_duplicates_cache(&self) -> &OnceLock<HashSet<String>> {
        &self.site.avoid_duplicates
    }

    pub fn base(&self) -> &str {
        self.site.base.as_str().trim_end_matches('/')
    }

    pub fn signed_in(&self) -> bool {
        self.login.is_some()
    }

    pub fn profile(&self) -> Option<&str> {
        self.profile.as_ref().map(|(id, _)| id.as_str())
    }

    pub fn as_profile(&self, id: &str, token: Option<String>) -> Self {
        let mut client = self.clone();
        client.profile = Some((id.into(), token));
        client
    }

    pub fn account(&self) -> Self {
        let mut client = self.clone();
        client.profile = None;
        client
    }

    pub fn public(&self) -> Self {
        Self {
            site: self.site.clone(),
            login: None,
            profile: None,
        }
    }

    pub(super) fn with_login(&self, tokens: Credentials) -> Result<Self> {
        let mut client = self.public();
        client.login = Some(Arc::new(Mutex::new(Login::new(tokens)?)));
        Ok(client)
    }

    /// The keyring lookup is scoped to the exact saved server, including any
    /// reverse proxy prefix. Never send a saved credential to a discovered URL.
    fn credential_account(&self) -> Cow<'_, str> {
        #[cfg(target_os = "windows")]
        {
            windows_credential_account(self.base())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Cow::Borrowed(self.base())
        }
    }

    fn entry(&self) -> std::result::Result<keyring::Entry, KeyringError> {
        keyring::Entry::new(
            &format!("{}.silo", self.application().id),
            &self.credential_account(),
        )
        .map_err(|error| KeyringError::from_keyring(&error))
    }

    fn saved_secret(&self) -> Result<Option<String>> {
        let _guard = KEYRING.lock().unwrap();
        let entry = self.entry().map_err(|error| {
            log_keyring_error("open", error);
            Error::SavedLoginUnavailable
        })?;
        let previous = keyring::Entry::new("dev.zekurio.Korn", &self.credential_account()).ok();
        read_saved(&entry, previous.as_ref())
    }

    pub fn remember(&self) -> std::result::Result<(), KeyringError> {
        let Some(login) = &self.login else {
            return Err(KeyringError::Other);
        };
        let mut login = login.lock().unwrap();
        if login.ended {
            return Err(KeyringError::Other);
        }
        login.persistence = Persistence::SessionOnly;
        self.change_secret(None, Some(&login.tokens.refresh_token))
            .map_err(|error| match error {
                SecretChangeError::Keyring(error) => error,
                SecretChangeError::Mismatch => KeyringError::Other,
            })?;
        login.persistence = Persistence::Stored;
        Ok(())
    }

    /// Report a failed token rotation once across all profiles. The UI must
    /// never wait for a worker that is refreshing or prompting for access.
    pub fn take_keyring_warning(&self) -> Option<KeyringError> {
        let mut login = self.login.as_ref()?.try_lock().ok()?;
        let Persistence::SaveFailed(error) = login.persistence else {
            return None;
        };
        login.persistence = Persistence::SessionOnly;
        Some(error)
    }

    pub fn restore(&self) -> Result<Option<Self>> {
        let Some(secret) = self.saved_secret()? else {
            return Ok(None);
        };
        let credentials = match self.refresh(&secret) {
            Err(Error::Status(401, _)) => {
                let _ = self.change_secret(Some(&secret), None);
                return Err(Error::Expired);
            }
            result => result?,
        };
        let client = self.with_login(credentials)?;
        if let Some(login) = &client.login {
            let mut login = login.lock().unwrap();
            login.persistence = Persistence::after_rotation(
                self.change_secret(Some(&secret), Some(&login.tokens.refresh_token)),
            );
        }
        Ok(Some(client))
    }

    fn change_secret(
        &self,
        expected: Option<&str>,
        replacement: Option<&str>,
    ) -> std::result::Result<(), SecretChangeError> {
        let _guard = KEYRING.lock().unwrap();
        let entry = self.entry().map_err(|error| {
            log_keyring_error("open", error);
            SecretChangeError::Keyring(error)
        })?;
        let action = if replacement.is_some() {
            "store"
        } else {
            "remove"
        };
        change_secret_on(&entry, expected, replacement).inspect_err(|err| {
            if let SecretChangeError::Keyring(kind) = err {
                log_keyring_error(action, *kind);
            }
        })
    }

    /// Serialize refresh, keyring rotation and sign-out. A second simultaneous
    /// 401 uses the token already refreshed by the first reader.
    fn bearer(&self, rejected: Option<&str>) -> Result<Option<String>> {
        let Some(login) = &self.login else {
            return Ok(None);
        };
        let mut login = login.lock().unwrap();
        if login.ended {
            return Err(Error::Expired);
        }
        if Instant::now() >= login.expires || rejected == Some(&login.tokens.access_token) {
            let pair = match self.refresh(&login.tokens.refresh_token) {
                Err(Error::Status(401, _)) => {
                    login.ended = true;
                    if login.persistence == Persistence::Stored {
                        let _ = self.change_secret(Some(&login.tokens.refresh_token), None);
                    }
                    return Err(Error::Expired);
                }
                result => result?,
            };
            let mut renewed = Login::new(pair)?;
            renewed.persistence = match login.persistence {
                Persistence::Stored => Persistence::after_rotation(self.change_secret(
                    Some(&login.tokens.refresh_token),
                    Some(&renewed.tokens.refresh_token),
                )),
                other => other,
            };
            *login = renewed;
        }
        Ok(Some(login.tokens.access_token.clone()))
    }

    fn refresh(&self, secret: &str) -> Result<Credentials> {
        self.public()
            .post(&["auth", "refresh"], json!({ "refresh_token": secret }))
    }

    pub fn logout(&self) -> Result<()> {
        let Some(login) = &self.login else {
            return Ok(());
        };
        let bearer = self.bearer(None);
        let mut login = login.lock().unwrap();
        login.ended = true;
        if login.persistence == Persistence::Stored {
            let _ = self.change_secret(Some(&login.tokens.refresh_token), None);
        }
        login.persistence = Persistence::SessionOnly;
        drop(login);
        let Some(bearer) = bearer? else { return Ok(()) };
        let url = self.endpoint(&["auth", "logout"])?;
        check(self.site.http.post(url).bearer_auth(bearer).send()?, false)?;
        Ok(())
    }

    /// Add each opaque Silo id as one path segment, even when it contains a
    /// slash, query delimiter or percent escape.
    pub(crate) fn endpoint(&self, path: &[&str]) -> Result<Url> {
        let mut url = self.site.base.clone();
        if path.iter().any(|s| matches!(*s, "" | "." | "..")) {
            return Err(Error::Address);
        }
        url.path_segments_mut()
            .map_err(|_| Error::Address)?
            .pop_if_empty()
            .extend(["api", "v2"])
            .extend(path);
        Ok(url)
    }

    /// Server-provided paths may already include the proxy prefix. Relative
    /// API paths at a prefixed installation must keep that prefix.
    pub(crate) fn resolve(&self, path: &str) -> Result<Url> {
        let relative = if path.starts_with("/api/") {
            &path[1..]
        } else {
            path
        };
        let url = self.site.base.join(relative).map_err(|_| Error::Address)?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || (self.site.base.scheme() == "https" && url.scheme() != "https")
        {
            return Err(Error::Address);
        }
        Ok(url)
    }

    pub(crate) fn same_site(&self, url: &Url) -> bool {
        url.origin() == self.site.base.origin() && url.path().starts_with(self.site.base.path())
    }

    fn request(&self, method: Method, url: Url, body: Option<Value>) -> Result<Response> {
        self.authorized(method, url, body, None)
    }

    pub(crate) fn authorized(
        &self,
        method: Method,
        url: Url,
        body: Option<Value>,
        room_token: Option<&str>,
    ) -> Result<Response> {
        if !self.same_site(&url) {
            return Err(Error::Address);
        }
        let once = requests::once(&method, &url);
        let send = |bearer: Option<&str>| -> Result<Response> {
            let mut req = self
                .site
                .http
                .request(method.clone(), url.clone())
                .header("X-Silo-Device-Id", &self.site.device)
                .header("X-Silo-Device-Platform", std::env::consts::OS)
                .header("X-Silo-Device-Name", self.application().name)
                .header("X-Device-ID", &self.site.device)
                .header("X-Client-Name", self.application().name)
                .header("X-Client-Version", self.application().version);
            if let Some(token) = bearer {
                req = req.bearer_auth(token);
            }
            if let Some((id, pin)) = &self.profile {
                req = req.header("X-Profile-Id", id);
                if let Some(pin) = pin {
                    req = req.header("X-Profile-Token", pin);
                }
            }
            if let Some(token) = room_token {
                req = req.header("X-Room-Token", token);
            }
            if let Some(json) = &body {
                req = req.json(json);
            }
            if url.path().contains("/playback/") {
                let seconds = match url.path().rsplit('/').next() {
                    Some("route-events") => 3,
                    Some("start" | "replan") => 45,
                    Some("progress") => 8,
                    _ if method == Method::DELETE => 8,
                    _ => 20,
                };
                req = req.timeout(Duration::from_secs(seconds));
            } else if let Some(seconds) = requests::patience(&method, &url) {
                req = req.timeout(Duration::from_secs(seconds));
            }
            let response = req.send().map_err(|error| {
                // Without a connection nothing was sent.
                if once && !error.is_connect() {
                    Error::Rejected(Rejection::RequestUnconfirmed)
                } else {
                    error.into()
                }
            })?;
            check(response, once)
        };
        let token = self.bearer(None)?;
        let response = send(token.as_deref());
        if matches!(response, Err(Error::Status(401, _))) && token.is_some() {
            // A role change can invalidate an access token while leaving the
            // session valid. Only a rejected refresh can end that session.
            // Login, device approvals and refresh itself have no bearer.
            let renewed = self.bearer(token.as_deref())?;
            // Room writes and single-use tickets must never be replayed.
            if method != Method::GET && url.path().contains("/api/v2/watch-together/") {
                return response;
            }
            if url.path().ends_with("/verify-pin") {
                return Err(Error::Rejected(crate::Rejection::RefreshedPin));
            }
            if url.path().ends_with("/subtitles/download") {
                // This contacts a provider on every call, even if the same
                // subtitle is already stored. Its contract forbids replay.
                return Err(Error::Rejected(crate::Rejection::RefreshedSubtitle));
            }
            if once {
                return Err(Error::Rejected(Rejection::RefreshedRequest));
            }
            return match send(renewed.as_deref()) {
                Err(Error::Status(401, _)) => {
                    Err(Error::Rejected(crate::Rejection::RefusedAfterRefresh))
                }
                result => result,
            };
        }
        response
    }

    pub(crate) fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T> {
        let mut url = self.endpoint(path)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        decode(self.request(Method::GET, url, None)?)
    }

    pub(crate) fn post<T: DeserializeOwned>(&self, path: &[&str], body: Value) -> Result<T> {
        decode(self.request(Method::POST, self.endpoint(path)?, Some(body))?)
    }

    pub(crate) fn delete<T: DeserializeOwned>(&self, path: &[&str], body: Value) -> Result<T> {
        decode(self.request(Method::DELETE, self.endpoint(path)?, Some(body))?)
    }

    pub(crate) fn mutate(&self, method: Method, path: &[&str], body: Option<Value>) -> Result<()> {
        self.request(method, self.endpoint(path)?, body)?;
        Ok(())
    }

    pub(crate) fn bytes(&self, url: Url, limit: u64) -> Result<Vec<u8>> {
        // S3-backed installations can hand us presigned artwork and sprite
        // sheets. The URL is the grant. Never forward our Silo headers there.
        let response = if self.same_site(&url) {
            self.request(Method::GET, url, None)?
        } else if url.scheme() == "https" && url.username().is_empty() && url.password().is_none() {
            check(self.site.http.get(url).send()?, false)?
        } else {
            return Err(Error::Address);
        };
        read(response, limit)
    }
}

fn read(response: Response, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Connection)?;
    if bytes.len() as u64 > limit {
        return Err(Error::Response);
    }
    Ok(bytes)
}

pub(crate) fn decode<T: DeserializeOwned>(response: Response) -> Result<T> {
    serde_json::from_slice(&read(response, 32 * 1024 * 1024)?).map_err(|_| Error::Response)
}

/// `once` marks a call that must not be sent again. A gateway that answers for the server
/// leaves the outcome of one open.
fn check(response: Response, once: bool) -> Result<Response> {
    let code = response.status();
    if code.is_success() {
        return Ok(response);
    }
    let retry = response
        .headers()
        .get("retry-after")
        .and_then(|h| h.to_str().ok()?.parse().ok());
    let status = code.as_u16();
    let requests = requests::call(response.url()).is_some();
    if (requests || matches!(status, 403 | 409 | 410))
        && let Ok(bytes) = read(response, 64 * 1024)
        && let Ok(problem) = serde_json::from_slice::<Value>(&bytes)
    {
        let kind = problem["type"]
            .as_str()
            .and_then(|uri| uri.strip_prefix("https://siloserver.org/docs/api/v2/problems/"))
            .or_else(|| problem["code"].as_str());
        match (status, kind) {
            (403, Some("profile_verification_required")) => return Err(Error::Locked),
            (409, Some("installation_changed")) => return Err(Error::InstallationChanged),
            (410, Some("playback_session_paused_timeout")) => return Err(Error::PausedTimeout),
            (_, Some(kind)) if requests => {
                let detail = problem["detail"].as_str().unwrap_or_default();
                return Err(requests::refusal(status, retry, kind, detail));
            }
            _ => {}
        }
    }
    if once && matches!(status, 502..=504) {
        return Err(Error::Rejected(Rejection::RequestUnconfirmed));
    }
    Err(Error::Status(status, retry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::Server;

    fn mock_entry() -> keyring::Entry {
        keyring::Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()))
    }

    #[test]
    fn first_restore_moves_the_credential_without_replacing_a_newer_login() {
        let old = mock_entry();
        let new = mock_entry();
        old.set_password("previous").unwrap();
        assert_eq!(
            read_saved(&new, Some(&old)).unwrap().as_deref(),
            Some("previous")
        );
        assert!(matches!(old.get_password(), Err(keyring::Error::NoEntry)));
        old.set_password("stale").unwrap();
        new.set_password("rotated").unwrap();
        assert_eq!(
            read_saved(&new, Some(&old)).unwrap().as_deref(),
            Some("rotated")
        );
        assert_eq!(old.get_password().unwrap(), "stale");
    }

    #[test]
    fn a_keyring_error_does_not_consume_the_previous_login() {
        let old = mock_entry();
        let new = mock_entry();
        old.set_password("previous").unwrap();
        new.get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::BadEncoding(vec![]));
        assert_eq!(
            read_saved(&new, Some(&old)),
            Err(Error::SavedLoginUnavailable)
        );
        assert_eq!(old.get_password().unwrap(), "previous");
    }

    #[test]
    fn cancelling_keychain_access_is_distinct_from_a_missing_login() {
        let entry = mock_entry();
        assert_eq!(read_saved(&entry, None), Ok(None));
        entry.set_password("saved").unwrap();
        entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::PlatformFailure(Box::new(
                std::io::Error::from_raw_os_error(-128),
            )));
        assert_eq!(read_saved(&entry, None), Err(Error::SavedLoginUnavailable));
        assert_eq!(entry.get_password().unwrap(), "saved");
    }

    #[test]
    fn windows_credential_limits_guard_long_urls_and_blobs() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let exact = format!("https://media.example.org/{}", "a".repeat(487));
        assert_eq!(exact.len(), WINDOWS_MAX_USERNAME);
        assert_eq!(windows_credential_account(&exact).as_ref(), exact);

        let long_a = format!("{exact}x");
        let long_b = format!("{exact}y");
        let key_a = windows_credential_account(&long_a);
        let key_b = windows_credential_account(&long_b);
        assert!(key_a.starts_with("url-sha256:"));
        assert!(key_a.len() <= WINDOWS_MAX_USERNAME);
        assert_eq!(key_a, windows_credential_account(&long_a));
        assert_ne!(key_a, key_b);

        assert!(windows_secret_fits(&"a".repeat(1280)));
        assert!(!windows_secret_fits(&"a".repeat(1281)));
        // Surrogate pair (4 UTF-16 bytes) pushes 1,279 ASCII chars over 2,560 bytes.
        assert!(!windows_secret_fits(&format!("{}😀", "a".repeat(1279))));
    }

    #[test]
    fn change_secret_classifies_keyring_failures_and_handles_missing_deletes() {
        let entry = mock_entry();
        assert_eq!(change_secret_on(&entry, None, None), Ok(()));
        assert_eq!(change_secret_on(&entry, None, Some("token-1")), Ok(()));
        assert_eq!(
            change_secret_on(&entry, Some("wrong"), Some("token-2")),
            Err(SecretChangeError::Mismatch)
        );
        assert_eq!(
            change_secret_on(&entry, Some("token-1"), Some("token-2")),
            Ok(())
        );
        assert_eq!(entry.get_password().unwrap(), "token-2");

        entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::PlatformFailure(Box::new(
                std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "errSecAuthFailed (-25293)",
                ),
            )));
        assert_eq!(
            change_secret_on(&entry, None, Some("token-3")),
            Err(SecretChangeError::Keyring(KeyringError::Denied))
        );

        entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::NoStorageAccess(Box::new(
                std::io::Error::new(std::io::ErrorKind::NotFound, "no keychain service"),
            )));
        assert_eq!(
            change_secret_on(&entry, None, Some("token-3")),
            Err(SecretChangeError::Keyring(KeyringError::Unavailable))
        );

        entry
            .get_credential()
            .downcast_ref::<keyring::mock::MockCredential>()
            .unwrap()
            .set_error(keyring::Error::TooLong("password".into(), 2560));
        assert_eq!(
            change_secret_on(&entry, None, Some("token-3")),
            Err(SecretChangeError::Keyring(KeyringError::TooLong))
        );
        assert!(!KeyringError::TooLong.log_reason().contains("token-3"));
    }

    fn account(server: &Server) -> Client {
        Client::for_test(&server.url(), "device".into())
            .unwrap()
            .with_login(Credentials {
                access_token: "old".into(),
                refresh_token: "refresh".into(),
                expires_in: 3600,
            })
            .unwrap()
            .as_profile("viewer", Some("proof".into()))
    }

    #[test]
    fn a_failed_rotation_warns_once_without_blocking_or_ending_the_session() {
        let server = Server::new(|_, _, _| panic!("unexpected request"));
        let client = account(&server);
        let mut login = client.login.as_ref().unwrap().lock().unwrap();
        login.persistence =
            Persistence::after_rotation(Err(SecretChangeError::Keyring(KeyringError::Denied)));
        assert_eq!(client.take_keyring_warning(), None);
        drop(login);
        assert_eq!(
            client.account().take_keyring_warning(),
            Some(KeyringError::Denied)
        );
        assert_eq!(client.take_keyring_warning(), None);
        assert!(client.bearer(None).unwrap().is_some());
        assert!(
            Persistence::after_rotation(Err(SecretChangeError::Mismatch))
                == Persistence::SessionOnly
        );
    }

    #[test]
    fn concurrent_rejections_share_one_refresh_and_keep_the_profile() {
        let mut refreshed = false;
        let server = Server::new(move |path, headers, body| {
            let headers = headers.to_ascii_lowercase();
            if path == "/api/v2/auth/refresh" {
                assert!(
                    !refreshed
                        && !headers.contains("authorization:")
                        && !headers.contains("x-profile-")
                );
                assert_eq!(
                    serde_json::from_slice::<Value>(body).unwrap(),
                    json!({"refresh_token":"refresh"})
                );
                refreshed = true;
                return (
                    200,
                    json!({"access_token":"new","refresh_token":"rotation","expires_in":900})
                        .to_string()
                        .into_bytes(),
                );
            }
            assert!(
                headers.contains("x-profile-id: viewer")
                    && headers.contains("x-profile-token: proof")
            );
            if headers.contains("authorization: bearer old") {
                return (401, br#"{"code":"token_refresh_required"}"#.to_vec());
            }
            assert!(refreshed && headers.contains("authorization: bearer new"));
            (200, br#"{"count":3}"#.to_vec())
        });
        let client = account(&server);
        std::thread::scope(|scope| {
            let reads: Vec<_> = (0..4).map(|_| scope.spawn(|| client.unread())).collect();
            client
                .mutate(Method::PUT, &["watchlist", "film"], None)
                .unwrap();
            for read in reads {
                assert_eq!(read.join().unwrap(), Ok(3));
            }
        });
    }

    #[test]
    fn only_a_rejected_refresh_ends_a_login() {
        let mut refreshes = 0;
        let server = Server::new(move |path, _, _| {
            if path.ends_with("/refresh") {
                refreshes += 1;
                if refreshes == 1 {
                    return (503, Vec::new());
                }
                assert_eq!(refreshes, 2);
            }
            (401, Vec::new())
        });
        let client = account(&server);
        assert_eq!(client.unread(), Err(Error::Status(503, None)));
        assert_eq!(client.unread(), Err(Error::Expired));
        assert_eq!(client.unread(), Err(Error::Expired));
    }

    #[test]
    fn a_profile_challenge_and_server_ended_playback_have_distinct_actions() {
        let server = Server::new(|path, _, _| {
            let (status, problem) = match path {
                "/api/v2/profile" => (403, "profile_verification_required"),
                "/api/v2/server" => (409, "installation_changed"),
                "/api/v2/paused" => (410, "playback_session_paused_timeout"),
                _ => (410, "playback_session_ended"),
            };
            (
                status,
                json!({"type":format!("https://siloserver.org/docs/api/v2/problems/{problem}")})
                    .to_string()
                    .into_bytes(),
            )
        });
        let client = account(&server);
        for (resource, expected) in [
            ("profile", Error::Locked),
            ("server", Error::InstallationChanged),
            ("paused", Error::PausedTimeout),
            ("admin", Error::Status(410, None)),
        ] {
            assert_eq!(client.get::<Value>(&[resource], &[]), Err(expected));
        }
    }

    #[test]
    fn addresses_and_ids_stay_under_the_selected_server() {
        let client = Client::for_test(" media.example.org/silo/api/v2/ ", String::new()).unwrap();
        assert_eq!(client.base(), "https://media.example.org/silo");
        assert_eq!(
            client.endpoint(&["catalog", "a/b?#"]).unwrap().as_str(),
            "https://media.example.org/silo/api/v2/catalog/a%2Fb%3F%23"
        );
        assert!(client.same_site(&client.resolve("/api/v2/artwork/img").unwrap()));
        assert!(!client.same_site(&client.resolve("//other.example/media").unwrap()));
        assert!(client.resolve("http://media.example.org/silo/").is_err());
        assert!(client.endpoint(&[".."]).is_err());
        for address in [
            "",
            "/tmp/file",
            "file:///etc",
            "https://u:p@media.org",
            "https://host/?key=x",
            "ftp://server",
        ] {
            assert!(super::address(address).is_err(), "{address}");
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    CodeInactive,
    NoFile,
    PlanRepeated,
    ProfileUnavailable,
    Protocol,
    Quality,
    RefreshedPin,
    /// The login was renewed. The request was refused before that and not sent again.
    RefreshedRequest,
    RefreshedSubtitle,
    RefusedAfterRefresh,
    /// The title already has a request, or the request has moved on.
    RequestConflict,
    RequestInvalid,
    /// The account used up its requests. Silo does not always give the numbers.
    RequestQuota(Option<Quota>),
    /// The call was sent and its answer never came.
    RequestUnconfirmed,
    /// This profile or account may not request the title.
    RequestsBlocked,
    /// The server takes no requests.
    RequestsOff,
    RoutesFailed,
    SignInDeclined,
    StreamAuth,
    StreamFormat,
    SubtitleFormat,
    SubtitleTrack,
    VersionChanged,
    VersionGone,
    VersionLock,
    WrongPin,
}

#[test]
fn api_requests_use_the_host_application_identity() {
    let server = crate::test_server::Server::new(|_, headers, _| {
        let headers = headers.to_ascii_lowercase();
        for header in [
            "x-client-name: testapp",
            "x-client-version: 4.2",
            "user-agent: testapp/4.2",
            "x-silo-device-name: testapp",
        ] {
            assert!(headers.contains(header));
        }
        (200, b"{}".to_vec())
    });
    let application = crate::Application {
        name: "TestApp",
        version: "4.2",
        id: "org.example.Test",
    };
    let client = Client::new(&server.url(), "test".into(), application).unwrap();
    client.get::<Value>(&["test"], &[]).unwrap();
}
