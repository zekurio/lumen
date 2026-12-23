//! What the account may do beyond watching. The administrator role counts only on the primary
//! profile. Any other profile keeps the permissions assigned to the account.

use serde::Deserialize;
use serde_json::json;

use super::{Client, Result};

/// The administration a profile may offer for a title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grants {
    /// Open the playback history of everyone on the server.
    pub history: bool,
    /// Ask the server to read a title's metadata again.
    pub metadata: bool,
}

/// Work the server accepted and does in its own time.
#[derive(Deserialize)]
pub struct Job {
    pub id: String,
    state: String,
    terminal: bool,
}

impl Job {
    /// `None` while the server is still working, then whether it succeeded.
    pub fn outcome(&self) -> Option<bool> {
        self.terminal.then(|| self.state == "succeeded")
    }
}

impl Client {
    pub fn grants(&self, primary: bool) -> Result<Grants> {
        #[derive(Deserialize)]
        struct Account {
            role: String,
            #[serde(default)]
            permissions: Vec<String>,
        }
        let account: Account = self.get(&["account", "me"], &[])?;
        let admin = primary && account.role == "admin";
        Ok(Grants {
            history: admin,
            metadata: admin || account.permissions.iter().any(|p| p == "metadata_curation"),
        })
    }

    /// Rescans the title's folder and reads its metadata again, without rebuilding it.
    pub fn refresh_metadata(&self, id: &str) -> Result<Job> {
        self.post(
            &["admin", "items", id, "refresh-metadata"],
            json!({"mode": "quick"}),
        )
    }

    pub fn job(&self, id: &str) -> Result<Job> {
        self.get(&["admin", "jobs", id], &[])
    }

    /// The web page with everyone's playback of a film or an episode.
    pub fn history_link(&self, id: &str) -> Result<String> {
        let mut url = self.web_page(&["admin", "history"])?;
        url.query_pairs_mut().append_pair("media_item_id", id);
        Ok(url.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::Server;

    #[test]
    fn the_admin_role_counts_only_on_the_primary_profile() {
        for (role, permissions, primary, history, metadata) in [
            ("admin", json!([]), true, true, true),
            ("admin", json!([]), false, false, false),
            ("admin", json!(["metadata_curation"]), false, false, true),
            ("user", json!(["metadata_curation"]), true, false, true),
            ("user", json!(["marker_edit"]), true, false, false),
        ] {
            let body = json!({"role": role, "permissions": permissions});
            let server = Server::new(move |path, _, _| {
                assert_eq!(path, "/api/v2/account/me");
                (200, serde_json::to_vec(&body).unwrap())
            });
            let client = Client::for_test(&server.url(), "device".into())
                .unwrap()
                .as_profile("viewer", None);
            let grants = Grants { history, metadata };
            assert_eq!(client.grants(primary).unwrap(), grants, "{role} {primary}");
        }
    }

    #[test]
    fn a_refresh_is_followed_to_its_end() {
        let server = Server::new(|path, _, body| {
            let (state, terminal) = match path {
                "/api/v2/admin/items/episode/refresh-metadata" => {
                    assert_eq!(body, br#"{"mode":"quick"}"#);
                    ("queued", false)
                }
                "/api/v2/admin/jobs/job" => ("failed", true),
                _ => panic!("unexpected request {path}"),
            };
            let job = json!({"id": "job", "state": state, "terminal": terminal});
            (200, serde_json::to_vec(&job).unwrap())
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("viewer", None);
        let job = client.refresh_metadata("episode").unwrap();
        assert_eq!(job.outcome(), None);
        assert_eq!(client.job(&job.id).unwrap().outcome(), Some(false));
        assert_eq!(
            client.history_link("a b").unwrap(),
            format!("{}/admin/history?media_item_id=a+b", server.url())
        );
    }
}
