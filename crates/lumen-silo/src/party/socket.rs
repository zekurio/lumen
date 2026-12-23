use super::{Access, PROTOCOL, Room};
use crate::{Error, Result, http::decode};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tungstenite::{client::IntoClientRequest, client_tls, http::header::SEC_WEBSOCKET_PROTOCOL};

pub struct Transport {
    pub command_id: String,
    pub session_id: Option<String>,
    pub selection_revision: u64,
    pub seek: bool,
    pub playing: bool,
    pub position: f64,
    pub execute_at: Instant,
    pub issued_at: f64,
}

pub enum Event {
    Snapshot(Box<Room>),
    Command(Transport),
    Suggestions,
    Refused,
    Closed,
    Replaced,
    Failed(Error),
}

pub enum Message {
    LobbyReady(bool),
    Resume,
    Advance {
        transition: String,
        play: bool,
    },
    Attach(String),
    Started(String),
    Request {
        action: &'static str,
        position: f64,
        paused: bool,
    },
    Report {
        kind: &'static str,
        session: String,
        command: String,
        position: f64,
        paused: bool,
    },
}

impl Message {
    fn wire(self) -> Value {
        match self {
            Self::LobbyReady(ready) => json!({"type":"lobby_ready","ready":ready}),
            Self::Advance { transition, play } => {
                json!({"type":"advance_action","transition_id":transition,"action":if play {"play_now"} else {"cancel"}})
            }
            Self::Resume => json!({"type":"party_start","resume":true}),
            Self::Attach(session) => json!({"type":"attach_session","session_id":session}),
            Self::Started(session) => json!({"type":"party_started","session_id":session}),
            Self::Request {
                action,
                position,
                paused,
            } => {
                json!({"type":"transport_request","action":action,"position_seconds":position,"is_paused":paused})
            }
            Self::Report {
                kind,
                session,
                command,
                position,
                paused,
            } => {
                let mut body = json!({"type":kind,"session_id":session,"position_seconds":position,"is_paused":paused});
                if kind != "buffering" {
                    body["command_id"] = json!(command);
                }
                if kind == "state_report" {
                    body["is_ready"] = json!(true);
                }
                body
            }
        }
    }
}

#[derive(Deserialize)]
struct Ticket {
    ticket: String,
    protocol: String,
}

#[derive(Deserialize)]
struct Command {
    command_id: String,
    session_id: Option<String>,
    selection_revision: u64,
    action: String,
    position_seconds: f64,
    execute_at: String,
    issued_at: String,
    playback_state: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Frame {
    Snapshot {
        room: Box<Room>,
    },
    TransportCommand {
        command: Command,
    },
    Pong {
        client_sent_at: String,
        server_received_at: String,
        server_sent_at: String,
    },
    RoomClosed,
    ConnectionReplaced,
    SuggestionsUpdate,
    Error,
    #[serde(other)]
    Other,
}

fn timestamp(s: &str) -> Result<f64> {
    OffsetDateTime::parse(s, &Rfc3339)
        .map(seconds)
        .map_err(|_| Error::Response)
}
fn seconds(t: OffsetDateTime) -> f64 {
    t.unix_timestamp_nanos() as f64 / 1e9
}

#[derive(Default)]
struct Clock(VecDeque<(f64, f64)>);
impl Clock {
    fn sample(&mut self, sent: f64, received: f64, replied: f64, now: f64) {
        let delay = (now - sent) - (replied - received);
        let offset = ((received - sent) + (replied - now)) / 2.;
        if self.0.len() == 8 {
            self.0.pop_front();
        }
        self.0.push_back((delay, offset));
    }
    fn offset(&self) -> f64 {
        self.0
            .iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0., |s| s.1)
    }
    fn command(&self, c: Command) -> Result<Transport> {
        if !matches!(c.action.as_str(), "play" | "pause" | "seek")
            || !matches!(c.playback_state.as_str(), "playing" | "paused" | "waiting")
        {
            return Err(Error::Response);
        }
        let delta = timestamp(&c.execute_at)? - seconds(OffsetDateTime::now_utc()) - self.offset();
        let now = Instant::now();
        let execute_at = if delta >= 0. {
            now + Duration::from_secs_f64(delta.min(5.))
        } else {
            now.checked_sub(Duration::from_secs_f64((-delta).min(60.)))
                .unwrap_or(now)
        };
        Ok(Transport {
            issued_at: timestamp(&c.issued_at)?,
            command_id: c.command_id,
            session_id: c.session_id,
            selection_revision: c.selection_revision,
            seek: c.action == "seek",
            playing: c.playback_state == "playing",
            position: c.position_seconds,
            execute_at,
        })
    }
}

/// One socket lifetime per mailbox. A reconnect always obtains a new ticket
/// and never drains commands queued against the old connection.
pub struct Connection {
    tx: Sender<Message>,
    pub events: Receiver<Event>,
}
impl Connection {
    pub fn open(access: Access, upgrades: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        std::thread::spawn(move || {
            if let Err(e) = run(access, upgrades, rx, &out) {
                let _ = out.send(Event::Failed(e));
            }
        });
        Self { tx, events }
    }
    pub fn send(&self, m: Message) {
        let _ = self.tx.send(m);
    }
}

fn run(access: Access, upgrades: bool, rx: Receiver<Message>, out: &Sender<Event>) -> Result<()> {
    let mut url = access
        .client
        .endpoint(&["watch-together", "rooms", &access.room_id, "ws"])?;
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .map_err(|_| Error::Address)?;
    let ticket: Ticket = decode(access.send(Method::POST, &["ws-ticket"], None)?)?;
    if ticket.protocol != PROTOCOL || ticket.ticket.is_empty() || ticket.ticket.contains([',', ' '])
    {
        return Err(Error::Response);
    }
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|_| Error::Address)?;
    request.headers_mut().insert(
        SEC_WEBSOCKET_PROTOCOL,
        format!("{PROTOCOL}, silo.ticket.{}", ticket.ticket)
            .parse()
            .map_err(|_| Error::Response)?,
    );
    let tcp = url
        .socket_addrs(|| None)
        .map_err(|_| Error::Connection)?
        .into_iter()
        .find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(8)).ok())
        .ok_or(Error::Connection)?;
    let timeout = Some(Duration::from_secs(8));
    tcp.set_read_timeout(timeout)
        .map_err(|_| Error::Connection)?;
    tcp.set_write_timeout(timeout)
        .map_err(|_| Error::Connection)?;
    // client_tls performs one upgrade only. Never redirect a room ticket.
    let mut queued = match rx.try_recv() {
        Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
        result => result.ok(),
    };
    let (mut socket, response) = client_tls(request, &tcp).map_err(|_| Error::Connection)?;
    if response
        .headers()
        .get(SEC_WEBSOCKET_PROTOCOL)
        .is_none_or(|v| v != PROTOCOL)
    {
        return Err(Error::Response);
    }
    // Set the polling timeout on the handle that actually reads frames.
    // On Windows a cloned handle can leave the reader on the handshake timeout.
    tcp.set_read_timeout(Some(Duration::from_millis(40)))
        .map_err(|_| Error::Connection)?;
    let mut clock = Clock::default();
    let mut ping = Instant::now();
    let mut last = ping;
    let mut initial = upgrades.then(|| json!({"type":"party_features","preparation":true}));
    loop {
        let mut send = |data: Value| {
            socket
                .send(tungstenite::Message::text(data.to_string()))
                .map_err(|_| Error::Connection)
        };
        if let Some(frame) = initial.take() {
            send(frame)?;
        }
        if Instant::now() >= ping {
            let time = OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .map_err(|_| Error::Response)?;
            send(json!({"type":"ping","client_sent_at":time}))?;
            ping = Instant::now() + Duration::from_secs(if clock.0.len() < 4 { 2 } else { 15 });
        }
        if let Some(message) = queued.take() {
            send(message.wire())?;
        }
        loop {
            match rx.try_recv() {
                Ok(m) => send(m.wire())?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    return Ok(());
                }
            }
        }
        if last.elapsed() > Duration::from_secs(40) {
            return Err(Error::Timeout);
        }
        let data = match socket.read() {
            Ok(m) if m.is_close() => return Err(Error::Connection),
            Ok(m) if m.is_text() || m.is_binary() => m.into_data(),
            Ok(_) => continue,
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue;
            }
            Err(_) => return Err(Error::Connection),
        };
        last = Instant::now();
        let frame: Frame = serde_json::from_slice(&data).map_err(|_| Error::Response)?;
        let event = match frame {
            Frame::Snapshot { mut room } if room.room_id == access.room_id => {
                if let Some(next) = &mut room.up_next {
                    let until = timestamp(&next.starts_at)?
                        - seconds(OffsetDateTime::now_utc())
                        - clock.offset();
                    next.deadline =
                        Some(Instant::now() + Duration::from_secs_f64(until.clamp(0., 60.)));
                }
                Event::Snapshot(room)
            }
            Frame::Snapshot { .. } => return Err(Error::Response),
            Frame::TransportCommand { command } => Event::Command(clock.command(command)?),
            Frame::Pong {
                client_sent_at,
                server_received_at,
                server_sent_at,
            } => {
                clock.sample(
                    timestamp(&client_sent_at)?,
                    timestamp(&server_received_at)?,
                    timestamp(&server_sent_at)?,
                    seconds(OffsetDateTime::now_utc()),
                );
                continue;
            }
            Frame::RoomClosed => Event::Closed,
            Frame::ConnectionReplaced => Event::Replaced,
            Frame::SuggestionsUpdate => Event::Suggestions,
            Frame::Error => Event::Refused,
            Frame::Other => continue,
        };
        let terminal = matches!(event, Event::Closed | Event::Replaced);
        if out.send(event).is_err() || terminal {
            return Ok(());
        }
    }
}

#[cfg(feature = "test-support")]
impl Connection {
    pub fn for_test() -> (Self, Receiver<Message>, Sender<Event>) {
        let (tx, messages) = mpsc::channel();
        let (out, events) = mpsc::channel();
        (Self { tx, events }, messages, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    use tungstenite::handshake::server::{Request, Response};

    #[test]
    fn clock_uses_the_fastest_of_the_last_eight_round_trips() {
        let mut clock = Clock::default();
        clock.sample(0., 2.01, 2.02, 0.03);
        for _ in 0..7 {
            clock.sample(0., 3.1, 3.2, 0.3);
        }
        assert!((clock.offset() - 2.).abs() < 1e-6);
        clock.sample(0., 3.1, 3.2, 0.3);
        assert!((clock.offset() - 3.).abs() < 1e-6);
    }

    #[test]
    fn room_ticket_is_offered_only_as_a_subprotocol_and_replacement_is_terminal() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = crate::Client::for_test(
            &format!("http://{}/proxy", listener.local_addr().unwrap()),
            "device".into(),
        )
        .unwrap()
        .as_profile("3", Some("pin".into()));
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut headers = String::new();
            while reader.read_line(&mut headers).unwrap() > 0 && !headers.ends_with("\r\n\r\n") {}
            assert!(headers.starts_with("POST /proxy/api/v2/watch-together/rooms/abc/ws-ticket "));
            assert!(headers.to_ascii_lowercase().contains("x-room-token: proof"));
            assert!(headers.to_ascii_lowercase().contains("x-profile-id: 3"));
            let body = r#"{"protocol":"silo.room.v2","ticket":"single-use"}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            drop(stream);
            let (tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut ws = tungstenite::accept_hdr(tcp, |req: &Request, mut resp: Response| {
                assert_eq!(
                    req.uri().to_string(),
                    "/proxy/api/v2/watch-together/rooms/abc/ws"
                );
                assert_eq!(
                    req.headers()[SEC_WEBSOCKET_PROTOCOL],
                    "silo.room.v2, silo.ticket.single-use"
                );
                for key in ["authorization", "x-room-token", "x-profile-token"] {
                    assert!(!req.headers().contains_key(key));
                }
                resp.headers_mut()
                    .insert(SEC_WEBSOCKET_PROTOCOL, PROTOCOL.parse().unwrap());
                Ok(resp)
            })
            .unwrap();
            let ping: Value = serde_json::from_slice(&ws.read().unwrap().into_data()).unwrap();
            assert_eq!(ping["type"], "ping");
            ws.send(tungstenite::Message::text(r#"{"type":"snapshot","room":{"room_id":"abc","phase":"playing","selection_mode":"host_pick","playback_state":"waiting","generation":2,"selection_revision":1,"code":"CODE","guest_control_policy":"host_only","self_can_manage_room":false,"self_can_control_transport":false,"anchor_position_seconds":0,"selected_file_id":42,"selected_library_id":12}}"#)).unwrap();
            let attach: Value = serde_json::from_slice(&ws.read().unwrap().into_data()).unwrap();
            assert_eq!(
                attach,
                json!({"type":"attach_session","session_id":"playing"})
            );
            ws.send(tungstenite::Message::text(
                r#"{"type":"connection_replaced"}"#,
            ))
            .unwrap();
        });
        let conn = Connection::open(
            Access {
                client,
                room_id: "abc".into(),
                token: "proof".into(),
            },
            false,
        );
        let recv = || conn.events.recv_timeout(Duration::from_secs(6)).unwrap();
        let Event::Snapshot(room) = recv() else {
            panic!("missing room")
        };
        assert_eq!(room.selected_file_id.as_deref(), Some("42"));
        conn.send(Message::Attach("playing".into()));
        assert!(matches!(recv(), Event::Replaced));
        server.join().unwrap();
        assert!(conn.events.recv().is_err());
    }
}
