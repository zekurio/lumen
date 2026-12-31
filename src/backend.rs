//! The desktop's media-server boundary. The saved backend selects discovery.
//! Only Silo ships today. Keep its URLs, response types and authentication
//! protocol inside the adapter.

use serde::{Deserialize, Serialize};

pub use crate::artwork::{Artwork, Branding, Image};
use crate::i18n::{tr, trf};
pub use lumen_silo::{
    Candidate, Change, Client, DeviceLogin, DeviceStatus, Error, FAVOURITES, Grants, Inbox,
    Languages, Previews, Rejection, Result, SearchResults, WATCHLIST, dashboard, party, playback,
    requests,
};
use lumen_silo::{KeyringError, requests::Quota};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Silo,
}

pub struct SignIn {
    pub server: crate::app::Server,
    pub password: bool,
    pub provider: Option<String>,
    pub branding: Branding,
}

impl Backend {
    pub fn name(self) -> &'static str {
        match self {
            Self::Silo => "Silo",
        }
    }

    /// Runs on the connection worker before any saved login is considered.
    pub fn connect(
        self,
        address: &str,
        device: String,
        previous: Branding,
    ) -> Result<(Client, SignIn)> {
        match self {
            Self::Silo => {
                let client = client(address, device)?;
                let found = client.discover()?;
                let server = crate::app::Server::from(found.server);
                let branding =
                    previous.refresh(&client, server.accent, found.background.as_deref());
                let sign_in = SignIn {
                    server,
                    password: found.password,
                    provider: found.provider,
                    branding,
                };
                Ok((client, sign_in))
            }
        }
    }
}

pub fn client(address: &str, device: String) -> Result<Client> {
    Client::new(
        address,
        device,
        lumen_silo::Application {
            name: crate::NAME,
            id: crate::ID,
            version: env!("CARGO_PKG_VERSION"),
        },
    )
}

impl From<lumen_silo::Server> for crate::app::Server {
    fn from(server: lumen_silo::Server) -> Self {
        Self {
            url: server.url,
            name: server.name,
            login_subtitle: server.login_subtitle,
            accent: server.accent.as_deref().and_then(rune::hex),
        }
    }
}
pub trait KeyringMessage {
    fn toast_message(self) -> &'static str;
}
impl KeyringMessage for KeyringError {
    fn toast_message(self) -> &'static str {
        match self {
            Self::TooLong => tr("server_error.token_too_large"),
            Self::Denied if cfg!(target_os = "macos") => tr("server_error.keychain_denied"),
            Self::Denied => tr("server_error.keyring_denied"),
            _ if cfg!(target_os = "macos") => tr("server_error.keychain_unavailable"),
            _ => tr("server_error.keyring_unavailable"),
        }
    }
}
pub trait ErrorMessage {
    fn message(&self) -> String;
}
impl ErrorMessage for Error {
    fn message(&self) -> String {
        match self {
            Self::Address => tr("server_error.address"),
            Self::Connection => tr("server_error.connect"),
            Self::Timeout => tr("server_error.timeout"),
            Self::Response => tr("server_error.response"),
            Self::SavedLoginUnavailable if cfg!(target_os = "macos") => {
                tr("server_error.keychain_read")
            }
            Self::SavedLoginUnavailable => tr("server_error.keyring_read"),
            Self::Expired => tr("server_error.session_expired"),
            Self::Locked => tr("server_error.profile_locked"),
            Self::InstallationChanged => tr("server_error.installation_changed"),
            Self::PausedTimeout => tr("server_error.paused_too_long"),
            Self::Status(401, _) => tr("server_error.sign_in_failed"),
            Self::Status(403, _) => tr("server_error.forbidden"),
            Self::Status(404, _) => tr("server_error.not_found"),
            Self::Status(410, _) => tr("server_error.playback_ended"),
            Self::Status(429, Some(seconds)) => {
                return trf!("server_error.too_many_seconds", seconds);
            }
            Self::Status(429, _) => tr("server_error.too_many"),
            Self::Status(500.., _) => tr("server_error.unavailable"),
            Self::Status(code, _) => {
                return trf!("server_error.declined", code);
            }
            Self::Terminal(reason) => return trf!("player_error.refused", reason),
            Self::Rejected(reason) => match reason {
                Rejection::CodeInactive => tr("server_error.code_inactive"),
                Rejection::NoFile => tr("server_error.no_file"),
                Rejection::PlanRepeated => tr("player_error.plan_repeated"),
                Rejection::ProfileUnavailable => tr("player_error.profile_unavailable"),
                Rejection::Protocol => tr("player_error.protocol"),
                Rejection::Quality => tr("player_error.quality"),
                Rejection::RefreshedPin => tr("server_error.refreshed_pin"),
                Rejection::RefreshedRequest => tr("server_error.refreshed_request"),
                Rejection::RefreshedSubtitle => tr("server_error.refreshed_subtitle"),
                Rejection::RefusedAfterRefresh => tr("server_error.refused_after_refresh"),
                Rejection::RequestConflict => tr("server_error.request_conflict"),
                Rejection::RequestInvalid => tr("server_error.request_invalid"),
                Rejection::RequestQuota(None) => tr("server_error.request_quota"),
                Rejection::RequestQuota(Some(Quota {
                    used,
                    limit,
                    days: 1,
                })) => {
                    return trf!("server_error.request_quota_day", used, limit);
                }
                Rejection::RequestQuota(Some(Quota { used, limit, days })) => {
                    return trf!("server_error.request_quota_days", used, limit, days);
                }
                Rejection::RequestUnconfirmed => tr("server_error.request_unconfirmed"),
                Rejection::RequestsBlocked => tr("server_error.requests_blocked"),
                Rejection::RequestsOff => tr("server_error.requests_off"),
                Rejection::RoutesFailed => tr("player_error.routes_failed"),
                Rejection::SignInDeclined => tr("server_error.sign_in_declined"),
                Rejection::StreamAuth => tr("player_error.stream_auth"),
                Rejection::StreamFormat => tr("player_error.stream_format"),
                Rejection::SubtitleFormat => tr("player_error.subtitle_format"),
                Rejection::SubtitleTrack => tr("player_error.subtitle_track"),
                Rejection::VersionChanged => tr("player_error.version_changed"),
                Rejection::VersionGone => tr("server_error.version_gone"),
                Rejection::VersionLock => tr("player_error.version_lock"),
                Rejection::WrongPin => tr("server_error.wrong_pin"),
            },
        }
        .into()
    }
}
