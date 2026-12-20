//! Silo's native API. All calls run on workers. A client binds requests to one
//! server and one profile. Its clones share a single rotating token pair.

mod artwork;
pub use artwork::{Artwork, Image};
mod auth;
mod catalog;
pub use catalog::{Change, FAVOURITES, WATCHLIST};
mod http;
mod notifications;
pub use notifications::Inbox;
pub mod playback;
mod subtitles;
pub use subtitles::{Candidate, SearchResults};
mod trickplay;
pub use trickplay::Previews;

pub use auth::{DeviceLogin, DeviceStatus};
pub use http::{Client, Error, Result};

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
mod smoke;
#[cfg(test)]
pub(crate) mod test_server;
