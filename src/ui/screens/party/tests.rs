use super::*;
use crate::backend::party::{Message, Transport};
use crate::ui::kit::player::Action as Control;
use crate::ui::tv::testing::Remote;
use lumen_silo::test_server::Server;
use rune::{Env, Runtime};
use serde_json::{Value, json};

fn room(generation: u64) -> Box<Room> {
    Box::new(Room {
        room_id: "room".into(),
        generation,
        phase: "playing".into(),
        selection_revision: 2,
        selected_content_id: Some("film".into()),
        selected_library_id: Some("7".into()),
        selected_file_id: Some("42".into()),
        playback_state: "waiting".into(),
        self_can_control_transport: true,
        self_can_seek: Some(false),
        ..Default::default()
    })
}

fn command(id: &str, playing: bool) -> Transport {
    Transport {
        session_id: Some("session".into()),
        command_id: id.into(),
        selection_revision: 2,
        issued_at: 1.,
        position: 0.,
        playing,
        seek: false,
        execute_at: Instant::now(),
    }
}

#[test]
fn server_commands_drive_a_real_paused_decoder_and_guest_controls_wait_for_the_room() {
    exercise_playback(false);
}

#[test]
fn the_next_episode_keeps_the_prepared_session_until_scheduled_play() {
    exercise_playback(true);
}

fn exercise_playback(prepare: bool) {
    let server = Server::new(move |path, _, body| {
        let response = match path {
            "/api/v2/watch/film?library_id=7&file_id=42" => json!({
                "content_id":"film","title":"Film","type":"movie","versions":[{"file_id":"42"}]
            }),
            "/api/v2/playback/capabilities" => json!({"state":"available","installation_id":"id",
                "protocol_versions":[3],"features":["playback_plan_v3","fixed_media_file_v1"]}),
            "/api/v2/playback/start" => {
                let request: Value = serde_json::from_slice(body).unwrap();
                assert_eq!(request["file_id"], "42");
                assert_eq!(request["allow_alternate_versions"], false);
                assert_eq!(request["start_position"], 0.);
                if prepare {
                    assert_eq!(
                        request["watch_party_preparation"],
                        json!({"room_id":"room","transition_id":"episode"})
                    );
                } else {
                    assert!(request.get("watch_party_preparation").is_none());
                }
                json!({"protocol_version":3,"session_id":"session","outcome":"playable","playback_plan":{
                    "protocol_version":3,"session_id":"session","plan_id":"plan","plan_attempt_key":"k",
                    "effective_media_file_id":"42","delivery":"original_http","source":{"duration_seconds":10.},
                    "timeline":{"source_start_seconds":0.,"player_start_seconds":0.,"timeline_offset_seconds":0.,"can_seek_anywhere":true},
                    "stream":{"url":"/stream.y4m","protocol":"http_progressive","headers":{},"header_refresh":"none"},
                    "selected_tracks":{},"subtitle":{"mode":"off","inventory":[]},"available_qualities":[]}})
            }
            "/stream.y4m" => {
                let mut data = b"YUV4MPEG2 W64 H36 F24:1 Ip A1:1 C420jpeg\n".to_vec();
                for _ in 0..240 {
                    data.extend_from_slice(b"FRAME\n");
                    data.extend(std::iter::repeat_n(128, 64 * 54));
                }
                return (200, data);
            }
            "/api/v2/playback/session/progress" => {
                let request: Value = serde_json::from_slice(body).unwrap();
                if prepare && request["is_paused"] == true {
                    json!({"outcome":"stale_sample"})
                } else {
                    json!({"outcome":"applied"})
                }
            }
            "/api/v2/playback/session" => json!({"outcome":"stopped"}),
            "/api/v2/playback/route-events" => return (204, vec![]),
            _ => panic!("unexpected request {path}"),
        };
        (200, response.to_string().into_bytes())
    });
    let (socket, messages, events) = Connection::for_test();
    let mut s = State {
        session: Session::SignedIn,
        route: Route::Home,
        client: Some(
            crate::backend::client(&server.url(), "test".into())
                .unwrap()
                .as_profile("3", None),
        ),
        ..Default::default()
    };
    s.screens.party = Party {
        socket: Some(socket),
        caps: Some(Default::default()),
        checked: true,
        ..Default::default()
    };
    let mut rt = Runtime::new(s, crate::ui::view, (640., 360.), Env::default());
    let waiting = || {
        let mut r = room(1);
        if prepare {
            r.up_next = Some(
                serde_json::from_value(
                    json!({"transition_id":"episode","starts_at":"2026-01-01T10:00:00Z"}),
                )
                .unwrap(),
            );
        }
        r
    };
    events.send(Event::Snapshot(waiting())).unwrap();
    let start = Instant::now();
    let mut attached = false;
    let mut ready = false;
    let mut release = None;
    let mut started = false;
    loop {
        rt.update(|s, tx| {
            poll(s, tx);
            crate::ui::screens::poll(s, tx.clock(), tx);
            sync(s);
        });
        if let Some(player) = &rt.state.player {
            assert!(player.error.is_none(), "{:?}", player.error);
        }
        for message in messages.try_iter() {
            match message {
                Message::Started(session) => {
                    assert!(prepare);
                    assert_eq!(session, "session");
                    started = true;
                }
                Message::Attach(session) if !attached => {
                    assert_eq!(session, "session");
                    attached = true;
                    let mut r = waiting();
                    r.attached_session_id = Some(session);
                    events.send(Event::Snapshot(r)).unwrap();
                    let mut stale = command("stale", true);
                    stale.selection_revision = 1;
                    events.send(Event::Command(command("wait", false))).unwrap();
                    events.send(Event::Command(stale)).unwrap();
                }
                Message::Report {
                    kind: "ready",
                    paused,
                    command: id,
                    ..
                } if !ready => {
                    assert!(paused);
                    assert_eq!(id, "wait");
                    ready = true;
                    let mut r = room(2);
                    r.attached_session_id = Some("session".into());
                    r.playback_state = "playing".into();
                    events.send(Event::Snapshot(r)).unwrap();
                    let mut play = command("play", true);
                    play.execute_at += Duration::from_millis(150);
                    release = Some(play.execute_at);
                    events.send(Event::Command(play)).unwrap();
                }
                _ => {}
            }
        }
        if release.is_some_and(|at| Instant::now() < at) {
            assert!(rt.state.screens.watch.paused);
        }
        if ready && (!prepare || started) && rt.state.screens.watch.position > 0.1 {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "attached {attached}, ready {ready}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    rt.update(|s, tx| {
        watch::perform(s, Control::SeekBy(2.), tx);
        watch::perform(s, Control::TogglePlay, tx);
        assert!(!s.screens.watch.paused);
    });
    assert!(matches!(
        messages.try_recv(),
        Ok(Message::Request {
            action: "pause",
            ..
        })
    ));
    assert!(messages.try_recv().is_err());
    events.send(Event::Replaced).unwrap();
    rt.update(|s, tx| {
        poll(s, tx);
        assert_eq!(s.route, Route::Home);
        assert!(s.screens.party.room.is_none());
        assert!(s.screens.party.retry_at.is_none());
    });
}

#[test]
fn stale_http_receipts_cannot_erase_socket_readiness_or_reopen_playback() {
    let mut rt = Runtime::new(
        State::default(),
        crate::ui::view,
        (640., 360.),
        Env::default(),
    );
    rt.update(|s, tx| {
        s.route = Route::Home;
        let mut current = room(2);
        current.attached_session_id = Some("playing".into());
        snapshot(s, current, true, tx);
        snapshot(s, room(2), false, tx);
        assert_eq!(
            s.screens
                .party
                .playing()
                .unwrap()
                .attached_session_id
                .as_deref(),
            Some("playing")
        );
        let mut stopped = room(3);
        stopped.phase = "lobby".into();
        snapshot(s, stopped, true, tx);
        snapshot(s, room(2), true, tx);
        assert!(s.screens.party.open);
        assert_eq!(s.route, Route::Home);
        s.clear_profile();
        assert!(s.screens.party.room.is_none());
        assert!(!s.screens.party.open);
    });
}

#[test]
fn watch_party_from_a_related_movie_uses_that_movie() {
    let mut s = State {
        session: Session::SignedIn,
        route: Route::Detail("item-0".into()),
        catalog: crate::ui::tv::tests::catalogue(),
        ..State::default()
    };
    s.screens.party = Party::offered();
    s.online
        .similar
        .insert("item-0".into(), vec!["item-1".into()]);
    let mut rt = Runtime::new(s, crate::ui::view, (1280., 1200.), Env::default());
    settle(&mut rt);
    rt.update(|_, tx| tx.focus("detail-similar-0", true));
    press(&mut rt, rune::Key::ContextMenu);
    assert!(rt.find("card-actions-item-forget").is_none());
    rt.click("card-actions-item-party");
    settle(&mut rt);
    assert!(rt.state.screens.party.open);
    let lobby = Room {
        self_can_manage_room: true,
        ..Default::default()
    };
    assert_eq!(view::candidate(&rt.state, &lobby).unwrap().0.id, "item-1");
    rt.update(|s, _| open(s));
    assert_eq!(view::candidate(&rt.state, &lobby).unwrap().0.id, "item-0");
}

#[test]
fn party_dialog_opens_from_the_header_and_escape_returns_to_the_page() {
    let mut s = State {
        session: crate::app::Session::SignedIn,
        route: Route::Home,
        ..State::default()
    };
    s.screens.party.caps = Some(Default::default());
    let mut rt = Runtime::new(s, crate::ui::view, (640., 360.), Env::default());
    rt.on_key = Some(crate::app::on_key);
    rt.frame(0.);
    rt.click("party-open");
    rt.frame(0.1);
    assert!(rt.find("party-code").is_some());
    assert!(!rt.state.screens.party.create_with_vote);
    rt.click("party-mode-1");
    rt.frame(0.15);
    assert!(rt.state.screens.party.create_with_vote);
    assert!(rt.state.screens.party.room.is_none());
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: Default::default(),
    });
    rt.frame(0.2);
    assert!(!rt.state.screens.party.open);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn lobby_keeps_its_bounds_when_the_host_connects_and_the_title_loads() {
    crate::i18n::set("de");
    let mut s = State {
        session: Session::SignedIn,
        route: Route::Home,
        ..State::default()
    };
    let mut caps = Capabilities::default();
    caps.selection_mode_switch = true;
    caps.party_upgrades = true;
    s.screens.party.caps = Some(caps);
    open(&mut s);
    let mut rt = Runtime::new(s, crate::ui::view, (800., 600.), Env::default());
    let lobby = || {
        Box::new(Room {
            code: "UBUFMBWC".into(),
            phase: "lobby".into(),
            selection_mode: "vote".into(),
            self_can_manage_room: true,
            ..Default::default()
        })
    };
    rt.update(|s, tx| snapshot(s, lobby(), false, tx));
    rt.frame(0.);
    rt.frame(0.5);
    let connecting = rt.presented("party-content").unwrap().0;
    rt.update(|s, tx| {
        let mut room = lobby();
        room.members.push(crate::backend::party::Member {
            is_self: true,
            is_host: true,
            connected: true,
            display_name: "zekurio".into(),
            ..Default::default()
        });
        snapshot(s, room, true, tx);
    });
    rt.frame(1.);
    assert_eq!(rt.presented("party-content").unwrap().0, connecting);

    rt.update(|s, _| {
        s.screens.party.room.as_mut().unwrap().selected_content_id = Some("film".into());
    });
    rt.frame(1.5);
    let loading = rt.presented("party-content").unwrap().0;
    rt.update(|s, _| s.screens.party.title = Some("Ein sehr langer Filmtitel ".repeat(5)));
    rt.frame(2.);
    assert_eq!(rt.presented("party-content").unwrap().0, loading);
}

#[test]
fn reconnect_waits_for_the_socket_and_respects_a_deliberate_back() {
    let mut rt = Runtime::new(
        State::default(),
        crate::ui::view,
        (640., 360.),
        Env::default(),
    );
    rt.update(|s, tx| {
        s.route = Route::Home;
        snapshot(s, room(1), false, tx);
        assert_eq!(s.route, Route::Home);
        failed(s, Error::Connection, tx);
        snapshot(s, room(1), true, tx);
        assert_eq!(s.route, Route::Player("film".into()));
        s.back_or_home();
        back(s);
        failed(s, Error::Timeout, tx);
        snapshot(s, room(1), true, tx);
        assert_eq!(s.route, Route::Home);
        let mut replacement = room(2);
        replacement.selection_revision += 1;
        snapshot(s, replacement, true, tx);
        assert!(s.screens.party.active);
    });
}

/// A room of `people`, the first of them this viewer. `host` runs it.
pub(crate) fn gather(s: &mut State, host: bool, voting: bool, people: &[&str]) {
    let mut caps = Capabilities::default();
    caps.staged_selection = true;
    caps.lobby_ready = true;
    caps.selection_mode_switch = true;
    caps.stop_playback = true;
    caps.party_upgrades = true;
    open(s);
    let p = &mut s.screens.party;
    p.checked = true;
    p.caps = Some(caps);
    p.connected = true;
    p.room = Some(Box::new(Room {
        room_id: "room".into(),
        code: "UBUFMBWC".into(),
        phase: "lobby".into(),
        selection_mode: if voting { "vote" } else { "host" }.into(),
        self_can_manage_room: host,
        members: people
            .iter()
            .enumerate()
            .map(|(i, name)| crate::backend::party::Member {
                display_name: (*name).into(),
                is_self: i == 0,
                is_host: (i == 0) == host && i < 2,
                connected: true,
                lobby_ready: i == 2,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }));
}

pub(crate) fn suggest(s: &mut State, titles: &[&str]) {
    s.screens.party.suggestions = titles
        .iter()
        .enumerate()
        .map(|(i, title)| Suggestion {
            id: i.to_string(),
            title: (*title).into(),
            voted_by_me: i == 0,
            vote_count: 3 - i as u32,
        })
        .collect();
}

pub(crate) fn stage(s: &mut State, title: &str) {
    let p = &mut s.screens.party;
    p.room.as_mut().unwrap().selected_content_id = Some("film".into());
    p.title = Some(title.into());
}

fn television(route: Route) -> Runtime<State> {
    Remote::new(State {
        session: Session::SignedIn,
        route,
        ..State::default()
    })
    .rt
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.1);
    }
}

fn press(rt: &mut Runtime<State>, key: rune::Key) {
    rt.key(key.into());
    settle(rt);
}

fn focus(rt: &Runtime<State>) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.focused && !e.exiting)
        .and_then(|e| e.key)
        .unwrap_or_default()
}

#[test]
fn a_television_starts_and_joins_a_party_with_the_remote() {
    use rune::Key;
    let mut rt = television(Route::Home);
    rt.update(|s, _| s.screens.party.caps = Some(Default::default()));
    settle(&mut rt);
    press(&mut rt, Key::Function(2));
    press(&mut rt, Key::Up);
    assert_eq!(focus(&rt), "header-avatar");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "shell-profile-item-party");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-create");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-code-input");
    assert!(rt.state.tv.typing());
    // The field gives the remote back in both directions.
    press(&mut rt, Key::Escape);
    assert!(!rt.state.tv.typing());
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "party-join");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-code-input", "there is no code yet");
    assert!(rt.state.tv.typing());
    press(&mut rt, Key::Escape);
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), "party-code-open");
    assert!(rt.state.screens.party.open);
    // The Back key of a remote does the same as Escape.
    press(&mut rt, Key::Enter);
    assert!(rt.state.tv.typing());
    press(&mut rt, Key::BrowserBack);
    assert!(!rt.state.tv.typing());
    assert_eq!(focus(&rt), "party-code-input");
    press(&mut rt, Key::BrowserBack);
    assert_eq!(focus(&rt), "party-code-open");
    assert!(rt.state.screens.party.open);
    press(&mut rt, Key::Escape);
    assert!(!rt.state.screens.party.open);
    assert_eq!(focus(&rt), "header-avatar");
}

#[test]
fn a_television_runs_a_room_with_the_remote() {
    use rune::Key;
    let mut rt = television(Route::Home);
    rt.update(|s, _| {
        gather(s, true, true, &["Alex", "Kim", "Sam"]);
        suggest(s, &["First", "Second"]);
    });
    settle(&mut rt);
    assert!(rt.find("party-room-code").is_some());
    assert_eq!(focus(&rt), "vote-0");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-vote-0-item-vote");
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), "vote-0");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "party-policy-trigger");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-policy-item-0");
    // Back from the sheet leads to the room and not out of it.
    press(&mut rt, Key::Left);
    assert_eq!(focus(&rt), "party-policy-trigger");
    assert!(rt.state.screens.party.open);
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "party-mode-trigger");
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "party-leave-line");
    press(&mut rt, Key::Down);
    assert_eq!(focus(&rt), "party-leave-line");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-leave-item-stay");
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-leave-line");
    assert!(rt.state.screens.party.room.is_some());
    press(&mut rt, Key::Escape);
    assert!(!rt.state.screens.party.open);
    assert!(rt.state.screens.party.room.is_some());
}

#[test]
fn a_guest_leaves_and_the_page_under_the_party_has_focus() {
    use rune::Key;
    let mut rt = television(Route::Settings(crate::app::SettingsPane::Playback));
    rt.update(|s, _| {
        gather(s, false, false, &["Alex", "Kim"]);
        stage(s, "Film");
        // As when the player closes and the party takes its place.
        back(s);
    });
    settle(&mut rt);
    assert_eq!(focus(&rt), "party-ready");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert!(rt.state.screens.party.room.is_none());
    assert!(!rt.state.screens.party.open);
    assert_eq!(focus(&rt), "settings-nav-1");
}

/// The room changes under the remote. Focus has to stay on something that is there.
#[test]
fn a_line_that_goes_away_leaves_focus_in_the_room() {
    use rune::Key;
    let mut rt = television(Route::Home);
    rt.update(|s, _| {
        gather(s, true, false, &["Alex", "Kim"]);
        stage(s, "Film");
    });
    settle(&mut rt);
    assert_eq!(focus(&rt), "party-start-all");
    rt.update(|s, _| {
        s.screens.party.room.as_mut().unwrap().selected_content_id = None;
    });
    settle(&mut rt);
    assert!(rt.find("party-start-all").is_none());
    assert_eq!(focus(&rt), "party-policy-trigger");
    rt.update(|s, _| {
        s.screens.party.room.as_mut().unwrap().selection_mode = "vote".into();
        suggest(s, &["First"]);
    });
    settle(&mut rt);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-vote-0-item-vote");
    rt.update(|s, _| s.screens.party.suggestions.clear());
    settle(&mut rt);
    assert!(rt.state.menus.menu.is_none());
    assert_eq!(focus(&rt), "party-policy-trigger");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt), "party-leave-item-stay");
    // Someone else ends the party.
    rt.update(exit);
    settle(&mut rt);
    assert!(rt.state.menus.menu.is_none());
    assert_ne!(focus(&rt), "");
}
