//! Viewer requests to the providers configured by the Silo administrator.
//! Only Silo sees provider credentials. Keep result ids opaque.

use serde::Deserialize;
use serde_json::json;

use super::{Client, Error, Result};

#[derive(Deserialize)]
struct Status {
    enabled: bool,
    allowed: bool,
    state: String,
}

#[derive(Deserialize)]
pub struct SearchResults {
    pub results: Vec<Candidate>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct Candidate {
    id: String,
    pub provider: String,
    pub language: String,
    pub release_name: String,
    pub format: String,
    pub hearing_impaired: bool,
    score: f64,
}

#[derive(Deserialize)]
struct Download {
    subtitle: Stored,
}

#[derive(Deserialize)]
struct Stored {
    id: String,
    media_file_id: String,
}

impl Client {
    pub fn subtitle_providers(&self) -> Result<bool> {
        let status: Status = self.get(&["subtitles", "providers", "status"], &[])?;
        Ok(status.allowed && status.enabled && status.state == "available")
    }

    pub fn find_subtitles(&self, file: &str, language: &str) -> Result<SearchResults> {
        self.post(
            &["subtitles", "search"],
            json!({"media_file_id": file, "languages": [language]}),
        )
    }

    pub fn download_subtitle(&self, file: &str, chosen: &Candidate) -> Result<String> {
        let response: Download = self.post(
            &["subtitles", "download"],
            json!({
                "media_file_id": file, "provider": chosen.provider,
                "subtitle_id": chosen.id, "language": chosen.language,
                "release_name": chosen.release_name, "score": chosen.score,
                "hearing_impaired": chosen.hearing_impaired,
            }),
        )?;
        if response.subtitle.media_file_id != file || response.subtitle.id.is_empty() {
            return Err(Error::Response);
        }
        Ok(response.subtitle.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::silo::{auth::Credentials, test_server::Server};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn provider_download_keeps_the_result_identity_and_never_replays() {
        let count = Arc::new(AtomicUsize::new(0));
        let downloads = count.clone();
        let server = Server::new(move |path, headers, body| {
            if path.ends_with("/refresh") {
                return (
                    200,
                    serde_json::to_vec(&json!({
                        "access_token":"new","refresh_token":"new2","expires_in":3600
                    }))
                    .unwrap(),
                );
            }
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("x-profile-id: viewer")
            );
            let response = match path {
                "/api/v2/subtitles/providers/status" => {
                    json!({"enabled":true, "allowed":true,"state":"available"})
                }
                "/api/v2/subtitles/search" => {
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(body).unwrap(),
                        json!({"media_file_id":"cut", "languages":["pt-BR"]})
                    );
                    json!({"warnings":["partial results"],"results":[{
                        "id":"a/b=2","language":"pt-BR","provider":"local","release_name":"Cut B",
                        "score":12.5,"hearing_impaired":true,"format":"srt"
                    }]})
                }
                "/api/v2/subtitles/download" => {
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(body).unwrap(),
                        json!({
                            "media_file_id":"cut","subtitle_id":"a/b=2","language":"pt-BR","provider":"local",
                            "release_name":"Cut B","score":12.5,"hearing_impaired":true
                        })
                    );
                    if downloads.fetch_add(1, Ordering::SeqCst) == 0 {
                        return (401, vec![]);
                    }
                    json!({"subtitle":{"id":"99","media_file_id":"cut"}})
                }
                _ => panic!("unexpected operation"),
            };
            (200, serde_json::to_vec(&response).unwrap())
        });
        let client = Client::new(&server.url(), crate::silo::id())
            .unwrap()
            .with_login(Credentials {
                access_token: "test".into(),
                refresh_token: "second".into(),
                expires_in: 3600,
            })
            .unwrap()
            .as_profile("viewer", None);
        assert!(client.subtitle_providers().unwrap());
        let found = client.find_subtitles("cut", "pt-BR").unwrap();
        assert_eq!(found.warnings.len(), 1);
        let chosen = &found.results[0];
        assert!(matches!(
            client.download_subtitle("cut", chosen),
            Err(Error::Message(_))
        ));
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(client.download_subtitle("cut", chosen).unwrap(), "99");
    }
}
