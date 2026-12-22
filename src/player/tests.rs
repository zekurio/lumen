use super::*;
use crate::{
    model::Kind,
    silo::{playback::SubtitleSource, test_server::Server},
};
use std::time::Duration;

fn worker() -> (
    Sender<Input>,
    Receiver<Work>,
    Receiver<Update>,
    JoinHandle<()>,
) {
    let (to_decoder, rx) = mpsc::channel();
    let (server, work) = mpsc::channel();
    let (updates, ui) = mpsc::channel();
    let worker = thread::spawn(move || {
        let request = Request {
            id: "film".into(),
            library: "films".into(),
            file: None,
            restart: false,
            prefs: Default::default(),
            muted: true,
            speed: 1.,
            volume: 0.,
            disposable: true,
        };
        let sink = Sink {
            updates,
            wake: None,
        };
        decoder::Decoder::new(NativeSurface::new(), sink, server, &request).run(rx);
    });
    (to_decoder, work, ui, worker)
}

fn clip(url: String, duration: f64) -> Input {
    let timeline = serde_json::from_value(serde_json::json!({
        "source_start_seconds":0., "player_start_seconds":0.,
        "timeline_offset_seconds":0., "can_seek_anywhere":true
    }))
    .unwrap();
    let item = Item::new("film", Kind::Movie, "films", "Film");
    Input::Load(Box::new(Prepared {
        media: Media {
            url: url.parse().unwrap(),
            original: true,
            hls: false,
            audio: 0,
            subtitle: SubtitleSource::None,
            dolby_vision: None,
            start: 0.,
        },
        item: Box::new(item),
        info: Info {
            method: PlayMethod::DirectPlay,
            quality: "auto".into(),
            active: None,
            qualities: vec![],
            audio: 0,
            subtitle_tracks: vec![],
            subtitle: None,
            duration,
            timeline,
        },
    }))
}

/// One second of video with no HTTP Range support.
fn stream() -> Server {
    Server::new(|_, _, _| {
        let mut bytes = b"YUV4MPEG2 W160 H90 F24:1 Ip A1:1 C420jpeg\n".to_vec();
        for i in 0..24 {
            bytes.extend_from_slice(b"FRAME\n");
            bytes.extend(std::iter::repeat_n(32 + 5 * i, 160 * 90));
            bytes.extend(std::iter::repeat_n(128, 160 * 45));
        }
        (200, bytes)
    })
}

#[test]
fn a_paused_remux_discards_preroll_before_its_first_sample() {
    let server = stream();
    let (input, work, _updates, decoder) = worker();
    let Input::Load(mut plan) = clip(format!("{}/film.y4m", server.url()), 60.) else {
        unreachable!()
    };
    plan.media.original = false;
    plan.media.start = 0.5;
    plan.info.method = PlayMethod::DirectStream;
    plan.info.timeline = serde_json::from_value(serde_json::json!({
        "source_start_seconds":35.5, "player_start_seconds":0.5,
        "timeline_offset_seconds":35., "can_seek_anywhere":false
    }))
    .unwrap();
    input.send(Input::Control(Command::Pause(true))).unwrap();
    input.send(Input::Load(plan)).unwrap();
    let recv = || work.recv_timeout(Duration::from_secs(8)).unwrap();
    assert!(matches!(recv(), Work::FirstFrame));
    let Work::Progress(sample) = recv() else {
        panic!("no first sample")
    };
    assert!(
        sample.paused && (sample.position - 35.5).abs() < 0.05,
        "started at {}",
        sample.position
    );
    input.send(Input::Control(Command::Seek(42.))).unwrap();
    assert!(matches!(recv(), Work::Replan(Replan::Seek, 42.)));
    input.send(Input::Control(Command::Stop)).unwrap();
    decoder.join().unwrap();
}

#[test]
fn the_clock_waits_for_the_first_picture() {
    // Nothing shows the picture here, so the decoder waits as long as it ever does.
    let server = stream();
    let (input, work, _updates, decoder) = worker();
    input
        .send(clip(format!("{}/film.y4m", server.url()), 60.))
        .unwrap();
    let recv = || work.recv_timeout(Duration::from_secs(8)).unwrap();
    assert!(matches!(recv(), Work::FirstFrame));
    let Work::Progress(sample) = recv() else {
        panic!("no first sample")
    };
    assert!(sample.position < 0.1, "started at {}", sample.position);
    input.send(Input::Control(Command::Stop)).unwrap();
    decoder.join().unwrap();
}

#[test]
fn an_early_end_reconnects_at_the_last_frame_instead_of_advancing() {
    // The plan describes a longer feature, as when a server closes a
    // response mid-film.
    let server = stream();
    let (input, work, updates, decoder) = worker();
    input
        .send(clip(format!("{}/film.y4m", server.url()), 60.))
        .unwrap();
    let mut played = false;
    loop {
        match work.recv_timeout(Duration::from_secs(12)).unwrap() {
            Work::FirstFrame => played = true,
            Work::Progress(sample) => assert!(sample.position < 1.5),
            Work::Replan(Replan::Reconnect, at) => {
                assert!(played && (0.25..1.5).contains(&at), "interruption at {at}");
                break;
            }
            Work::Replan(op, _) => panic!("unexpected recovery {op:?}"),
            Work::Stop(_) => panic!("treated a truncated stream as complete"),
        }
    }
    input.send(Input::Disconnected(0.9)).unwrap();
    input.send(Input::Control(Command::Stop)).unwrap();
    let Work::Stop(Some(sample)) = work.recv_timeout(Duration::from_secs(3)).unwrap() else {
        panic!("did not cancel reconnect")
    };
    assert!(sample.position < 1.5);
    decoder.join().unwrap();
    assert!(
        updates
            .try_iter()
            .all(|u| !matches!(u, Update::End | Update::Problem(_)))
    );
}

#[test]
fn a_paused_viewer_can_change_the_reconnect_position_before_resuming() {
    let (input, work, _updates, decoder) = worker();
    input.send(Input::Control(Command::Pause(true))).unwrap();
    input.send(Input::Disconnected(12.)).unwrap();
    input.send(Input::Control(Command::Seek(42.))).unwrap();
    assert!(matches!(
        work.recv_timeout(Duration::from_millis(1200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    input.send(Input::Control(Command::Pause(false))).unwrap();
    assert!(matches!(
        work.recv_timeout(Duration::from_secs(4)),
        Ok(Work::Replan(Replan::Reconnect, 42.))
    ));
    input.send(Input::Control(Command::Stop)).unwrap();
    decoder.join().unwrap();
}

#[test]
fn unchanged_direct_subtitle_plans_keep_the_decoder() {
    let server = stream();
    let url = format!("{}/film.y4m", server.url());
    let (input, work, updates, decoder) = worker();
    input.send(Input::Control(Command::Pause(true))).unwrap();
    input.send(clip(url.clone(), 1.)).unwrap();
    let recv = || work.recv_timeout(Duration::from_secs(8)).unwrap();
    assert!(matches!(recv(), Work::FirstFrame));
    assert!(matches!(recv(), Work::Progress(_)));
    for selection in [Some(0), None] {
        input
            .send(Input::Control(Command::Plan(Replan::Subtitle(selection))))
            .unwrap();
        assert!(matches!(recv(), Work::Replan(Replan::Subtitle(_), _)));
        let Input::Load(mut plan) = clip(url.clone(), 1.) else {
            unreachable!()
        };
        if selection.is_some() {
            plan.media.subtitle = SubtitleSource::Text {
                content: "1\n00:00:00,000 --> 00:00:00,900\nTest\n\n".into(),
                delay: 0.,
            };
        }
        input.send(Input::Load(plan)).unwrap();
        assert!(matches!(recv(), Work::FirstFrame));
        assert!(matches!(
            recv(),
            Work::Progress(Sample { paused: true, .. })
        ));
        assert!(
            !updates
                .try_iter()
                .any(|e| matches!(e, Update::Loading | Update::Problem(_)))
        );
    }
    input.send(Input::Control(Command::Stop)).unwrap();
    decoder.join().unwrap();
}
