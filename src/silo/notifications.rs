//! The read cutoff is a cursor supplied by Silo. Reusing the one from the
//! displayed snapshot leaves notifications received since it unread.

use reqwest::Method;
use serde::Deserialize;

use super::{Client, Result};
use crate::i18n::tr;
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
    #[serde(default)]
    reason_flags: serde_json::Value,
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
    fn flag(&self, key: &str) -> Option<&str> {
        self.reason_flags
            .get(key)?
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }

    fn event(&self) -> String {
        match self.kind.as_str() {
            "episode.available" => tr("inbox.new_episode"),
            "watchlist.available" => tr("inbox.from_watchlist"),
            "request.fulfilled" => tr("inbox.now_available"),
            "request.approved" => tr("inbox.request_approved"),
            "request.declined" => tr("inbox.request_declined"),
            "issue.resolved" => tr("inbox.issue_resolved"),
            "issue.dismissed" => tr("inbox.issue_dismissed"),
            "issue.reply" => tr("inbox.new_reply"),
            "webhook.auto_disabled" => tr("inbox.webhook_disabled"),
            "plugin_destination.auto_disabled" => tr("inbox.destination_disabled"),
            _ => return self.kind.replace(['_', '.'], " "),
        }
        .to_owned()
    }

    pub fn label(&self) -> String {
        self.series_title
            .clone()
            .filter(|v| !v.is_empty())
            .or_else(|| self.flag("title").map(str::to_owned))
            .unwrap_or_else(|| self.event())
    }

    pub fn detail(&self) -> String {
        let mut words = Vec::new();
        let event = self.event();
        if self.label() != event {
            words.push(event);
        }
        if self.kind == "request.declined"
            && let Some(reason) = self.flag("reason")
        {
            words.push(reason.to_owned());
        }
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
