//! The read cutoff is a cursor supplied by Silo. Reusing the one from the
//! displayed snapshot leaves notifications received since it unread.

use reqwest::Method;
use serde::Deserialize;

use super::requests::{self, Media};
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
    /// The title's poster. A notice about a title outside the library names TMDB's, and an
    /// account notice comes without one.
    pub fn poster(&self) -> Option<ImageRef> {
        self.poster_url
            .clone()
            .filter(|url| !url.trim().is_empty())
            .map(ImageRef::new)
            .or_else(|| requests::poster(self.flag("poster_path")))
    }

    /// The film or series a notice about a request is about, by its TMDB id.
    pub fn requested(&self) -> Option<(Media, i64)> {
        if !self.kind.starts_with("request.") {
            return None;
        }
        let media = Media::deserialize(self.reason_flags.get("media_type")?).ok()?;
        let id = self.reason_flags.get("tmdb_id")?.as_i64()?;
        (id > 0).then_some((media, id))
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_notice_about_a_request_names_its_title() {
        let notice = |kind: &str, flags: serde_json::Value| -> Notification {
            serde_json::from_value(json!({
                "id": "1", "type": kind, "created_at": "", "reason_flags": flags
            }))
            .unwrap()
        };
        let flags = json!({"request_id": "7", "tmdb_id": 949, "media_type": "movie",
            "title": "Heat", "poster_path": "/heat.jpg"});
        let approved = notice("request.approved", flags.clone());
        assert_eq!(approved.requested(), Some((Media::Movie, 949)));
        assert_eq!(
            approved.poster().unwrap().address(),
            "https://image.tmdb.org/t/p/w500/heat.jpg"
        );
        assert_eq!(notice("episode.available", flags).requested(), None);
        for flags in [
            json!({}),
            json!({"tmdb_id": 949}),
            json!({"tmdb_id": 0, "media_type": "movie"}),
            json!({"tmdb_id": 949, "media_type": "album", "poster_path": "http://x/a.jpg"}),
        ] {
            let notice = notice("request.declined", flags);
            assert!(notice.requested().is_none() && notice.poster().is_none());
        }
    }
}
