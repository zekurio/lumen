//! Opt-in checks against an isolated Silo. No keyring, desktop or real
//! account is touched by the ordinary test suite.

use super::*;
use crate::backend::{Change, FAVOURITES, WATCHLIST};

pub fn server() -> Client {
    let url = std::env::var("LUMEN_TEST_SERVER").expect("LUMEN_TEST_SERVER");
    crate::backend::client(&url, id()).unwrap()
}

pub fn login(client: &Client) -> Client {
    client
        .login(
            &std::env::var("LUMEN_TEST_USER").expect("LUMEN_TEST_USER"),
            &std::env::var("LUMEN_TEST_PASSWORD").expect("LUMEN_TEST_PASSWORD"),
        )
        .expect("sign in on the test server")
        .accept()
}

#[test]
#[ignore = "requires a disposable Silo account on a test server"]
fn sign_in_and_cancel_device_login() {
    let public = server();
    let discovery = public.discover().unwrap();
    assert!(discovery.password);
    let account = login(&public);
    let profiles = account.profiles().unwrap();
    assert!(!profiles.is_empty());
    let login = public.device_login().unwrap();
    assert_eq!(login.display().user_code.len(), 8);
    assert!(matches!(
        public.device_status(&login),
        Ok(DeviceStatus::Pending { .. })
    ));
    public.cancel_device(&login).unwrap();
    account.logout().unwrap();
    assert!(matches!(account.profiles(), Err(Error::Expired)));
}

#[test]
#[ignore = "creates and removes a PIN-protected profile on a disposable Silo"]
fn protected_profile() {
    let account = login(&server());
    let primary = account
        .profiles()
        .unwrap()
        .into_iter()
        .find(|p| p.is_primary && !p.has_pin)
        .expect("an unlocked primary profile");
    let owner = account.as_profile(&primary.id, None);
    let name = format!("Lumen {}", &id()[..8]);
    let created = owner.create_test_profile(&name, "2074").unwrap();
    let id = created.as_str();
    struct Temporary<'a>(&'a Client, &'a str);
    impl Drop for Temporary<'_> {
        fn drop(&mut self) {
            let _ = self.0.delete_test_profile(self.1);
        }
    }
    let delete = Temporary(&owner, id);
    assert!(
        account
            .profiles()
            .unwrap()
            .iter()
            .any(|p| p.id == id && p.has_pin)
    );
    let locked = account.as_profile(id, None);
    assert!(matches!(locked.unread(), Err(Error::Locked)));
    assert!(matches!(
        account.unlock(id, "1234"),
        Err(Error::Rejected(_))
    ));
    let open = account.unlock(id, "2074").unwrap();
    open.unread().unwrap();
    assert!(matches!(locked.unread(), Err(Error::Locked)));
    drop(delete);
    assert!(account.profiles().unwrap().iter().all(|p| p.id != id));
    account.logout().unwrap();
}

#[test]
#[ignore = "requires a disposable Silo with at least one film and series"]
fn load_library() {
    let account = login(&server());
    let profile = account
        .profiles()
        .unwrap()
        .into_iter()
        .find(|p| !p.has_pin)
        .unwrap();
    let client = account.as_profile(&profile.id, None);
    let art = Artwork::new(&client);
    let _ = client.unread().unwrap();
    let _ = client.inbox().unwrap();
    let _ = client.subtitle_providers().unwrap();
    let home = client.home().unwrap();
    assert!(!home.items.is_empty());
    assert!(!home.sections.is_empty());
    let mut movie = false;
    let mut series = false;
    for lib in &home.libraries {
        let page = client.browse(&lib.id, None, None).unwrap();
        assert!(page.total.is_some());
        assert!(page.next.is_none());
        let Some(card) = page.items.first() else {
            continue;
        };
        assert!(
            !client
                .browse("", None, Some(&card.title))
                .unwrap()
                .items
                .is_empty()
        );
        let details = client.detail(&card.id, &lib.id).unwrap();
        match card.kind {
            crate::model::Kind::Series => {
                let episodes = client.episodes(&details[0]).unwrap();
                assert!(!episodes.is_empty());
                let episode = client.watch(&episodes[0].id, &lib.id, None).unwrap();
                assert!(episode.duration_seconds().is_some_and(|d| d > 0));
                series = true;
            }
            crate::model::Kind::Movie => {
                let item = client.watch(&card.id, &lib.id, None).unwrap();
                assert!(!item.versions[0].audio_tracks.is_empty());
                assert!(item.duration_seconds().is_some_and(|d| d > 0));
                if item.versions[0].trickplay_available {
                    let file = &item.versions[0].file_id;
                    let previews = client.previews(&card.id, file).unwrap();
                    assert!(previews.current(file));
                    let sheet = art.preview(previews.at(0.)).pixels().unwrap();
                    for _ in 0..200 {
                        if sheet.size().0 > 0 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(25));
                    }
                    assert!(sheet.size().0 > 0, "could not load the first preview sheet");
                }
                let pixels = art
                    .image(card.poster.remote.as_ref().unwrap().address())
                    .pixels()
                    .unwrap();
                for _ in 0..100 {
                    if pixels.size().0 > 0 {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
                assert!(pixels.size().0 > 0);
                movie = true;
            }
            _ => {}
        }
    }
    account.logout().unwrap();
    assert!(series && movie);
}

#[test]
#[ignore = "changes watch history and lists on a disposable Silo"]
fn save_and_clear() {
    let account = login(&server());
    let profile = account
        .profiles()
        .unwrap()
        .into_iter()
        .find(|p| !p.has_pin)
        .unwrap();
    let client = account.as_profile(&profile.id, None);
    let movie = client
        .home()
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.kind == crate::model::Kind::Movie)
        .unwrap();
    let id = movie.id;
    assert_eq!(
        client.item_link(&id).unwrap(),
        format!("{}/item/{id}", client.base())
    );
    for on in [true, false] {
        client.change(&id, Change::Watched(on)).unwrap();
        client.change(&id, Change::Favourite(on)).unwrap();
        client.change(&id, Change::Watchlist(on)).unwrap();
        let card = client.detail(&id, "").unwrap().pop().unwrap();
        assert_eq!(card.user.played, on);
        assert_eq!(card.user.in_watchlist, on);
        assert_eq!(card.user.is_favorite, on);
        for list in [WATCHLIST, FAVOURITES] {
            let page = client.browse(list, None, None).unwrap();
            assert_eq!(page.items.iter().any(|i| i.id == id), on);
        }
    }
    client.change(&id, Change::ClearProgress).unwrap();
    account.logout().unwrap();
}

#[test]
#[ignore = "requires a disposable Silo film with two audio and two subtitle tracks"]
fn playback_protocol() {
    use lumen_media::SubtitleSource;
    use playback::{Replan, Sample, Session, Start};
    let account = login(&server());
    let profile = account
        .profiles()
        .unwrap()
        .into_iter()
        .find(|p| !p.has_pin)
        .unwrap();
    let client = account.as_profile(&profile.id, None);
    let movie = client
        .home()
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.kind == crate::model::Kind::Movie)
        .unwrap();
    let item = client.watch(&movie.id, "", None).unwrap();
    let mut session = Session::start(
        &client,
        &item.versions[0].file_id,
        Start {
            capabilities: lumen_media::Capabilities {
                keeps_hdr: crate::mpv::keeps_hdr(),
            },
            fixed_file: true,
            position: Some(12.5),
            disposable: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(session.media().unwrap().original);
    assert_eq!(session.plan.timeline.source_start_seconds, 12.5);
    session.event("plan_selected").unwrap();
    session
        .progress(Sample {
            position: 13.,
            paused: false,
        })
        .unwrap();
    session
        .progress(Sample {
            position: 5.,
            paused: true,
        })
        .unwrap();
    session.replan(&Replan::Audio(1), 5.).unwrap();
    assert_eq!(session.plan.audio(), 1);
    session.replan(&Replan::Subtitle(Some(0)), 5.).unwrap();
    assert_eq!(session.plan.subtitle_index(), Some(0));
    assert!(matches!(
        session.media().unwrap().subtitle,
        SubtitleSource::Text { .. }
    ));
    session.replan(&Replan::Subtitle(Some(1)), 5.).unwrap();
    assert!(matches!(
        session.media().unwrap().subtitle,
        SubtitleSource::Embedded(_)
    ));
    session.replan(&Replan::Subtitle(None), 5.).unwrap();
    assert!(matches!(
        session.media().unwrap().subtitle,
        SubtitleSource::None
    ));
    let label = session.plan.available_qualities[0].label.clone();
    session.replan(&Replan::Quality(label), 5.).unwrap();
    assert_eq!(session.plan.delivery, "server_transcode_hls");
    session
        .stop(Some(Sample {
            position: 5.,
            paused: true,
        }))
        .unwrap();
    account.logout().unwrap();
}

fn decode(session: &playback::Session, generation: u64) {
    use crate::mpv::{Event, Mpv};
    use std::time::{Duration, Instant};
    let media = session.media().unwrap();
    let surface = rune::NativeSurface::new();
    let mpv = Mpv::open(&media, surface.clone(), generation).expect("open planned stream");
    let start = Instant::now();
    let mut loaded = false;
    let mut restarted = false;
    while start.elapsed() < Duration::from_secs(30) {
        while let Some(event) = mpv.event() {
            match event {
                Event::Loaded => {
                    mpv.tracks(&media).expect("select audio & subtitles");
                    mpv.volume(0.35).unwrap();
                    mpv.mute(true).unwrap();
                    mpv.speed(1.25).unwrap();
                    mpv.subtitle_scale(1.1).unwrap();
                    loaded = true;
                }
                Event::Failed(reason) => {
                    panic!("libmpv failed on {}. {reason:?}", session.plan.delivery)
                }
                Event::Restart => restarted = true,
                Event::End => panic!("file ended before playback advanced"),
            }
        }
        let position = mpv.number(c"time-pos").unwrap_or(0.);
        if loaded && restarted && mpv.flag(c"pause") {
            assert!(
                (position - media.start).abs() < 0.15,
                "First frame on {} at {position:.2} s, expected {:.2} s",
                session.plan.delivery,
                media.start
            );
            if session.plan.subtitle_index().is_some()
                && mpv.property(c"sub-text").is_none_or(|s| s.is_empty())
            {
                if start.elapsed() < Duration::from_secs(3) {
                    std::thread::sleep(Duration::from_millis(12));
                    continue;
                }
                panic!(
                    "No active subtitle on the first paused frame at {position:.2} s, generation {generation}"
                );
            }
            mpv.pause(false).unwrap();
        }
        if loaded && restarted && mpv.frames() >= 3 && position > media.start + 0.15 {
            mpv.pause(true).unwrap();
            assert!(mpv.flag(c"pause"));
            assert!(mpv.flag(c"mute"));
            assert!(surface.last_error().is_none());
            assert!(!mpv.failed());
            if media.original {
                assert_eq!(mpv.number(c"aid"), Some((session.plan.audio() + 1) as f64));
            }
            if session.plan.subtitle_index().is_some() {
                assert!(mpv.number(c"sid").is_some_and(|v| v > 0.));
            }
            if let Some(at) = session.plan.timeline.local_seek(16.) {
                mpv.seek(at).unwrap();
            }
            eprintln!(
                "Decoded {} frames over {} at {position:.2}s",
                mpv.frames(),
                session.plan.delivery
            );
            return;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    panic!(
        "No video on {}. Loaded {loaded}, frames {}, time {:?}",
        session.plan.delivery,
        mpv.frames(),
        mpv.number(c"time-pos")
    );
}

#[test]
#[ignore = "requires a disposable Silo with transcode, two audio and two subtitle tracks"]
fn decode_silo_streams() {
    use playback::{Replan, Session, Start};
    let account = login(&server());
    let profile = account
        .profiles()
        .unwrap()
        .into_iter()
        .find(|p| !p.has_pin)
        .unwrap();
    let client = account.as_profile(&profile.id, None);
    let movie = client
        .home()
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.kind == crate::model::Kind::Movie)
        .unwrap();
    let item = client.watch(&movie.id, "", None).unwrap();
    let mut session = Session::start(
        &client,
        &item.versions[0].file_id,
        Start {
            capabilities: lumen_media::Capabilities {
                keeps_hdr: crate::mpv::keeps_hdr(),
            },
            fixed_file: true,
            position: Some(2.),
            disposable: true,
            ..Default::default()
        },
    )
    .unwrap();
    decode(&session, 1);
    session.replan(&Replan::Audio(1), 5.).unwrap();
    session.replan(&Replan::Subtitle(Some(0)), 8.).unwrap();
    decode(&session, 2);
    session.replan(&Replan::Subtitle(Some(1)), 8.).unwrap();
    decode(&session, 3);
    session.replan(&Replan::Subtitle(None), 5.).unwrap();
    session
        .replan(
            &Replan::Quality(session.plan.available_qualities[0].label.clone()),
            5.,
        )
        .unwrap();
    decode(&session, 4);
    session.replan(&Replan::Subtitle(Some(1)), 8.).unwrap();
    assert_eq!(session.plan.subtitle_index(), Some(1));
    decode(&session, 5);
    let delivery = session.plan.delivery.clone();
    session.replan(&Replan::Reconnect, 10.).unwrap();
    assert_eq!(session.plan.delivery, delivery);
    assert_eq!(session.plan.audio(), 1);
    assert_eq!(session.plan.subtitle_index(), Some(1));
    decode(&session, 6);
    session.stop(None).unwrap();
    // A real decoder failure excludes the failed recipe. Reopening a
    // dropped stream above must keep exactly this recipe eligible.
    let mut fallback = Session::start(
        &client,
        &item.versions[0].file_id,
        Start {
            capabilities: lumen_media::Capabilities {
                keeps_hdr: crate::mpv::keeps_hdr(),
            },
            position: Some(5.),
            disposable: true,
            ..Default::default()
        },
    )
    .unwrap();
    let failed = fallback.plan.plan_attempt_key.clone();
    fallback
        .replan(&Replan::Failure("decoder_failure"), 5.)
        .unwrap();
    assert_ne!(fallback.plan.plan_attempt_key, failed);
    decode(&fallback, 7);
    if !fallback.plan.timeline.can_seek_anywhere {
        fallback.replan(&Replan::Seek, 22.).unwrap();
        assert_eq!(fallback.plan.timeline.source_start_seconds, 22.);
        decode(&fallback, 8);
    }
    fallback.stop(None).unwrap();
    account.logout().unwrap();
}

use crate::app::{self, Route, State};
use rune::{Runtime, TextEdit};
use std::time::{Duration, Instant};

fn wait_for(rt: &mut Runtime<State>, what: &str, done: impl Fn(&State) -> bool) {
    let now = Instant::now();
    loop {
        rt.frame(0.025);
        if let Some(reason) = rt.state.screens.signin.problem.as_deref() {
            panic!("Sign-in failed. {reason}");
        }
        if let Some(reason) = rt.state.player.as_ref().and_then(|p| p.error.as_deref()) {
            panic!("Playback failed. {reason}");
        }
        if let Some(Err(message)) = app::online::page_state(&rt.state) {
            panic!("Page failed. {message}");
        }
        if done(&rt.state) {
            return;
        }
        assert!(
            now.elapsed() < Duration::from_secs(30),
            "Timed out waiting for {what} on {:?}, time {}, paused {}",
            rt.state.route,
            rt.state.screens.watch.position,
            rt.state.screens.watch.paused
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn click(rt: &mut Runtime<State>, key: &str) {
    assert!(
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key)),
        "missing {key}"
    );
    if let Err(reason) = rt.try_click(key) {
        panic!(
            "{reason}, route {:?}, position {}, paused {}, hidden {}, failure {:?}",
            rt.state.route,
            rt.state.screens.watch.position,
            rt.state.screens.watch.paused,
            !rt.state.screens.watch.chrome.visible,
            rt.state.player.as_ref().and_then(|p| p.error.as_deref())
        );
    }
    eprintln!("Clicked {key}");
    rt.frame(0.025);
}

#[test]
#[ignore = "plays and clears progress for a movie in a disposable Silo"]
fn desktop_playback() {
    let mut rt = Runtime::new(
        State::default(),
        crate::ui::view,
        (1280., 720.),
        rune::Env::default(),
    );
    rt.poll = Some(app::poll);
    rt.on_key = Some(app::on_key);
    rt.frame(0.);
    rt.update(|s, _| {
        s.go(Route::SignIn);
        s.screens.signin.address = TextEdit::new(std::env::var("LUMEN_TEST_SERVER").unwrap());
    });
    rt.frame(0.1);
    click(&mut rt, "signin-submit");
    wait_for(&mut rt, "discovery", |s| s.server.is_some());
    rt.update(|s, _| {
        s.screens.signin.name = TextEdit::new(std::env::var("LUMEN_TEST_USER").unwrap());
        s.screens.signin.password = TextEdit::new(std::env::var("LUMEN_TEST_PASSWORD").unwrap());
    });
    rt.frame(0.1);
    click(&mut rt, "signin-submit");
    wait_for(&mut rt, "home", |s| {
        s.route == Route::Home && !s.catalog.items().is_empty()
    });
    let id = rt
        .state
        .catalog
        .items()
        .iter()
        .find(|i| i.kind == crate::model::Kind::Movie)
        .unwrap()
        .id
        .clone();
    let client = rt.state.client.clone().unwrap();
    client.change(&id, Change::ClearProgress).unwrap();
    rt.update(|s, _| s.go(Route::Detail(id.clone())));
    wait_for(&mut rt, "detail", |s| app::online::page_state(s).is_none());
    click(&mut rt, "detail-play");
    wait_for(&mut rt, "first frames", |s| s.screens.watch.position > 0.25);
    click(&mut rt, "play");
    wait_for(&mut rt, "pause", |s| s.screens.watch.paused);
    click(&mut rt, "fwd10");
    wait_for(&mut rt, "seek", |s| s.screens.watch.position > 9.9);
    click(&mut rt, "audio");
    click(&mut rt, "track-1");
    wait_for(&mut rt, "audio selection", |s| {
        s.screens.watch.audio == 1 && !s.player.as_ref().unwrap().loading
    });
    click(&mut rt, "subtitles");
    click(&mut rt, "track-0");
    wait_for(&mut rt, "subtitle selection", |s| {
        s.screens.watch.subtitle == Some(0) && !s.player.as_ref().unwrap().loading
    });
    click(&mut rt, "plan");
    click(&mut rt, "quality-1");
    wait_for(&mut rt, "HLS", |s| {
        s.player.as_ref().is_some_and(|p| {
            !p.loading
                && p.info
                    .as_ref()
                    .is_some_and(|i| i.method == crate::model::PlayMethod::Transcode)
        })
    });
    assert!(rt.state.screens.watch.paused);
    click(&mut rt, "play");
    wait_for(&mut rt, "advance", |s| s.screens.watch.position > 12.);
    click(&mut rt, "back");
    wait_for(&mut rt, "stop", |s| {
        s.player.is_none() && s.stopping.is_empty() && app::online::page_state(s).is_none()
    });
    assert!(matches!(rt.state.route, Route::Detail(_)));
    let saved = client
        .watch(&id, "", None)
        .unwrap()
        .position_seconds()
        .expect("resume point");
    assert!((11..=20).contains(&saved), "resume at {saved}");
    click(&mut rt, "detail-play");
    wait_for(&mut rt, "resume", |s| {
        s.player.as_ref().is_some_and(|p| !p.loading)
    });
    assert!((rt.state.screens.watch.position - f64::from(saved)).abs() < 2.);
    click(&mut rt, "back");
    wait_for(&mut rt, "stop", |s| {
        s.player.is_none() && s.stopping.is_empty()
    });
    client.change(&id, Change::ClearProgress).unwrap();
    client.logout().unwrap();
}

/// Sign in with an interactive device approval for a read-only catalogue
/// check and one short, muted playback. Keep grants and tokens in memory.
/// Only the public verification link and confirmation number reach the user.
#[test]
#[cfg(unix)]
#[ignore = "requires LUMEN_TEST_SERVER, LUMEN_PAIRING_FILE and browser approval"]
fn browser_playback() {
    use crate::model::PlayMethodText;
    use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};
    struct Verification(PathBuf);
    impl Drop for Verification {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let path = PathBuf::from(std::env::var_os("LUMEN_PAIRING_FILE").expect("LUMEN_PAIRING_FILE"));
    let public = server();
    public.discover().expect("server discovery");
    let login = public.device_login().expect("device authorization");
    let link = login.link(&public).expect("browser verification link");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    let verification = Verification(path);
    writeln!(file, "{link}\n{}", login.display().user_code).unwrap();
    drop(file);
    eprintln!("Ready for device approval");
    let start = Instant::now();
    let mut wait = login.interval.max(1);
    let account = loop {
        std::thread::sleep(Duration::from_secs(wait));
        assert!(
            start.elapsed().as_secs() < login.expires_in,
            "Device request expired"
        );
        match public.device_status(&login) {
            Ok(DeviceStatus::Pending { after, .. }) => wait = after,
            Err(Error::Status(429, after)) => wait = after.unwrap_or(10),
            Ok(DeviceStatus::Approved(login)) => break login.accept(),
            Err(error) => panic!("Approval failed. {error:?}"),
        }
    };
    drop(verification);
    struct SignedIn(Client);
    impl Drop for SignedIn {
        fn drop(&mut self) {
            let _ = self.0.logout();
        }
    }
    let guard = SignedIn(account.clone());
    let profiles = account.profiles().expect("profiles");
    let profile = profiles
        .iter()
        .find(|p| p.is_primary && !p.has_pin)
        .or_else(|| profiles.iter().find(|p| !p.has_pin && !p.is_child))
        .expect("an unlocked profile");
    let client = account.as_profile(&profile.id, None);
    let art = Artwork::new(&client);
    eprintln!("Device approved and profile selected");
    let home = client.home().expect("home");
    eprintln!(
        "Loaded {} libraries and {} home rows",
        home.libraries.len(),
        home.sections.len()
    );
    let mut state = State {
        session: app::Session::SignedIn,
        catalog: crate::model::Catalog::new(
            home.libraries.clone(),
            home.items,
            home.sections,
            profiles.clone(),
        ),
        route: Route::Home,
        ..State::default()
    };
    state.connection.tv_mode = true;
    // Use the live catalogue with writes and player creation disconnected.
    let mut window = Runtime::new(state, crate::ui::view, (1920., 1080.), rune::Env::default());
    window.on_key = Some(app::on_key);
    window.frame(0.);
    window.frame(0.1);
    window.key(rune::Key::Down.into());
    window.frame(0.2);
    assert!(
        window
            .elements()
            .iter()
            .any(|e| e.focused && e.focus_visible)
    );
    window.key(rune::Key::Function(2).into());
    window.frame(0.2);
    assert!(
        window
            .elements()
            .iter()
            .any(|e| e.focused && e.key.as_deref() == Some("tv-search"))
    );
    window.key(rune::Key::Down.into());
    window.frame(0.2);
    window.key(rune::Key::Enter.into());
    window.frame(0.2);
    assert!(matches!(window.state.route, Route::Library(_)));
    drop(window);
    eprintln!("Navigated TV home and opened a library from the sidebar");
    let lib = home
        .libraries
        .iter()
        .find(|l| {
            matches!(
                l.kind,
                crate::model::LibraryKind::Movies | crate::model::LibraryKind::Mixed
            )
        })
        .expect("movie library");
    let page = client
        .browse(&lib.id, None, None)
        .expect("first catalogue page");
    let card = page
        .items
        .iter()
        .find(|i| {
            i.kind == crate::model::Kind::Movie
                && i.availability == crate::model::Availability::Available
        })
        .expect("a movie");
    let details = client.detail(&card.id, &lib.id).expect("details");
    assert!(!details.is_empty());
    let item = details.last().unwrap();
    if let Some(poster) = item.poster.remote.as_ref().or(card.poster.remote.as_ref()) {
        let pixels = art.image(poster.address()).pixels().unwrap();
        for _ in 0..120 {
            if pixels.size().0 > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(pixels.size().0 > 0, "poster did not load");
        eprintln!("Rendered an authenticated poster");
    }
    let player = crate::player::Player::spawn(
        client,
        crate::player::Request {
            id: card.id.clone(),
            library: lib.id.clone(),
            file: None,
            restart: true,
            room_position: None,
            preparation: None,
            prefs: Default::default(),
            volume: 0.,
            muted: true,
            speed: 1.,
            disposable: true,
        },
        None,
        0,
    );
    let start = Instant::now();
    let mut first = None;
    loop {
        use crate::player::Update;
        assert!(start.elapsed().as_secs() < 100, "Playback timed out");
        match player.take_update() {
            Some(Update::Ready(_, info)) => eprintln!("Received {} plan", info.method.label()),
            Some(Update::Time {
                position,
                buffering: false,
                ..
            }) => {
                if position - *first.get_or_insert(position) > 0.5 {
                    break;
                }
            }
            Some(Update::Problem(error)) => panic!("Player failed. {error:?}"),
            Some(Update::Warning(message)) => eprintln!("Player warning. {message}"),
            Some(Update::End) => panic!("Unexpected end of video"),
            _ => std::thread::sleep(Duration::from_millis(30)),
        }
    }
    assert!(player.surface.last_error().is_none());
    player.join().expect("server stop");
    eprintln!("Decoded video and confirmed stop");
    drop(guard);
}

#[test]
#[ignore = "plays two episodes in a disposable Silo"]
fn episode_navigation() {
    use crate::model::{Catalog, Kind};
    let account = login(&server());
    let profiles = account.profiles().unwrap();
    let profile = profiles.iter().find(|p| !p.has_pin).unwrap();
    let client = account.as_profile(&profile.id, None);
    let art = Artwork::new(&client);
    let series = client
        .home()
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.kind == Kind::Series)
        .unwrap();
    let seasons = client.detail(&series.id, "").unwrap();
    let episodes = client.episodes(&seasons[0]).unwrap();
    assert!(episodes.len() >= 2);
    let mut catalog = Catalog::new(vec![], vec![], vec![], profiles);
    catalog.set_profile(client.profile().unwrap());
    // Start with just a watch id. Neither the series nor its pages have
    // been visited. The app must resolve neighbours from Silo itself.
    let state = State {
        catalog,
        session: app::Session::SignedIn,
        client: Some(client.clone()),
        artwork: Some(art),
        route: Route::Player(episodes[0].id.clone()),
        history: vec![Route::Home],
        ..Default::default()
    };
    let mut rt = Runtime::new(state, crate::ui::view, (1280., 720.), rune::Env::default());
    rt.poll = Some(app::poll);
    rt.frame(0.);
    wait_for(&mut rt, "neighbours", |s| {
        s.catalog.item(&episodes[1].id).is_some() && s.player.as_ref().is_some_and(|p| !p.loading)
    });
    click(&mut rt, "next");
    wait_for(&mut rt, "next", |s| {
        s.screens.watch.id.as_ref() == Some(&episodes[1].id)
            && s.player.as_ref().is_some_and(|p| !p.loading)
    });
    click(&mut rt, "previous");
    wait_for(&mut rt, "previous", |s| {
        s.screens.watch.id.as_ref() == Some(&episodes[0].id)
            && s.player.as_ref().is_some_and(|p| !p.loading)
    });
    let player = rt.state.player.as_ref().unwrap();
    let end = player.info.as_ref().unwrap().duration;
    assert!(end > 3.);
    player.send(crate::player::Command::Seek(end - 2.5));
    wait_for(&mut rt, "natural end and automatic next episode", |s| {
        s.screens.watch.id.as_ref() == Some(&episodes[1].id)
            && s.player.as_ref().is_some_and(|p| !p.loading)
            && s.stopping.is_empty()
    });
    assert!(client.watch(&episodes[0].id, "", None).unwrap().user.played);
    click(&mut rt, "back");
    wait_for(&mut rt, "finish", |s| {
        s.route == Route::Home && s.player.is_none() && s.stopping.is_empty()
    });
    for ep in &episodes[..2] {
        client.change(&ep.id, Change::Watched(false)).unwrap();
        client.change(&ep.id, Change::ClearProgress).unwrap();
    }
    account.logout().unwrap();
}
