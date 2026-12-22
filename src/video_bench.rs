//! Plays a video in a real window with nothing else in it and prints how it goes.

use std::time::{Duration, Instant};

use rune::{NativeSurface, el, native_surface::SurfaceFit};

use crate::backend::playback::{Media, SubtitleSource};

/// Plays `LUMEN_BENCH_VIDEO`, an http address, and prints how it goes twice a second.
/// `LUMEN_BENCH_DV` is the Dolby Vision profile Silo would report. `LUMEN_BENCH_BUSY` pauses,
/// seeks and reopens the video as it goes. `LUMEN_BENCH_CPU` draws it on the CPU.
///
/// With Rune's `--snap` it draws the picture at `LUMEN_BENCH_START` seconds without a window.
pub fn run() {
    let url = std::env::var("LUMEN_BENCH_VIDEO").expect("LUMEN_BENCH_VIDEO");
    let surface = NativeSurface::new();
    let shown = surface.clone();
    std::thread::spawn(move || play(url, surface));
    if rune::is_headless() {
        let start = Instant::now();
        while shown.latest_transfer_and_display_size().is_none() {
            assert!(start.elapsed() < Duration::from_secs(20), "no frame");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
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

#[derive(Default)]
struct Screen(NativeSurface);

fn play(url: String, surface: NativeSurface) {
    let media = Media {
        url: url.parse().unwrap(),
        original: true,
        hls: false,
        audio: 0,
        subtitle: SubtitleSource::None,
        start: std::env::var("LUMEN_BENCH_START")
            .ok()
            .and_then(|at| at.parse().ok())
            .unwrap_or(0.),
        dolby_vision: std::env::var("LUMEN_BENCH_DV")
            .ok()
            .and_then(|p| p.parse().ok()),
    };
    let cpu = std::env::var_os("LUMEN_BENCH_CPU").is_some();
    // Without a window Rune names no GPU to share frames with, and the CPU draws them.
    #[cfg(target_os = "linux")]
    while !cpu
        && !rune::is_headless()
        && surface.latest_transfer_and_display_size().is_none()
        && rune::native_surface::linux::import_target().is_none()
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    // The app's window is long open when a video starts.
    std::thread::sleep(Duration::from_secs(2));
    if cpu {
        crate::mpv::draw_on_cpu();
    }
    eprintln!("keeps HDR: {}", crate::mpv::keeps_hdr());
    let mut generation = 1;
    let mut opened = Instant::now();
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
            eprintln!("first picture after {} ms", opened.elapsed().as_millis());
            mpv.mute(true).unwrap();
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
                    opened = Instant::now();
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
