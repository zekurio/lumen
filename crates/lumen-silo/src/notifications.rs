//! The read cutoff is a cursor supplied by Silo. Reusing the one from the
//! displayed snapshot leaves notifications received since it unread.

use reqwest::Method;
use serde::Deserialize;

use super::{Client, Result};
use lumen_catalog::{Id, ImageRef};

#[derive(Deserialize, Default)]
pub struct Inbox {
    pub items: Vec<Notification>,
    pub read_cutoff: String,
}

#[derive(Deserialize)]
pub struct Notification {
    pub id: Id,
    pub series_id: Option<Id>,
    #[serde(default)]
    reason_flags: serde_json::Value,
    pub series_title: Option<String>,
    pub episode_title: Option<String>,
    poster_url: Option<String>,
    pub season_number: Option<u32>,
    pub episode_number: Option<u32>,
    pub read_at: Option<String>,
    pub created_at: String,
    #[serde(rename = "type")]
    pub kind: String,
}

impl Notification {
    /// The title's poster. Account notices and requests that are still open come without one.
    pub fn poster(&self) -> Option<ImageRef> {
        self.poster_url
            .clone()
            .filter(|url| !url.trim().is_empty())
            .map(ImageRef::new)
    }

    pub fn flag(&self, key: &str) -> Option<&str> {
        self.reason_flags
            .get(key)?
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }
}

impl Client {
    pub fn unread(&self) -> Result<u32> {
        #[derive(Deserialize)]
        struct Count {
            count: u32,
        }
        Ok(self
            .get::<Count>(&["notifications", "unread-count"], &[])?
            .count)
    }
    pub fn inbox(&self) -> Result<Inbox> {
        self.get(&["notifications"], &[("limit", "30")])
    }
    pub fn read_notifications(&self, id: Option<&str>, through: &str) -> Result<()> {
        if let Some(id) = id {
            self.mutate(Method::POST, &["notifications", id, "read"], None)
        } else {
            self.mutate(
                Method::POST,
                &["notifications", "read-all"],
                Some(serde_json::json!({"through":through})),
            )
        }
    }
}
