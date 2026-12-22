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
    let client = crate::backend::client(&server.url(), "bench-device".into())
        .unwrap()
        .as_profile("bench-profile", None);
    let art = Artwork::new(&client);

    let old = large_catalog();
    let mut items = old.items().to_vec();
    for item in &mut items {
        item.poster.remote = Some(crate::model::ImageRef::new(format!(
            "/api/v2/artwork/poster/{}",
            item.id
        )));
        item.backdrop.remote = Some(crate::model::ImageRef::new(format!(
            "/api/v2/artwork/backdrop/{}",
            item.id
        )));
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

/// Needs a video in `LUMEN_BENCH_VIDEO`. On macOS, where only the main thread may open a window,
/// the debug build does the same.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "opens a window and needs a video; run it in a private compositor"]
fn video() {
    crate::mpv::prepare_process();
    crate::video_bench::run();
}
