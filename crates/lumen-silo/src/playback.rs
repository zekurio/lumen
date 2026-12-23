//! An attempt owns its request identity, current plan and sequence counter.
//! The network worker is the sole writer. A plan transition never resets
//! progress sequencing or changes the installation that owns a session.

mod capabilities;
mod plan;

use super::{Client, Error, Result, id};
use lumen_catalog::Id;
use lumen_media::{Capabilities, Media};
use plan::Decision;
pub use plan::{Plan, Quality, Source, Subtitle, Subtitles, Track, Tracks};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Clone)]
pub struct Start {
    pub capabilities: Capabilities,
    pub quality: String,
    pub fixed_file: bool,
    pub preparation: Option<crate::party::Preparation>,
    pub position: Option<f64>,
    pub audio: Option<usize>,
    /// Reserve local persistence for opt-in integration checks.
    pub disposable: bool,
}

#[derive(Clone, Debug)]
pub enum Replan {
    Seek,
    Reconnect,
    Audio(usize),
    Subtitle(Option<usize>),
    StoredSubtitle { file: Id, id: Id },
    Quality(String),
    Failure(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub position: f64,
    pub paused: bool,
}

pub struct Session {
    client: Client,
    common: Value,
    plan_attempt: String,
    tried: Vec<String>,
    failures: u8,
    pub plan: Plan,
    pub quality: String,
    sequence: u64,
    preparing: bool,
    stopped: bool,
}

#[derive(Deserialize)]
struct Receipt {
    outcome: String,
}

/// Start and replan deduplicate by the identity and *exact* body. A lost
/// response can therefore be recovered without creating another session.
fn retry<T>(mut f: impl FnMut() -> Result<T>) -> Result<T> {
    match f() {
        Err(Error::Timeout | Error::Connection | Error::Status(503, _)) => f(),
        result => result,
    }
}

impl Session {
    pub fn start(client: &Client, file: &str, options: Start) -> Result<Self> {
        let mut common = capabilities::negotiate(client, options.capabilities)?;
        common["playback_attempt_id"] = json!(id());
        let quality = if options.quality.is_empty() {
            "auto".into()
        } else {
            options.quality
        };
        let mut request = common.clone();
        request["file_id"] = json!(file);
        request["profile_id"] = json!(client.profile().ok_or(Error::Locked)?);
        request["quality_preference"] = json!(quality);
        request["subtitle_fidelity_preference"] = json!("compatible");
        if let Some(preparation) = &options.preparation {
            request["watch_party_preparation"] = json!(preparation);
        }
        if options.fixed_file || options.preparation.is_some() {
            if !common["client_features"]
                .as_array()
                .is_some_and(|fs| fs.iter().any(|f| f == "fixed_media_file_v1"))
            {
                return Err(Error::Rejected(crate::Rejection::VersionLock));
            }
            request["allow_alternate_versions"] = json!(false);
        }
        // Omission tells Silo to resolve resume and track preferences. Zero
        // has a different meaning, used for an explicit restart.
        if let Some(position) = options.position {
            request["start_position"] = json!(position);
        }
        if let Some(audio) = options.audio {
            request["audio_track_index"] = json!(audio);
        }
        if options.disposable {
            request["progress_persistence"] = json!("client");
            request["start_position"] = json!(options.position.unwrap_or(0.));
        }
        let decision: Decision = retry(|| client.post(&["playback", "start"], request.clone()))?;
        let plan = decision.plan()?;
        let tried = vec![plan.plan_attempt_key.clone()];
        Ok(Self {
            client: client.clone(),
            common,
            plan_attempt: id(),
            tried,
            failures: 0,
            plan,
            quality,
            sequence: 0,
            stopped: false,
            preparing: options.preparation.is_some(),
        })
    }

    pub fn media(&self) -> Result<Media> {
        self.plan.media(&self.client)
    }

    pub fn replan(&mut self, operation: &Replan, position: f64) -> Result<()> {
        let Replan::StoredSubtitle { file, id } = operation else {
            return self.request_plan(operation, position);
        };
        if *file != self.plan.effective_media_file_id {
            return Err(Error::Rejected(crate::Rejection::VersionChanged));
        }
        // A pick may be queued behind a plan change. Find the stable stored
        // id in the current inventory, never reuse the old row number.
        if let Some(i) = self.plan.stored_index(id) {
            return self.request_plan(&Replan::Subtitle(Some(i)), position);
        }
        // A just-downloaded track is missing from the frozen inventory.
        // Carry over the old selection, then resolve the id in the reply.
        self.request_plan(operation, position)?;
        if self.plan.effective_media_file_id == *file
            && let Some(i) = self.plan.stored_index(id)
            && Some(i) != self.plan.subtitle_index()
        {
            match self.request_plan(&Replan::Subtitle(Some(i)), position) {
                // The refresh succeeded, so the decoder still needs the
                // newer plan even when this particular pick was rejected.
                Err(Error::Rejected(_) | Error::Status(422, _)) => {}
                other => other?,
            }
        }
        Ok(())
    }

    fn request_plan(&mut self, operation: &Replan, position: f64) -> Result<()> {
        let mut tracks = self.plan.selected_tracks.clone();
        let mut quality = self.quality.clone();
        let mut request = self.common.clone();
        let intent = match operation {
            Replan::Seek => "seek_reanchor",
            // A transport outage says nothing about codec support. A no-op
            // track change can reopen the same route. A progressive remux
            // instead needs a new timeline anchored at the saved position.
            Replan::Reconnect if self.plan.delivery == "server_remux_progressive" => {
                "seek_reanchor"
            }
            Replan::Reconnect => "track_change",
            Replan::Audio(index) => {
                tracks.audio = Some(Track {
                    id: format!("file:{}:audio:{index}", self.plan.effective_media_file_id),
                    index: *index,
                });
                "track_change"
            }
            Replan::StoredSubtitle { .. } => "track_change",
            Replan::Subtitle(index) => {
                tracks.subtitle = match index {
                    Some(i) => {
                        let entry = self
                            .plan
                            .subtitle
                            .inventory
                            .get(*i)
                            .filter(|s| !s.unplayable)
                            .ok_or(Error::Rejected(crate::Rejection::SubtitleTrack))?;
                        Some(Track {
                            id: entry.track_id.clone(),
                            index: entry.combined_index,
                        })
                    }
                    None => None,
                };
                "track_change"
            }
            Replan::Quality(label) => {
                if label != "auto"
                    && !self
                        .plan
                        .available_qualities
                        .iter()
                        .any(|q| q.label == *label)
                {
                    return Err(Error::Rejected(crate::Rejection::Quality));
                }
                quality.clone_from(label);
                "quality_change"
            }
            Replan::Failure(reason) => {
                if self.failures >= 3 {
                    return Err(Error::Rejected(crate::Rejection::RoutesFailed));
                }
                self.failures += 1;
                request["failure"] = json!({"classification":reason});
                "failure_recovery"
            }
        };
        request["operation"] = json!(intent);
        request["quality_preference"] = json!(quality);
        request["selected_tracks"] = json!(tracks);
        request["position_seconds"] = json!(position.max(0.));
        request["replan_request_id"] = json!(id());
        request["failed_plan_id"] = json!(self.plan.plan_id);
        request["plan_attempt_id"] = json!(self.plan_attempt);
        request["plan_attempt_key"] = json!(self.plan.plan_attempt_key);
        request["attempted_plan_keys"] = json!(self.tried);
        request["attempt_count"] = json!(self.failures.max(1));
        let decision: Decision = retry(|| {
            self.client.post(
                &["playback", &self.plan.session_id, "replan"],
                request.clone(),
            )
        })?;
        let plan = decision.plan()?;
        if plan.session_id != self.plan.session_id {
            return Err(Error::Response);
        }
        if matches!(operation, Replan::Failure(_)) && self.tried.contains(&plan.plan_attempt_key) {
            return Err(Error::Rejected(crate::Rejection::PlanRepeated));
        }
        if !matches!(
            operation,
            Replan::Failure(_) | Replan::Seek | Replan::Reconnect
        ) {
            self.tried.clear();
            self.failures = 0;
        }
        if !self.tried.contains(&plan.plan_attempt_key) {
            if self.tried.len() >= 16 {
                self.tried.remove(0);
            }
            self.tried.push(plan.plan_attempt_key.clone());
        }
        self.plan = plan;
        self.quality = quality;
        self.plan_attempt = id();
        Ok(())
    }

    fn sample(&mut self, sample: Option<Sample>) -> Value {
        let mut body = json!({"installation_id":self.common["installation_id"]});
        if let Some(sample) = sample {
            self.sequence += 1;
            body["sequence"] = json!(self.sequence);
            body["position"] = json!(sample.position.max(0.));
            body["is_paused"] = json!(sample.paused);
        }
        body
    }

    pub fn progress(&mut self, sample: Sample) -> Result<()> {
        let body = self.sample(Some(sample));
        let result: Receipt = self
            .client
            .post(&["playback", &self.plan.session_id, "progress"], body)?;
        match result.outcome.as_str() {
            // The server intentionally withholds progress until the
            // scheduled start activates a prepared episode.
            "stale_sample" if self.preparing => Ok(()),
            "applied" | "replayed" => {
                self.preparing = false;
                Ok(())
            }
            _ => Err(Error::Response),
        }
    }

    pub fn stop(&mut self, sample: Option<Sample>) -> Result<()> {
        if self.stopped {
            return Ok(());
        }
        self.stopped = true;
        let mut body = self.sample(sample);
        body["stop_id"] = json!(id());
        let receipt: Receipt = retry(|| {
            self.client
                .delete(&["playback", &self.plan.session_id], body.clone())
        })?;
        match receipt.outcome.as_str() {
            "stopped" | "replayed" => Ok(()),
            _ => Err(Error::Response),
        }
    }

    /// A definitive response from the server says this session no longer
    /// exists. A subsequent Drop must not try to stop it on a new server.
    pub fn ended(&mut self) {
        self.stopped = true;
    }

    pub fn event(&self, name: &'static str) -> Result<()> {
        let body = json!({
            "protocol_version":3, "installation_id":self.common["installation_id"],"event_id":id(),"event":name,
            "playback_attempt_id":self.common["playback_attempt_id"],"session_id":self.plan.session_id,
            "plan_id":self.plan.plan_id,"plan_attempt_id":self.plan_attempt,"plan_attempt_key":self.plan.plan_attempt_key,
            "output_context_id":"desktop","diagnostics":{},
        });
        self.client.mutate(
            reqwest::Method::POST,
            &["playback", "route-events"],
            Some(body),
        )
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // A superseded or failed decoder may never produce a credible sample.
        // Release the server's resources without inventing a resume point.
        let _ = self.stop(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::Server;

    fn decision(name: &str, stored: &[u64], selected: Option<usize>) -> Value {
        let tracks: Vec<_> = stored
            .iter()
            .enumerate()
            .map(|(i, id)| {
                json!({
                    "track_id":format!("track-{i}"), "combined_index":i, "stored_subtitle_id":id,
                    "source":"downloaded", "forced":false, "default":false, "hearing_impaired":false
                })
            })
            .collect();
        let selection = selected.map(|i| json!({"id":format!("track-{i}"),"index":i}));
        json!({
            "protocol_version":3, "session_id":"playing", "outcome":"playable",
            "playback_plan":{
                "protocol_version":3, "session_id":"playing", "plan_id":name,
                "plan_attempt_key":name, "effective_media_file_id":"cut",
                "delivery":"original_http", "source":{"duration_seconds":90.},
                "timeline":{"source_start_seconds":17.,"player_start_seconds":17.,
                    "timeline_offset_seconds":0.,"can_seek_anywhere":true},
                "stream":{"url":"/stream","protocol":"http_progressive","headers":{},"header_refresh":"none"},
                "selected_tracks":{"subtitle":selection},
                "subtitle":{"mode":"off","inventory":tracks}, "available_qualities":[]
            }
        })
    }

    #[test]
    fn stored_subtitles_follow_their_identity_across_inventory_changes() {
        let mut step = 0;
        let server = Server::new(move |path, _, body| {
            let response = match path {
                "/api/v2/playback/capabilities" => json!({
                    "state":"available","installation_id":"a","protocol_versions":[3],
                    "features":["playback_plan_v3"]
                }),
                "/api/v2/playback/start" => decision("start", &[33, 41], Some(0)),
                "/api/v2/playback/playing/replan" => {
                    let request: Value = serde_json::from_slice(body).unwrap();
                    assert_eq!(request["position_seconds"], 17.);
                    assert_eq!(request["operation"], "track_change");
                    let chosen = &request["selected_tracks"]["subtitle"];
                    step += 1;
                    match step {
                        1 => {
                            // Refresh carries the old choice, even though a
                            // different track is now at its former ordinal.
                            assert_eq!(chosen["id"], "track-0");
                            decision("refresh", &[41, 52, 65], None)
                        }
                        2 => {
                            assert_eq!(*chosen, json!({"id":"track-2","index":2}));
                            assert_eq!(request["failed_plan_id"], "refresh");
                            decision("pick-new", &[41, 52, 65], Some(2))
                        }
                        3 => {
                            // A queued pick for 41 used to mean ordinal 1.
                            assert_eq!(*chosen, json!({"id":"track-0","index":0}));
                            decision("pick-old", &[41, 52, 65], Some(0))
                        }
                        _ => panic!("unexpected replan"),
                    }
                }
                "/api/v2/playback/playing" => {
                    assert_eq!(step, 3);
                    json!({"outcome":"stopped"})
                }
                _ => panic!("unexpected endpoint"),
            };
            (200, serde_json::to_vec(&response).unwrap())
        });
        let client = Client::for_test(&server.url(), id())
            .unwrap()
            .as_profile("viewer", None);
        let mut session = Session::start(&client, "cut", Start::default()).unwrap();
        let pick = |file: &str, id: &str| Replan::StoredSubtitle {
            file: file.into(),
            id: id.into(),
        };
        assert!(session.replan(&pick("another", "41"), 17.).is_err());
        session.replan(&pick("cut", "65"), 17.).unwrap();
        assert_eq!(session.plan.subtitle_index(), Some(2));
        session.replan(&pick("cut", "41"), 17.).unwrap();
        assert_eq!(session.plan.subtitle_index(), Some(0));
        session.stop(None).unwrap();
    }

    #[test]
    fn only_an_untouched_file_needs_its_dolby_vision_metadata() {
        let client = Client::for_test("http://127.0.0.1:9", id()).unwrap();
        let media = |delivery: &str| {
            let mut answer = decision("start", &[], None);
            let plan = &mut answer["playback_plan"];
            plan["delivery"] = json!(delivery);
            plan["source"]["dolby_vision_profile"] = json!(5);
            let decision: Decision = serde_json::from_value(answer).unwrap();
            decision.plan().unwrap().media(&client).unwrap()
        };
        assert_eq!(media("original_http").dolby_vision, Some(5));
        assert_eq!(media("server_remux_progressive").dolby_vision, None);
    }
}
