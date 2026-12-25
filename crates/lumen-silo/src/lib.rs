//! Silo's native API. All calls run on workers. A client binds requests to one
//! server and one profile. Its clones share a single rotating token pair.

#![forbid(unsafe_code)]
mod artwork;
pub use artwork::ArtworkRequest;
mod auth;
mod catalog;
mod curation;
pub use curation::{Grants, Job};
pub mod dashboard;
mod http;
mod notifications;
pub use notifications::{Inbox, Notification};
pub mod party;
pub mod playback;
pub mod requests;
mod subtitles;
pub use subtitles::{Candidate, SearchResults};
mod trickplay;
pub use trickplay::{Preview, Previews};

pub use auth::{DeviceLogin, DeviceStatus, NewLogin};
pub use catalog::{Batch, Home, Languages, Remaining};
pub use http::{Client, Error, KeyringError, Rejection, Result};

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_server;

#[derive(Clone, Copy)]
pub struct Application {
    pub name: &'static str,
    pub version: &'static str,
    pub id: &'static str,
}

pub struct Server {
    pub url: String,
    pub name: String,
    pub login_subtitle: String,
    pub accent: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    pub user_code: String,
    pub verification_uri: String,
}

pub struct SignIn {
    pub server: Server,
    pub password: bool,
    pub provider: Option<String>,
    pub background: Option<String>,
}

/// Client-side collections have no server library ID.
pub const WATCHLIST: &str = "lumen:watchlist";
pub const FAVOURITES: &str = "lumen:favorites";

#[derive(Clone, Copy)]
pub enum Change {
    Watched(bool),
    Favourite(bool),
    Watchlist(bool),
    ClearProgress,
}
