//! Watch Together. Room proofs never enter URLs or the saved login.
mod socket;
pub use socket::{Connection, Event, Message, Transport};

use super::{Client, Error, Result, http::decode, id};
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::{Value, json};

const BASE: &str = "watch-together";
const PROTOCOL: &str = "silo.room.v2";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Capabilities {
    state: String,
    allowed: bool,
    socket_protocol: String,
    pub staged_selection: bool,
    pub lobby_ready: bool,
    pub selection_mode_switch: bool,
    pub stop_playback: bool,
    pub party_upgrades: bool,
}

impl Client {
    pub fn party_capabilities(&self) -> Result<Option<Capabilities>> {
        let c: Capabilities = self.get(&[BASE, "capabilities"], &[])?;
        Ok((c.allowed && c.state == "available" && c.socket_protocol == PROTOCOL).then_some(c))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Member {
    pub display_name: String,
    pub is_host: bool,
    pub is_self: bool,
    pub connected: bool,
    pub lobby_ready: bool,
    pub is_ready: bool,
    pub is_buffering: bool,
    pub is_syncing: bool,
}

// The HTTP projection uses strings. Raw socket snapshots use JSON integers.
fn media_id<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<String>, D::Error> {
    match Value::deserialize(d)? {
        Value::Null => Ok(None),
        Value::String(s) if !s.is_empty() => Ok(Some(s)),
        Value::Number(n) if n.is_u64() => Ok(Some(n.to_string())),
        _ => Err(serde::de::Error::custom("invalid media id")),
    }
}

#[derive(Deserialize)]
pub struct UpNext {
    pub transition_id: String,
    starts_at: String,
    #[serde(skip)]
    pub deadline: Option<std::time::Instant>,
}

#[derive(Clone, serde::Serialize)]
pub struct Preparation {
    room_id: String,
    transition_id: String,
}

#[derive(Default, Deserialize)]
pub struct Room {
    pub room_id: String,
    pub phase: String,
    pub playback_state: String,
    pub generation: u64,
    pub selection_mode: String,
    pub selection_revision: u64,
    pub selected_content_id: Option<String>,
    #[serde(default, deserialize_with = "media_id")]
    pub selected_file_id: Option<String>,
    #[serde(default, deserialize_with = "media_id")]
    pub selected_library_id: Option<String>,
    pub code: String,
    pub invite_path: Option<String>,
    pub anchor_position_seconds: f64,
    pub self_can_manage_room: bool,
    pub self_can_control_transport: bool,
    pub self_can_seek: Option<bool>,
    pub guest_control_policy: String,
    #[serde(default)]
    pub guests_can_seek: bool,
    #[serde(default)]
    pub self_ignore_wait: bool,
    pub attached_session_id: Option<String>,
    #[serde(default)]
    pub members: Vec<Member>,
    pub resume_position_seconds: Option<f64>,
    pub up_next: Option<UpNext>,
    #[serde(default)]
    pub preparation_pending: bool,
}

#[derive(Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    pub voted_by_me: bool,
    pub vote_count: u32,
}

#[derive(Clone)]
pub struct Access {
    client: Client,
    room_id: String,
    token: String,
}

#[derive(Clone)]
pub enum Action {
    Stage(String, Option<String>),
    Select(String, Option<String>),
    Start,
    Stop,
    Mode(bool),
    Policy {
        play: bool,
        seek: bool,
    },
    Suggest {
        content: String,
        kind: String,
        title: String,
    },
    Vote(String, bool),
    Promote(String),
    Close,
}

#[derive(Deserialize)]
struct Receipt {
    room: Room,
    room_access_token: String,
}

fn mode(vote: bool) -> &'static str {
    if vote { "vote" } else { "host_pick" }
}

// An invitation is a credential for a particular installation, including
// the reverse proxy prefix. Never forward a link from another server.
fn join_body(client: &Client, input: &str) -> Result<Value> {
    let input = input.trim();
    if !input.contains("://") {
        if input.is_empty()
            || !input
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err(Error::Address);
        }
        return Ok(json!({"code":input.to_ascii_uppercase()}));
    }
    let url = Url::parse(input).map_err(|_| Error::Address)?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(Error::Address);
    }
    let single = |key: &str| {
        let mut values = url.query_pairs().filter(|(k, _)| k == key);
        let (_, v) = values.next().ok_or(Error::Address)?;
        if values.next().is_some() || v.is_empty() {
            return Err(Error::Address);
        }
        Ok(v.into_owned())
    };
    if url.scheme() == "silo" {
        if url.host_str() != Some("watch-party")
            || url.port().is_some()
            || !matches!(url.path(), "" | "/")
        {
            return Err(Error::Address);
        }
        let server = single("server")?;
        if !server.contains("://")
            || crate::http::address(&server)?
                .as_str()
                .trim_end_matches('/')
                != client.base()
        {
            return Err(Error::Address);
        }
    } else {
        let mut web = url.clone();
        web.set_query(None);
        if web.as_str() != format!("{}/rooms/join", client.base()) {
            return Err(Error::Address);
        }
    }
    Ok(json!({"join_token":single("token")?}))
}

impl Room {
    pub fn preparation(&self) -> Option<Preparation> {
        Some(Preparation {
            room_id: self.room_id.clone(),
            transition_id: self.up_next.as_ref()?.transition_id.clone(),
        })
    }

    pub fn invitation(&self, client: &Client) -> Option<String> {
        let path = self.invite_path.as_ref()?;
        if !self.self_can_manage_room || !path.starts_with("/rooms/join?token=") {
            return None;
        }
        let url = format!("{}{path}", client.base());
        join_body(client, &url).ok()?;
        Some(url)
    }
}

impl Access {
    pub fn enter(client: Client, code: Option<String>, vote: bool) -> Result<(Self, Room)> {
        let (path, body) = match code {
            Some(code) => ("join", join_body(&client, &code)?),
            None => ("rooms", json!({"room_id":id(),"selection_mode":mode(vote)})),
        };
        let r: Receipt = client.post(&[BASE, path], body.clone())?;
        if r.room_access_token.is_empty()
            || r.room.room_id.is_empty()
            || body.get("room_id").is_some_and(|v| v != &r.room.room_id)
        {
            return Err(Error::Response);
        }
        Ok((
            Self {
                client,
                room_id: r.room.room_id.clone(),
                token: r.room_access_token,
            },
            r.room,
        ))
    }

    fn send(
        &self,
        method: Method,
        path: &[&str],
        body: Option<Value>,
    ) -> Result<reqwest::blocking::Response> {
        let mut segments = vec![BASE, "rooms", &self.room_id];
        segments.extend_from_slice(path);
        let mut url = self.client.endpoint(&segments)?;
        if path == ["suggestions"] && method == Method::GET {
            url.query_pairs_mut().append_pair("limit", "200");
        }
        self.client.authorized(method, url, body, Some(&self.token))
    }

    pub fn suggestions(&self) -> Result<Vec<Suggestion>> {
        #[derive(Deserialize)]
        struct List {
            items: Vec<Suggestion>,
        }
        Ok(decode::<List>(self.send(Method::GET, &["suggestions"], None)?)?.items)
    }

    pub fn change(&mut self, action: Action) -> Result<Option<Room>> {
        use Action::*;
        let response = match action {
            Close => {
                self.send(Method::DELETE, &[], None)?;
                return Ok(None);
            }
            Stage(ref content, ref file) | Select(ref content, ref file) => {
                let mut body = json!({"content_id":content});
                if let Some(file) = file {
                    body["file_id"] = json!(file);
                }
                let op = if matches!(action, Stage(..)) {
                    "staged-selection"
                } else {
                    "selection"
                };
                self.send(Method::PUT, &[op], Some(body))?
            }
            Start => self.send(Method::POST, &["playback", "start"], None)?,
            Stop => self.send(Method::POST, &["playback", "stop"], None)?,
            Mode(vote) => self.send(
                Method::PATCH,
                &["selection-mode"],
                Some(json!({"selection_mode":mode(vote)})),
            )?,
            Policy { play, seek } => {
                let mut body =
                    json!({"guest_control_policy":if play {"guest_play_pause"} else {"host_only"}});
                if seek {
                    body["guests_can_seek"] = json!(true);
                }
                self.send(Method::PATCH, &["policy"], Some(body))?
            }
            Suggest {
                content,
                kind,
                title,
            } => {
                let body = json!({"suggestion_id":id(),"content_id":content,"content_type":kind,"title":title});
                self.send(Method::POST, &["suggestions"], Some(body))?;
                return Ok(None);
            }
            Vote(s, on) => {
                self.send(
                    if on { Method::POST } else { Method::DELETE },
                    &["suggestions", &s, "vote"],
                    None,
                )?;
                return Ok(None);
            }
            Promote(s) => self.send(
                Method::POST,
                &["suggestions", "promote"],
                Some(json!({"suggestion_id":s})),
            )?,
        };
        let r: Receipt = decode(response)?;
        if r.room.room_id != self.room_id || r.room_access_token.is_empty() {
            return Err(Error::Response);
        }
        self.token = r.room_access_token;
        Ok(Some(r.room))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::Server;

    #[test]
    fn invitations_stay_with_the_exact_installation() {
        let client = Client::for_test("https://media.example.org/proxy", "device".into()).unwrap();
        for link in [
            "https://media.example.org/proxy/rooms/join?token=test",
            "silo://watch-party?server=https%3A%2F%2Fmedia.example.org%2Fproxy&token=test",
        ] {
            assert_eq!(
                join_body(&client, link).unwrap(),
                json!({"join_token":"test"})
            );
        }
        for link in [
            "https://media.example.org/rooms/join?token=test",
            "https://other.example.org/proxy/rooms/join?token=test",
            "https://media.example.org/proxy/rooms/join?token=a&token=b",
            "silo://watch-party?server=http://media.example.org/proxy&token=test",
        ] {
            assert!(join_body(&client, link).is_err());
        }
        assert_eq!(
            join_body(&client, " abcd ").unwrap(),
            json!({"code":"ABCD"})
        );
    }

    #[test]
    fn room_writes_carry_profile_and_renewed_proof_and_keep_the_selected_version() {
        let mut step = 0;
        let server = Server::new(move |path, headers, body| {
            let headers = headers.to_ascii_lowercase();
            assert!(headers.contains("x-profile-id: 7"));
            let mut room = json!({"room_id":"abc","phase":"lobby","playback_state":"idle","generation":1,
                "selection_revision":0,"selection_mode":"host_pick","code":"ABCD","guest_control_policy":"host_only",
                "anchor_position_seconds":0.,"self_can_manage_room":true,"self_can_control_transport":true});
            step += 1;
            let token = match step {
                1 => {
                    assert_eq!(path, "/api/v2/watch-together/join");
                    assert_eq!(
                        serde_json::from_slice::<Value>(body).unwrap(),
                        json!({"code":"ABCD"})
                    );
                    "first"
                }
                2 => {
                    assert_eq!(path, "/api/v2/watch-together/rooms/abc/staged-selection");
                    assert!(headers.contains("x-room-token: first"));
                    assert_eq!(
                        serde_json::from_slice::<Value>(body).unwrap(),
                        json!({"content_id":"film","file_id":"42"})
                    );
                    room["selected_file_id"] = json!("42");
                    "second"
                }
                3 => {
                    assert_eq!(path, "/api/v2/watch-together/rooms/abc/playback/start");
                    assert!(headers.contains("x-room-token: second"));
                    assert!(body.is_empty());
                    room["phase"] = json!("playing");
                    "third"
                }
                _ => panic!("unexpected request"),
            };
            (
                200,
                json!({"room":room,"room_access_token":token})
                    .to_string()
                    .into_bytes(),
            )
        });
        let client = Client::for_test(&server.url(), "device".into())
            .unwrap()
            .as_profile("7", None);
        let (mut access, _) = Access::enter(client, Some("ABCD".into()), false).unwrap();
        let staged = access
            .change(Action::Stage("film".into(), Some("42".into())))
            .unwrap()
            .unwrap();
        assert_eq!(staged.selected_file_id.as_deref(), Some("42"));
        assert_eq!(
            access.change(Action::Start).unwrap().unwrap().phase,
            "playing"
        );
    }
}
