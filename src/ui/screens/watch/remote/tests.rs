use super::*;
use crate::app::{self, Route, Session};
use crate::backend::playback::{Quality, Replan};
use crate::model::{
    AudioTrack, Catalog, Chapter, Kind, Library, LibraryKind, Marker, MediaVersion, PictureRef,
    PlayMethod, SubtitleTrack, VideoRange,
};
use crate::player::{Bench, Command, Info, Player, Update};
use lumen_silo::test_server::Server;
use rune::{Env, MediaKey, Runtime};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const LENGTH: f64 = 2400.;

fn version(id: &str) -> MediaVersion {
    let audio = |language: &str, title: Option<&str>| AudioTrack {
        index: 0,
        language: language.into(),
        codec: "eac3".into(),
        layout: "5.1".into(),
        channels: 6,
        atmos: false,
        title: title.map(str::to_owned),
        default: false,
    };
    MediaVersion {
        file_id: format!("file-{id}"),
        resolution: "1080p".into(),
        codec_video: "hevc".into(),
        video_range: VideoRange::Sdr,
        duration_seconds: LENGTH as u32,
        edition: None,
        audio_tracks: vec![audio("eng", None), audio("eng", Some("Commentary"))],
        subtitle_tracks: subtitles(),
        chapters: (0..4)
            .map(|i| Chapter {
                index: i,
                title: format!("Part {i}"),
                start_seconds: 600. * i as f32,
                end_seconds: 600. * (i + 1) as f32,
                thumbnail: PictureRef::new(""),
            })
            .collect(),
        trickplay_available: false,
        intro: Some(Marker {
            start: 60.,
            end: 120.,
        }),
        credits: Some(Marker {
            start: 2300.,
            end: 2395.,
        }),
    }
}

fn subtitles() -> Vec<SubtitleTrack> {
    ["subrip", "hdmv_pgs_subtitle", "hdmv_pgs_subtitle"]
        .map(|codec| SubtitleTrack {
            index: 0,
            stored_id: None,
            unavailable: false,
            language: "deu".into(),
            codec: codec.into(),
            forced: false,
            hearing_impaired: codec == "subrip",
            external: false,
            default: false,
        })
        .to_vec()
}

fn catalogue() -> Catalog {
    let library = Library {
        id: "series".into(),
        name: "Series".into(),
        kind: LibraryKind::Series,
        sort_order: 0,
        total_count: 1,
    };
    let mut items = vec![Item::new("show", Kind::Series, "series", "Tidewater")];
    for number in 1..=3 {
        let mut episode = Item::new(
            &format!("e{number}"),
            Kind::Episode,
            "series",
            &format!("Part {number}"),
        );
        episode.series_id = Some("show".into());
        episode.series_title = Some("Tidewater".into());
        episode.season_number = Some(1);
        episode.episode_number = Some(number);
        episode.versions = vec![version(&episode.id)];
        items.push(episode);
    }
    Catalog::new(vec![library], items, Vec::new(), Vec::new())
}

/// A television that plays `id` at `position`, with nothing on the picture, and the far end of
/// its player.
fn television(id: &str, position: f64) -> (Runtime<State>, Bench) {
    let (player, bench) = Player::bench(
        id,
        Info {
            session_id: "one".into(),
            prepared_episode: false,
            method: PlayMethod::DirectPlay,
            quality: "auto".into(),
            active: None,
            qualities: ["1080p", "720p"]
                .map(|label| Quality {
                    label: label.into(),
                    display_name: String::new(),
                })
                .to_vec(),
            audio: 0,
            subtitle_tracks: subtitles(),
            subtitle: None,
            duration: LENGTH,
            timeline: Default::default(),
        },
    );
    let mut s = State {
        catalog: catalogue(),
        session: Session::SignedIn,
        route: Route::Player(id.into()),
        history: vec![Route::Home],
        player: Some(player),
        ..State::default()
    };
    s.connection.tv_mode = true;
    s.screens.watch.id = Some(id.into());
    s.screens.watch.position = position;
    s.screens.watch.chrome.visible = false;
    let mut rt = Runtime::new(s, crate::ui::view, (1920., 1080.), Env::default());
    rt.set_media_keys(true);
    rt.on_key = Some(app::on_key);
    rt.poll = Some(app::poll);
    for &face in crate::ui::font::FILES {
        rt.add_font(face);
    }
    rt.set_font_families(crate::ui::font::FAMILIES.0, crate::ui::font::FAMILIES.1);
    rt.frame(0.);
    rt.frame(0.1);
    bench.sent();
    (rt, bench)
}

fn wait(rt: &mut Runtime<State>, seconds: f32) {
    for _ in 0..(seconds * 10.).round() as u32 {
        rt.frame(0.1);
    }
}

fn press(rt: &mut Runtime<State>, key: impl Into<KeyEvent>) {
    rt.key(key.into());
    wait(rt, 0.4);
}

fn focus(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused && !e.exiting)
        .and_then(|e| e.key)
}

/// Focus is on `key`, and the viewer can see it.
#[track_caller]
fn on(rt: &Runtime<State>, key: &str) {
    assert_eq!(focus(rt).as_deref(), Some(key));
    assert!(
        rt.elements().iter().any(|e| e.focused && e.focus_visible),
        "{key} has focus but does not show it"
    );
}

fn there(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// The words on screen.
fn says(rt: &Runtime<State>, words: &str) -> bool {
    rt.elements()
        .iter()
        .any(|e| !e.exiting && e.text.as_deref().is_some_and(|text| text.contains(words)))
}

/// Where the decoder was sent.
fn seeks(bench: &Bench) -> Vec<f64> {
    bench
        .sent()
        .into_iter()
        .filter_map(|command| match command {
            Command::Seek(to) => Some(to),
            _ => None,
        })
        .collect()
}

/// The decoder reports that it plays at `position`.
fn plays(rt: &mut Runtime<State>, bench: &Bench, position: f64) {
    let paused = rt.state.screens.watch.paused;
    let _ = bench.updates.send(Update::Time {
        position,
        buffered: position + 20.,
        paused,
        buffering: false,
    });
    wait(rt, 0.2);
}

#[test]
fn opening_keeps_one_indicator_and_the_episode_until_playback_starts() {
    let (mut rt, bench) = television("e1", 0.);
    let mut info = None;
    rt.update(|s, _| {
        s.client = Some(crate::backend::client("http://127.0.0.1:9", "test".into()).unwrap());
        s.screens.watch.id = None;
        let player = s.player.as_mut().unwrap();
        info = player.info.take();
        player.loading = true;
        player.started = false;
    });
    wait(&mut rt, 0.2);
    let opening = |rt: &Runtime<State>| {
        assert!(there(rt, "watch-loading") && !there(rt, "watch-buffering"));
        assert!(says(rt, "Tidewater") && says(rt, "Part 1"));
        let elements = rt.elements();
        assert!(
            !elements
                .iter()
                .any(|e| e.test_id.as_deref() == Some("light-beam"))
        );
        let mut indicators = elements
            .iter()
            .filter(|e| !e.exiting && e.role == "progressbar");
        let rect = indicators.next().unwrap().rect;
        assert!(indicators.next().is_none());
        rect
    };
    let before = opening(&rt);
    let item = rt.state.catalog.item("e1").unwrap().clone();
    bench
        .updates
        .send(Update::Ready(Box::new(item), info.unwrap()))
        .unwrap();
    wait(&mut rt, 0.2);
    assert!(there(&rt, "watch-picture"));
    assert_eq!(opening(&rt), before);

    bench
        .updates
        .send(Update::Time {
            position: 0.,
            buffered: 0.,
            paused: false,
            buffering: true,
        })
        .unwrap();
    wait(&mut rt, 0.2);
    assert_eq!(opening(&rt), before);

    plays(&mut rt, &bench, 1.);
    assert!(!there(&rt, "watch-loading") && !there(&rt, "watch-buffering"));
    bench.updates.send(Update::Loading).unwrap();
    wait(&mut rt, 0.2);
    assert!(there(&rt, "watch-buffering") && !says(&rt, "Part 1"));
}

#[test]
fn the_bare_picture_takes_the_keys() {
    let (mut rt, bench) = television("e1", 300.);
    assert_eq!(focus(&rt), None);
    assert!(!there(&rt, "controls"));
    // A skip shows where it went and nothing to press.
    press(&mut rt, Key::Right);
    assert_eq!(seeks(&bench), [310.]);
    assert!(there(&rt, "glance") && !there(&rt, "controls"));
    assert!(says(&rt, "5:10"));
    assert_eq!(focus(&rt), None);
    wait(&mut rt, 3.);
    assert!(!there(&rt, "glance"));
    // Up and Down ask for the controls, with Play ready.
    press(&mut rt, Key::Down);
    on(&rt, "play");
    assert!(!rt.state.screens.watch.paused);
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), None);
    // Enter pauses and shows them.
    press(&mut rt, Key::Enter);
    assert!(rt.state.screens.watch.paused);
    on(&rt, "play");
}

#[test]
fn a_held_skip_is_two_seeks() {
    let (mut rt, bench) = television("e1", 300.);
    for _ in 0..10 {
        rt.key(Key::Right.into());
        rt.frame(0.1);
    }
    // The first goes at once. The rest wait until the arrow is let go.
    assert_eq!(seeks(&bench), [310.]);
    assert!(says(&rt, "6:40"));
    wait(&mut rt, 1.);
    assert_eq!(seeks(&bench), [400.]);
    // A position from before the seek does not pull the marker back.
    plays(&mut rt, &bench, 311.);
    assert!(says(&rt, "6:40"));
}

#[test]
fn the_controls_hide_by_themselves_while_playing() {
    let (mut rt, _bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    wait(&mut rt, 3.);
    press(&mut rt, Key::Right);
    on(&rt, "back10");
    wait(&mut rt, 3.);
    on(&rt, "back10");
    wait(&mut rt, 3.);
    assert!(!there(&rt, "controls"));
    assert_eq!(focus(&rt), None);
    // Never while paused.
    press(&mut rt, Key::Enter);
    wait(&mut rt, 20.);
    on(&rt, "play");
}

#[test]
fn skip_buttons_show_the_seconds_they_seek() {
    for tv in [false, true] {
        let (mut rt, bench) = television("e1", 300.);
        rt.update(|s, _| {
            s.connection.tv_mode = tv;
            s.connection.playback.skip_back = 7;
            s.connection.playback.skip_forward = 120;
            s.screens.watch.chrome.visible = true;
        });
        wait(&mut rt, 0.4);
        for (key, seconds, to) in [("back10", "7", 293.), ("fwd10", "120", 413.)] {
            let (x, y) = rt.find(key).unwrap();
            assert!(rt.elements().iter().any(|e| {
                let [left, top, width, height] = e.rect;
                e.text.as_deref() == Some(seconds)
                    && (left..=left + width).contains(&x)
                    && (top..=top + height).contains(&y)
            }));
            rt.click(key);
            wait(&mut rt, 0.4);
            assert_eq!(seeks(&bench), [to]);
        }
    }
}

#[test]
fn every_button_is_on_one_row_and_the_seek_bar_above_it() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    let mut row = vec![focus(&rt).unwrap()];
    for _ in 0..9 {
        press(&mut rt, Key::Right);
        let now = focus(&rt).unwrap();
        if row.last() != Some(&now) {
            row.push(now);
        }
    }
    assert_eq!(row, BUTTONS);
    assert!(seeks(&bench).is_empty());
    press(&mut rt, Key::Left);
    on(&rt, "quality");
    press(&mut rt, Key::Down);
    on(&rt, "quality");
    press(&mut rt, Key::Up);
    on(&rt, "seek");
    press(&mut rt, Key::Down);
    on(&rt, "quality");
    let all = rt.elements();
    for button in all
        .iter()
        .filter(|e| BUTTONS.contains(&e.key.as_deref().unwrap_or_default()))
    {
        assert!(button.rect[2] >= 40. && button.rect[3] >= 40.);
        assert!(button.rect[0] >= 40. && button.rect[0] + button.rect[2] <= 984.);
    }
    for gone in ["volume-slider", "mute", "fullscreen", "pip", "back"] {
        assert!(!there(&rt, gone), "{gone}");
    }
}

#[test]
fn the_marker_moves_without_the_video_and_enter_takes_it_along() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    on(&rt, "seek");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.screens.watch.chrome.scrub, Some(310.));
    assert!(there(&rt, "seek-preview"));
    // Waiting is no answer, and the video plays on.
    plays(&mut rt, &bench, 302.);
    wait(&mut rt, 2.);
    assert_eq!(rt.state.screens.watch.chrome.scrub, Some(310.));
    assert!(seeks(&bench).is_empty());
    press(&mut rt, Key::Enter);
    assert_eq!(seeks(&bench), [310.]);
    assert_eq!(rt.state.screens.watch.chrome.scrub, None);
    assert!(!rt.state.screens.watch.paused);
    on(&rt, "seek");
}

#[test]
fn enter_plays_on_after_moving_the_marker_of_a_paused_video() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Enter);
    assert!(rt.state.screens.watch.paused);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Right);
    bench.sent();
    press(&mut rt, Key::Enter);
    assert!(matches!(
        bench.sent()[..],
        [Command::Seek(310.), Command::Pause(false), ..]
    ));
}

#[test]
fn back_or_leaving_the_bar_puts_the_marker_back() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.screens.watch.chrome.scrub, None);
    on(&rt, "seek");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Down);
    on(&rt, "play");
    assert_eq!(rt.state.screens.watch.chrome.scrub, None);
    // So does walking away from it.
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Right);
    wait(&mut rt, 21.);
    assert_eq!(rt.state.screens.watch.chrome.scrub, None);
    assert!(!there(&rt, "controls"));
    assert!(seeks(&bench).is_empty());
}

#[test]
fn a_held_arrow_moves_the_marker_faster_and_faster() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    let mut at = vec![300.];
    // A pad repeats with presses of their own.
    for _ in 0..24 {
        rt.key(Key::Right.into());
        rt.frame(0.1);
        at.push(rt.state.screens.watch.chrome.scrub.unwrap());
    }
    let step = |i: usize| at[i + 1] - at[i];
    assert_eq!(step(0), 10.);
    assert!(step(12) > step(2) && step(23) > step(12), "{at:?}");
    // Letting go starts over.
    wait(&mut rt, 0.5);
    let from = *at.last().unwrap();
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.screens.watch.chrome.scrub, Some(from - 10.));
    assert!(seeks(&bench).is_empty());
}

#[test]
fn the_skip_button_takes_one_press_when_the_picture_is_bare() {
    let (mut rt, bench) = television("e1", 50.);
    assert_eq!(focus(&rt), None);
    plays(&mut rt, &bench, 70.);
    on(&rt, "skip");
    // The arrows still skip beside it.
    press(&mut rt, Key::Right);
    assert_eq!(seeks(&bench), [80.]);
    on(&rt, "skip");
    press(&mut rt, Key::Enter);
    assert_eq!(seeks(&bench), [120.]);
    assert_eq!(focus(&rt), None);
    assert!(!there(&rt, "skip"));
}

#[test]
fn the_skip_button_leaves_open_controls_alone() {
    let (mut rt, bench) = television("e1", 50.);
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Right);
    plays(&mut rt, &bench, 70.);
    assert!(there(&rt, "skip"));
    on(&rt, "back10");
    // It is above the seek bar for whoever wants it.
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    on(&rt, "skip");
    press(&mut rt, Key::Down);
    on(&rt, "seek");
    // With the controls gone it is the next thing to press, and Back puts it away.
    press(&mut rt, Key::Escape);
    on(&rt, "skip");
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt), None);
    assert!(!there(&rt, "skip"));
    assert_eq!(rt.state.route, Route::Player("e1".into()));
    // It comes back for the next intro, not for this one.
    plays(&mut rt, &bench, 80.);
    assert!(!there(&rt, "skip"));
    plays(&mut rt, &bench, 200.);
    plays(&mut rt, &bench, 70.);
    on(&rt, "skip");
}

#[test]
fn the_next_episode_counts_down_and_can_wait() {
    let (mut rt, bench) = television("e1", 2310.);
    on(&rt, "up-next-play");
    assert!(says(&rt, "S1 E2, Part 2") && says(&rt, "Starts in 1:30"));
    press(&mut rt, Key::Right);
    on(&rt, "up-next-stay");
    press(&mut rt, Key::Enter);
    assert!(!there(&rt, "up-next"));
    assert_eq!(focus(&rt), None);
    // Whoever stays is not taken along at the end.
    bench.updates.send(Update::End).unwrap();
    wait(&mut rt, 0.3);
    assert_eq!(rt.state.route, Route::Home);

    let (mut rt, bench) = television("e1", 2310.);
    bench.updates.send(Update::End).unwrap();
    wait(&mut rt, 0.3);
    assert_eq!(rt.state.route, Route::Player("e2".into()));

    let (mut rt, _bench) = television("e1", 2310.);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Player("e2".into()));

    // The last episode only has its credits to skip.
    let (rt, _bench) = television("e3", 2310.);
    on(&rt, "skip");
    assert!(says(&rt, "Skip credits"));
}

/// Walks to a button of the open controls.
fn walk(rt: &mut Runtime<State>, button: &str) {
    for _ in 0..BUTTONS.len() {
        if focus(rt).as_deref() == Some(button) {
            return;
        }
        press(rt, Key::Right);
    }
    on(rt, button);
}

#[test]
fn every_sheet_opens_on_the_current_choice_and_gives_focus_back() {
    let (mut rt, bench) = television("e1", 700.);
    press(&mut rt, Key::Up);
    for (button, line) in [
        ("subtitles", "track-off"),
        ("audio", "track-0"),
        ("quality", "quality-0"),
        ("more", "more-episodes"),
    ] {
        walk(&mut rt, button);
        press(&mut rt, Key::Enter);
        on(&rt, line);
        press(&mut rt, Key::Escape);
        on(&rt, button);
    }
    // What More leads to goes back to More, on the line it was opened from.
    for (downs, line, current) in [
        (0, "more-episodes", "episode-e1"),
        (1, "more-speed", "speed-1"),
        (2, "more-chapters", "chapter-1"),
        (3, "more-info", "info-close"),
    ] {
        press(&mut rt, Key::Enter);
        for _ in 0..downs {
            press(&mut rt, Key::Down);
        }
        on(&rt, line);
        press(&mut rt, Key::Enter);
        on(&rt, current);
        press(&mut rt, Key::Escape);
        on(&rt, line);
        press(&mut rt, Key::Left);
        on(&rt, "more");
    }
    // Nothing hides under an open sheet, and the clock starts again once it is closed.
    press(&mut rt, Key::Enter);
    wait(&mut rt, 12.);
    on(&rt, "more-episodes");
    press(&mut rt, Key::Escape);
    on(&rt, "more");
    assert!(seeks(&bench).is_empty());
}

#[test]
fn a_choice_closes_the_sheet_and_reaches_the_player() {
    let (mut rt, bench) = television("e1", 700.);
    let pick = |rt: &mut Runtime<State>, button: &str, downs: usize| {
        walk(rt, button);
        press(rt, Key::Enter);
        for _ in 0..downs {
            press(rt, Key::Down);
        }
        bench.sent();
        press(rt, Key::Enter);
        on(rt, button);
        bench.sent()
    };
    press(&mut rt, Key::Up);
    assert!(matches!(
        pick(&mut rt, "subtitles", 2)[..],
        [Command::Plan(Replan::Subtitle(Some(1)))]
    ));
    assert!(matches!(
        pick(&mut rt, "audio", 1)[..],
        [Command::Plan(Replan::Audio(1))]
    ));
    assert!(matches!(
        &pick(&mut rt, "quality", 2)[..],
        [Command::Plan(Replan::Quality(quality))] if quality == "720p"
    ));
    // Another episode, from More.
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Player("e2".into()));
}

#[test]
fn tracks_say_what_tells_them_apart() {
    let (mut rt, _bench) = television("e1", 700.);
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    assert!(says(&rt, "For the hard of hearing · Text (SRT)"));
    assert!(says(&rt, "Track 2 · Pictures (PGS)") && says(&rt, "Track 3 · Pictures (PGS)"));
    press(&mut rt, Key::Escape);
    on(&rt, "subtitles");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Enter);
    assert!(says(&rt, "English, Commentary"));
}

#[test]
fn a_subtitle_look_shows_at_once_and_stays_open() {
    let (mut rt, bench) = television("e1", 700.);
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    for _ in 0..6 {
        press(&mut rt, Key::Down);
    }
    on(&rt, "subtitle-colour");
    press(&mut rt, Key::Enter);
    on(&rt, "subtitle-look-white");
    press(&mut rt, Key::Down);
    bench.sent();
    press(&mut rt, Key::Enter);
    on(&rt, "subtitle-look-yellow");
    assert!(matches!(
        &bench.sent()[..],
        [Command::SubtitleStyle(style)] if style.color == "yellow"
    ));
    press(&mut rt, Key::Left);
    on(&rt, "subtitle-colour");
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Up);
    on(&rt, "subtitle-size");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert!(matches!(bench.sent()[..], [Command::SubtitleScale(1.25)]));
}

#[test]
fn back_closes_the_topmost_thing_and_then_leaves() {
    let (mut rt, bench) = television("e1", 300.);
    let here = Route::Player("e1".into());
    // A sheet over a sheet over the controls.
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    for _ in 0..4 {
        press(&mut rt, Key::Down);
    }
    press(&mut rt, Key::Enter);
    assert!(there(&rt, "subtitle-size-100%"));
    press(&mut rt, Key::Escape);
    on(&rt, "subtitle-size");
    press(&mut rt, Key::Escape);
    on(&rt, "subtitles");
    // The marker goes back before the controls go.
    press(&mut rt, Key::Up);
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Escape);
    assert!(there(&rt, "controls"));
    press(&mut rt, Key::Escape);
    assert!(!there(&rt, "controls"));
    // The seek bar of a skip counts too.
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Escape);
    assert!(!there(&rt, "glance"));
    assert_eq!(rt.state.route, here);
    // A held key is one press.
    press(&mut rt, Key::Up);
    rt.key(Key::Escape.into());
    rt.frame(0.1);
    for _ in 0..5 {
        rt.repeat_key(Key::Escape.into());
        rt.frame(0.1);
    }
    assert_eq!(rt.state.route, here);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
    drop(bench);
}

#[test]
fn a_failed_video_offers_another_try() {
    let (mut rt, bench) = television("e1", 300.);
    rt.update(|s, _| {
        s.client = Some(crate::backend::client("http://127.0.0.1:9", "test".into()).unwrap());
        s.player.as_mut().unwrap().error = Some("The disk is gone.".into());
    });
    wait(&mut rt, 0.3);
    on(&rt, "watch-retry");
    assert!(says(&rt, "The disk is gone."));
    press(&mut rt, Key::Right);
    on(&rt, "watch-leave");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.route, Route::Home);
    drop(bench);
}

#[test]
fn a_video_that_fails_under_a_sheet_still_has_something_to_press() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    on(&rt, "track-off");
    rt.update(|s, _| {
        s.client = Some(crate::backend::client("http://127.0.0.1:9", "test".into()).unwrap());
        s.player.as_mut().unwrap().error = Some("The disk is gone.".into());
    });
    wait(&mut rt, 0.3);
    on(&rt, "watch-retry");
    drop(bench);
}

#[test]
fn focus_falls_back_to_play_when_its_button_is_gone() {
    let (mut rt, _bench) = television("e1", 300.);
    press(&mut rt, Key::Up);
    walk(&mut rt, "audio");
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Right);
    on(&rt, "audio");
    press(&mut rt, Key::Media(MediaKey::Play));
    // The server knows better by now: there is nothing to choose from.
    rt.update(|s, _| {
        let mut item = s.catalog.item("e1").unwrap().clone();
        item.versions[0].audio_tracks.clear();
        s.catalog.merge_watch(item);
    });
    wait(&mut rt, 0.4);
    assert!(!there(&rt, "audio"));
    on(&rt, "play");
}

#[test]
fn the_party_opens_from_more_and_closes_onto_it() {
    let (mut rt, _bench) = television("e1", 300.);
    rt.update(|s, _| s.screens.party = crate::ui::screens::party::Party::offered());
    press(&mut rt, Key::ContextMenu);
    for _ in 0..3 {
        press(&mut rt, Key::Down);
    }
    on(&rt, "more-party");
    press(&mut rt, Key::Enter);
    assert!(rt.state.screens.party.open);
    wait(&mut rt, 8.);
    press(&mut rt, Key::Escape);
    assert!(!rt.state.screens.party.open);
    on(&rt, "more");
}

#[test]
fn media_keys_work_from_anywhere() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Media(MediaKey::PlayPause));
    assert!(rt.state.screens.watch.paused);
    on(&rt, "play");
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    bench.sent();
    press(&mut rt, Key::Media(MediaKey::FastForward));
    assert_eq!(seeks(&bench), [310.]);
    assert!(there(&rt, "track-off"));
}

#[test]
fn the_player_follows_the_keys_that_were_chosen() {
    use crate::app::keys::Act;
    let (mut rt, bench) = television("e1", 300.);
    let text = |c: &str| Key::Text(c.into());
    let command = KeyEvent {
        key: Key::Command('j'),
        mods: rune::Mods {
            cmd: true,
            ctrl: !cfg!(target_os = "macos"),
            logo: cfg!(target_os = "macos"),
            ..Default::default()
        },
    };
    press(&mut rt, text("m"));
    assert!(rt.state.screens.watch.muted);
    rt.update(|s, _| {
        s.connection.bind(Act::Mute, "x".parse().ok());
        s.connection.bind(Act::SkipForward, "mod+j".parse().ok());
    });
    press(&mut rt, text("m"));
    assert!(rt.state.screens.watch.muted, "it has no job any more");
    press(&mut rt, text("x"));
    assert!(!rt.state.screens.watch.muted);
    bench.sent();
    press(&mut rt, text("l"));
    assert!(seeks(&bench).is_empty());
    press(&mut rt, command);
    assert_eq!(seeks(&bench), [310.]);
    let speed = rt.state.screens.watch.speed;
    press(&mut rt, text(">"));
    assert!(rt.state.screens.watch.speed > speed);
    press(&mut rt, text(" "));
    assert!(rt.state.screens.watch.paused);
}

/// Draws until a worker's answer shows.
#[track_caller]
fn until(rt: &mut Runtime<State>, done: impl Fn(&Runtime<State>) -> bool) {
    let start = Instant::now();
    while !done(rt) {
        assert!(start.elapsed() < Duration::from_secs(10), "nothing came");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.02);
    }
    wait(rt, 0.4);
}

/// A server with one subtitle in English, none in German and trouble with French.
fn subtitle_server() -> Server {
    Server::new(|path, _, body| {
        let answer = match path {
            "/api/v2/subtitles/providers/status" => {
                json!({"enabled":true,"allowed":true,"state":"available"})
            }
            "/api/v2/subtitles/search" => {
                let request: Value = serde_json::from_slice(body).unwrap();
                match request["languages"][0].as_str().unwrap() {
                    "en" => json!({"warnings":["slow"],"results":[{
                        "id":"1","language":"en","provider":"local","release_name":"Tidewater.WEB",
                        "score":1.,"hearing_impaired":true,"format":"srt"
                    }]}),
                    "de" => json!({"warnings":[],"results":[]}),
                    _ => return (403, Vec::new()),
                }
            }
            "/api/v2/subtitles/download" => {
                json!({"subtitle":{"id":"99","media_file_id":"file-e1"}})
            }
            _ => return (404, Vec::new()),
        };
        (200, serde_json::to_vec(&answer).unwrap())
    })
}

#[test]
fn the_subtitle_search_picks_from_lists_and_says_how_it_goes() {
    let server = subtitle_server();
    let (mut rt, bench) = television("e1", 700.);
    rt.update(|s, _| {
        s.connection.playback.subtitle_language = "de".into();
        s.client = Some(
            crate::backend::client(&server.url(), "test".into())
                .unwrap()
                .as_profile("viewer", None),
        );
    });
    press(&mut rt, crate::app::keys::PAD_SUBTITLES);
    until(&mut rt, |rt| there(rt, "find-subtitles"));
    for _ in 0..12 {
        press(&mut rt, Key::Down);
    }
    on(&rt, "find-subtitles");
    press(&mut rt, Key::Enter);
    // The viewer's own language first, and nothing to type into: the kit's text fields all have
    // an element with such a key.
    on(&rt, "find-de");
    assert!(
        rt.elements()
            .iter()
            .all(|e| !e.key.as_deref().is_some_and(|key| key.ends_with("-input")))
    );
    press(&mut rt, Key::Enter);
    until(&mut rt, |rt| there(rt, "subtitle-empty"));
    on(&rt, "subtitle-language");
    press(&mut rt, Key::Enter);
    on(&rt, "find-de");
    // French is refused, which the sheet says beside another try.
    for _ in 0..2 {
        press(&mut rt, Key::Down);
    }
    on(&rt, "find-fr");
    press(&mut rt, Key::Enter);
    until(&mut rt, |rt| there(rt, "subtitle-error"));
    assert!(!there(&rt, "subtitle-empty"));
    press(&mut rt, Key::Down);
    on(&rt, "subtitle-retry");
    // The languages keep their order, and the last one has focus.
    press(&mut rt, Key::Escape);
    on(&rt, "find-fr");
    press(&mut rt, Key::Up);
    on(&rt, "find-en");
    press(&mut rt, Key::Enter);
    until(&mut rt, |rt| there(rt, "subtitle-save-0"));
    assert!(says(&rt, "Tidewater.WEB"));
    assert!(says(&rt, "local · Text (SRT) · For the hard of hearing"));
    assert!(there(&rt, "subtitle-warning"));
    press(&mut rt, Key::Down);
    on(&rt, "subtitle-save-0");
    bench.sent();
    press(&mut rt, Key::Enter);
    until(&mut rt, |rt| {
        rt.state.screens.watch.remote.sheets.is_empty()
    });
    assert!(matches!(
        &bench.sent()[..],
        [Command::Plan(Replan::StoredSubtitle { file, id })] if file == "file-e1" && id == "99"
    ));
    on(&rt, "subtitles");
}

/// The page behind the player comes back in full screen on a television, however a video ends.
#[test]
fn full_screen_outlives_a_video_on_a_television() {
    for ends in [false, true] {
        let (mut rt, bench) = television("e3", 300.);
        rt.set_full_screen(true);
        wait(&mut rt, 0.4);
        assert!(rt.core_mut().take_full_screen_request().is_none());
        if ends {
            bench.updates.send(Update::End).unwrap();
            wait(&mut rt, 0.4);
        } else {
            press(&mut rt, Key::Escape);
        }
        assert_eq!(rt.state.route, Route::Home);
        assert!(rt.core_mut().take_full_screen_request().is_none());
        // The page still knows what the window does, for the next video.
        assert!(rt.state.screens.watch.is_fullscreen());
    }
}

/// A long list opens where its current line is.
#[test]
fn a_sheet_opens_at_the_line_that_is_current() {
    let (mut rt, _bench) = television("e1", 700.);
    rt.update(|s, _| {
        for number in 4..=20 {
            let mut episode = Item::new(
                &format!("e{number}"),
                Kind::Episode,
                "series",
                &format!("Part {number}"),
            );
            episode.series_id = Some("show".into());
            episode.series_title = Some("Tidewater".into());
            episode.season_number = Some(1);
            episode.episode_number = Some(number);
            episode.versions = vec![version(&episode.id)];
            s.catalog.insert(episode, false);
        }
        // The one that plays is near the end of its season.
        s.catalog.item_mut("e1").unwrap().episode_number = Some(21);
    });
    wait(&mut rt, 0.4);
    press(&mut rt, Key::Up);
    walk(&mut rt, "more");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter);
    wait(&mut rt, 1.);
    on(&rt, "episode-e1");
    let line = rt.elements().into_iter().find(|e| e.focused && !e.exiting);
    let [_, y, _, h] = line.unwrap().rect;
    assert!(y > 0. && y + h <= rt.viewport().1, "{y} and {h} tall");
}

/// However fast a keyboard repeats, a held arrow moves at the pace of a controller, and letting
/// go near the end does not end the video.
#[test]
fn a_held_skip_keeps_a_pace_and_stops_before_the_end() {
    let (mut rt, bench) = television("e1", 300.);
    let hold = |rt: &mut Runtime<State>, times: usize| {
        for _ in 0..times {
            rt.repeat_key(Key::Right.into());
            rt.frame(0.04);
        }
    };
    rt.key(Key::Right.into());
    rt.frame(0.04);
    hold(&mut rt, 100);
    let reached = rt.state.screens.watch.remote.position(300.);
    assert!((500. ..800.).contains(&reached), "{reached}");
    hold(&mut rt, 1000);
    wait(&mut rt, 1.);
    let last = seeks(&bench).pop().unwrap();
    assert_eq!(last, LENGTH - super::LAST);
}

#[test]
fn the_remote_stays_where_it_is_after_an_error() {
    let (mut rt, bench) = television("e1", 300.);
    let client = crate::backend::client("http://127.0.0.1:9", "test".into()).unwrap();
    rt.update(|s, _| s.client = Some(client));
    press(&mut rt, Key::Up);
    on(&rt, "play");
    let problem = Update::Problem(crate::player::Problem::Stopped);
    bench.updates.send(problem).unwrap();
    wait(&mut rt, 0.3);
    on(&rt, "watch-retry");
    press(&mut rt, Key::Right);
    // The controls would have gone away by now.
    wait(&mut rt, 6.);
    on(&rt, "watch-leave");
}

#[test]
fn a_seek_on_a_television_is_over_at_a_desk() {
    let (mut rt, bench) = television("e1", 300.);
    press(&mut rt, Key::Right);
    assert_eq!(seeks(&bench), [310.]);
    press(&mut rt, Key::Function(9));
    assert!(!rt.state.tv_mode());
    plays(&mut rt, &bench, 400.);
    let watch = &rt.state.screens.watch;
    assert_eq!(watch.remote.position(watch.position), 400.);
}
