//! The desktop's media-server boundary. The saved backend selects discovery.
//! Only Silo ships today. Keep its URLs, response types and authentication
//! protocol inside the adapter.

use serde::{Deserialize, Serialize};

use crate::app::Server;
pub use crate::silo::{
    Artwork, Candidate, Client, DeviceLogin, DeviceStatus, Error, Image, Inbox, Previews, Result,
    SearchResults, dashboard, playback,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Silo,
}

impl Backend {
    pub fn name(self) -> &'static str {
        match self {
            Self::Silo => "Silo",
        }
    }

    /// Runs on the connection worker before any saved login is considered.
    pub fn connect(self, address: &str, device: String) -> Result<(Client, SignIn)> {
        match self {
            Self::Silo => {
                let client = Client::new(address, device)?;
                let sign_in = client.discover()?;
                Ok((client, sign_in))
            }
        }
    }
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
