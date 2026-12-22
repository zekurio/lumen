//! The subset of the v3 decision needed to execute a plan. Deliberately
//! avoid Debug on streams, artifacts and plans. Their URLs can contain grants.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{Client, Error, Result};
use crate::i18n::{tr, trf};
use crate::model::{Id, PlayMethod, SubtitleTrack};

#[derive(Deserialize)]
pub(super) struct Decision {
    protocol_version: u32,
    outcome: String,
    session_id: Option<Id>,
    playback_plan: Option<Plan>,
    terminal: Option<Terminal>,
}

#[derive(Deserialize)]
struct Terminal {
    reason: String,
    message: String,
}

impl Decision {
    pub fn plan(self) -> Result<Plan> {
        if self.protocol_version != 3 {
            return Err(Error::Response);
        }
        match self.outcome.as_str() {
            "playable" => {
                let plan = self.playback_plan.ok_or(Error::Response)?;
                if plan.protocol_version != 3
                    || plan.session_id.is_empty()
                    || self.session_id.as_ref() != Some(&plan.session_id)
                    || plan.effective_media_file_id.is_empty()
                    || plan.plan_id.is_empty()
                    || plan.plan_attempt_key.is_empty()
                    || plan.timeline.player_start_seconds < 0.
                    || plan.timeline.source_start_seconds < 0.
                {
                    return Err(Error::Response);
                }
                Ok(plan)
            }
            "adaptation_unavailable" => {
                let terminal = self.terminal.ok_or(Error::Response)?;
                let reason = if terminal.message.is_empty() {
                    terminal.reason.replace('_', " ")
                } else {
                    terminal.message
                };
                Err(Error::Terminal(trf!(
                    "Silo could not play this title. {reason}",
                    reason
                )))
            }
            _ => Err(Error::Response),
        }
    }
}

#[derive(Deserialize)]
pub struct Plan {
    protocol_version: u32,
    pub session_id: Id,
    pub plan_id: Id,
    pub plan_attempt_key: Id,
    pub effective_media_file_id: Id,
    pub delivery: String,
    pub timeline: Timeline,
    pub source: Source,
    stream: Stream,
    pub selected_tracks: Tracks,
    pub subtitle: Subtitles,
    pub available_qualities: Vec<Quality>,
    pub active_quality: Option<String>,
}

#[derive(Deserialize)]
pub struct Source {
    pub duration_seconds: Option<f64>,
}

#[derive(Clone, Deserialize)]
pub struct Quality {
    pub label: String,
    pub display_name: String,
}

#[derive(Deserialize)]
struct Stream {
    url: String,
    protocol: String,
    headers: HashMap<String, String>,
    header_refresh: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Track {
    pub id: String,
    pub index: usize,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Tracks {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<Track>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<Track>,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Timeline {
    pub source_start_seconds: f64,
    pub player_start_seconds: f64,
    pub timeline_offset_seconds: f64,
    pub can_seek_anywhere: bool,
    seek_window_start_seconds: Option<f64>,
    seek_window_end_seconds: Option<f64>,
}

impl Timeline {
    pub fn source_position(self, player: f64) -> f64 {
        (player + self.timeline_offset_seconds).max(0.)
    }

    pub fn local_seek(self, source: f64) -> Option<f64> {
        let local = source - self.timeline_offset_seconds;
        let inside = self
            .seek_window_start_seconds
            .zip(self.seek_window_end_seconds)
            .is_some_and(|(lo, hi)| (lo..=hi).contains(&source));
        (local >= 0. && (self.can_seek_anywhere || inside)).then_some(local)
    }
}

#[derive(Deserialize)]
pub struct Subtitles {
    mode: String,
    pub inventory: Vec<Subtitle>,
    embedded: Option<Embedded>,
    artifact: Option<Artifact>,
}

#[derive(Deserialize)]
struct Embedded {
    stream_index: i64,
}

#[derive(Deserialize)]
struct Artifact {
    url: String,
    timing_origin_seconds: f64,
    format: String,
}

#[derive(Deserialize)]
pub struct Subtitle {
    pub track_id: String,
    pub combined_index: usize,
    pub stored_subtitle_id: Option<u64>,
    source: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub language: String,
    pub forced: bool,
    pub default: bool,
    pub hearing_impaired: bool,
    #[serde(default)]
    pub unplayable: bool,
}

impl Subtitle {
    pub fn track(&self) -> SubtitleTrack {
        SubtitleTrack {
            index: self.combined_index as u32,
            stored_id: self.stored_subtitle_id.map(|id| id.to_string()),
            unavailable: self.unplayable,
            language: self.language.clone(),
            codec: self.codec.clone(),
            forced: self.forced,
            hearing_impaired: self.hearing_impaired,
            external: self.source != "embedded",
            default: self.default,
        }
    }
}

pub enum SubtitleSource {
    None,
    Embedded(i64),
    Text { content: String, delay: f64 },
}

/// The decoder receives only the granted stream and any selected subtitle,
/// never the access token, refresh token, or profile proof.
pub struct Media {
    pub url: reqwest::Url,
    pub original: bool,
    pub hls: bool,
    pub audio: usize,
    pub subtitle: SubtitleSource,
    pub start: f64,
}

impl Plan {
    pub fn method(&self) -> Result<PlayMethod> {
        match (self.delivery.as_str(), self.stream.protocol.as_str()) {
            ("original_http", "http_progressive") => Ok(PlayMethod::DirectPlay),
            ("server_remux_progressive", "http_progressive") | ("server_remux_hls", "hls") => {
                Ok(PlayMethod::DirectStream)
            }
            ("server_transcode_hls", "hls") => Ok(PlayMethod::Transcode),
            _ => Err(Error::Message(
                tr("Silo selected an unsupported stream format.").into(),
            )),
        }
    }

    pub fn audio(&self) -> usize {
        self.selected_tracks.audio.as_ref().map_or(0, |t| t.index)
    }
    pub fn subtitle_index(&self) -> Option<usize> {
        let selected = self.selected_tracks.subtitle.as_ref()?;
        self.subtitle
            .inventory
            .iter()
            .position(|t| t.track_id == selected.id)
    }

    pub fn stored_index(&self, id: &str) -> Option<usize> {
        let id = id.parse::<u64>().ok()?;
        self.subtitle
            .inventory
            .iter()
            .position(|t| t.stored_subtitle_id == Some(id) && !t.unplayable)
    }

    pub fn media(&self, client: &Client) -> Result<Media> {
        let original = self.method()? == PlayMethod::DirectPlay;
        if !self.stream.headers.is_empty() || self.stream.header_refresh != "none" {
            return Err(Error::Message(
                tr("Silo requested an unsupported stream authentication method.").into(),
            ));
        }
        let url = client.resolve(&self.stream.url)?;
        let subtitle = match self.subtitle.mode.as_str() {
            "off" | "burn_in" => SubtitleSource::None,
            "render" if original && self.subtitle.embedded.is_some() => {
                SubtitleSource::Embedded(self.subtitle.embedded.as_ref().unwrap().stream_index)
            }
            "render" | "convert" => {
                let artifact = self.subtitle.artifact.as_ref().ok_or(Error::Response)?;
                if !matches!(
                    artifact.format.as_str(),
                    "vtt" | "srt" | "ass" | "ssa" | "webvtt" | "subrip"
                ) {
                    return Err(Error::Message(
                        tr("Silo sent a subtitle format Lumen cannot display.").into(),
                    ));
                }
                let bytes = client.bytes(client.resolve(&artifact.url)?, 16 * 1024 * 1024)?;
                let content = String::from_utf8(bytes).map_err(|_| Error::Response)?;
                SubtitleSource::Text {
                    content,
                    delay: artifact.timing_origin_seconds - self.timeline.timeline_offset_seconds,
                }
            }
            _ => return Err(Error::Response),
        };
        Ok(Media {
            url,
            original,
            hls: self.stream.protocol == "hls",
            audio: self.audio(),
            subtitle,
            start: self.timeline.player_start_seconds,
        })
    }
}
