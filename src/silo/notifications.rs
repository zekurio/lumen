//! The read cutoff is a cursor supplied by Silo. Reusing the one from the
//! displayed snapshot leaves notifications received since it unread.

use reqwest::Method;
use serde::Deserialize;

use super::{Client, Result};
use crate::model::Id;

#[derive(Deserialize, Default)]
pub struct Inbox {
    pub items: Vec<Notification>,
    pub read_cutoff: String,
}

#[derive(Deserialize)]
pub struct Notification {
    pub id: Id,
    pub series_id: Option<Id>,
    pub series_title: Option<String>,
    pub episode_title: Option<String>,
    pub season_number: Option<u32>,
    pub episode_number: Option<u32>,
    pub read_at: Option<String>,
    pub created_at: String,
    #[serde(rename = "type")]
    pub kind: String,
}

impl Notification {
    pub fn label(&self) -> String {
        self.series_title
            .clone()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| self.kind.replace('_', " "))
    }

    pub fn detail(&self) -> String {
        let mut words = Vec::new();
        if let (Some(season), Some(episode)) = (self.season_number, self.episode_number) {
            words.push(format!("S{season} E{episode}"));
        }
        if let Some(title) = &self.episode_title
            && !title.is_empty()
        {
            words.push(title.clone());
        }
        if let Some(date) = self.created_at.get(..10) {
            words.push(date.to_owned());
        }
        words.join(" · ")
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
