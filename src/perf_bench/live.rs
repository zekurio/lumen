//! A real window on a large catalogue with artwork from loopback, for `scripts/bench-live.py`.
//! The script starts a private compositor, scrolls the window and reads the frame log.

use super::*;

/// JPEGs the size Silo sends them, with enough detail that decoding costs what a photo does.
fn jpeg(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut noise = seed.wrapping_mul(0x9e37_79b9) | 1;
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let n = (noise & 31) as f32;
        let wave = |f: f32, p: f32| ((x as f32 * f + y as f32 * p + seed as f32).sin() + 1.) * 96.;
        image::Rgb([
            (wave(0.021, 0.013) + n) as u8,
            (wave(0.011, 0.027) + n) as u8,
            (wave(0.017, 0.007) + n) as u8,
        ])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    img.write_to(&mut bytes, image::ImageFormat::Jpeg).unwrap();
    bytes.into_inner()
}

/// The large catalogue with every picture on a loopback server. Keep the server alive.
pub(super) fn pictured_catalog() -> (Catalog, Artwork, ConcurrentServer) {
    let posters: Vec<_> = (0..24).map(|n| jpeg(320, 480, n)).collect();
    let backdrops: Vec<_> = (0..8).map(|n| jpeg(1280, 720, n)).collect();
    let server = ConcurrentServer::new(Duration::from_millis(15), move |path| {
        let n = path.bytes().map(usize::from).sum::<usize>();
        let set = if path.contains("backdrop") {
            &backdrops
        } else {
            &posters
        };
        (200, set[n % set.len()].clone())
    });
    let client = Client::new(&server.url(), "bench-device".into())
        .unwrap()
        .as_profile("bench-profile", None);
    let art = Artwork::new(&client);

    let old = large_catalog();
    let mut items = old.items().to_vec();
    for item in &mut items {
        item.poster.remote = Some(art.image(&format!("/api/v2/artwork/poster/{}", item.id)));
        item.backdrop.remote = Some(art.image(&format!("/api/v2/artwork/backdrop/{}", item.id)));
    }
    let catalog = Catalog::new(
        old.libraries().to_vec(),
        items,
        old.sections().to_vec(),
        old.profiles().to_vec(),
    );
    (catalog, art, server)
}

#[test]
#[ignore = "opens a window; run it through scripts/bench-live.py"]
fn window() {
    crate::mpv::prepare_process();
    let (catalog, art, _server) = pictured_catalog();
    let route = match std::env::var("LUMEN_BENCH_PAGE").as_deref() {
        Ok("library") => Route::Library("lib-movies".into()),
        Ok("detail") => Route::Detail("series-001".into()),
        _ => Route::Home,
    };
    rune::set_app_id(crate::ID);
    let app = rune::App::new(crate::spec()).init(move || {
        let mut state = State::demo();
        state.catalog = catalog;
        state.artwork = Some(art);
        state.route = route;
        state
    });
    crate::configure(app).run();
}

/// Plays `LUMEN_BENCH_VIDEO`, an http address, and prints how it goes twice a second.
/// `LUMEN_BENCH_DV` is the Dolby Vision profile Silo would report. `LUMEN_BENCH_BUSY` pauses,
/// seeks and reopens the video as it goes.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "opens a window and needs a video; run it in a private compositor"]
fn video() {
    use crate::backend::playback::{Media, SubtitleSource};
    use rune::{NativeSurface, el, native_surface::SurfaceFit};

    #[derive(Default)]
    struct Screen(NativeSurface);

    fn play(url: String, surface: NativeSurface) {
        let media = Media {
            url: url.parse().unwrap(),
            original: true,
            hls: false,
            audio: 0,
            subtitle: SubtitleSource::None,
            start: 0.,
            dolby_vision: std::env::var("LUMEN_BENCH_DV")
                .ok()
                .and_then(|p| p.parse().ok()),
        };
        while surface.latest_transfer_and_display_size().is_none()
            && rune::native_surface::linux::import_target().is_none()
        {
            std::thread::sleep(Duration::from_millis(50));
        }
        // The app's window is long open when a video starts.
        std::thread::sleep(Duration::from_secs(2));
        eprintln!("keeps HDR: {}", crate::mpv::keeps_hdr());
        let mut generation = 1;
        let mut mpv = crate::mpv::Mpv::open(&media, surface.clone(), generation).unwrap();
        let busy = std::env::var_os("LUMEN_BENCH_BUSY").is_some();
        let mut started = false;
        let mut reported = Instant::now();
        let mut step = 0;
        loop {
            while let Some(event) = mpv.event() {
                eprintln!("{event:?}");
            }
            if !started && mpv.shown() {
                started = true;
                mpv.pause(false).unwrap();
            }
            if reported.elapsed() > Duration::from_millis(500) {
                reported = Instant::now();
                step += 1;
                match step % 6 {
                    _ if !busy => {}
                    1 => mpv.pause(true).unwrap(),
                    2 | 4 => mpv.seek(f64::from(step % 5)).unwrap(),
                    3 => mpv.pause(false).unwrap(),
                    5 => {
                        drop(mpv);
                        generation += 1;
                        started = false;
                        mpv = crate::mpv::Mpv::open(&media, surface.clone(), generation).unwrap();
                    }
                    _ => {}
                }
                assert!(!mpv.failed(), "the renderer stopped");
                eprintln!(
                    "{:.2}s drawn {} dropped {:?} {:?} {:?} on {:?} shown {:?} {:?} error {:?}",
                    mpv.number(c"time-pos").unwrap_or(0.),
                    mpv.frames(),
                    mpv.property(c"frame-drop-count"),
                    mpv.property(c"video-params/colormatrix"),
                    mpv.property(c"video-out-params/gamma"),
                    mpv.property(c"hwdec-current"),
                    surface.latest_transfer_and_display_size(),
                    surface.counts(),
                    surface.last_error(),
                );
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    crate::mpv::prepare_process();
    let url = std::env::var("LUMEN_BENCH_VIDEO").expect("LUMEN_BENCH_VIDEO");
    let surface = NativeSurface::new();
    let shown = surface.clone();
    std::thread::spawn(move || play(url, surface));
    rune::App::new(rune::AppSpec {
        setup: Some(|screen: &mut Screen, wake| screen.0.set_waker(wake)),
        ..rune::AppSpec::new(crate::NAME, crate::SIZE, Screen::default, |screen, cx| {
            let (w, h) = cx.window_size();
            el().size(w, h)
                .fill(crate::theme::VIDEO_BLACK)
                .native_surface(&screen.0, SurfaceFit::Fit)
        })
    })
    .init(move || Screen(shown))
    .run();
}
