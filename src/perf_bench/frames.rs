//! What one scroll frame costs on the CPU, without a window. Quick enough to try a change against.
//!   LUMEN_BENCH_PAGE=home cargo test --release --locked perf_bench::frames -- --ignored --nocapture

use super::*;

/// The desktop this was tuned on: 1440p at 280 Hz leaves 3.6 ms for a frame.
const VIEW: (f32, f32) = (2560., 1440.);
const HZ: f64 = 280.;

#[test]
#[ignore = "a benchmark"]
fn frames() {
    let (catalog, art, _server) = live::pictured_catalog();
    let mut rt = make_runtime(catalog);
    rt.set_viewport(VIEW, 1.);
    rt.set_wheel_curve(crate::theme::tok::motion::WHEEL);
    rt.update(|s: &mut State, _| {
        s.artwork = Some(art);
        s.route = match std::env::var("LUMEN_BENCH_PAGE").as_deref() {
            Ok("library") => Route::Library(crate::model::MOVIES.into()),
            Ok("detail") => Route::Detail("series-001".into()),
            _ => Route::Home,
        };
    });
    // Let the pictures arrive and every entrance finish.
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        rt.frame(1. / 60.);
        thread::sleep(Duration::from_millis(4));
    }
    // Over the tiles, so that hovering them is part of what is measured.
    let (x, y) = (VIEW.0 / 2., 800.);
    rt.pointer_move(x, y);
    let before = rt.core().fast_path_paint_keep_snapshot();
    let mut ns = Vec::new();
    for i in 0..1120 {
        // Two notches every 90 ms, down for half the run and back up.
        if i % 25 < 2 {
            let dy = if i < 560 { -120. } else { 120. };
            rt.wheel_event(rune::WheelEvent::new(0., dy).at(x, y).notch(true));
        }
        let t = Instant::now();
        rt.frame(1. / HZ);
        ns.push(t.elapsed().as_nanos());
    }
    let after = rt.core().fast_path_paint_keep_snapshot();
    let d = |a: u64, b: u64| (b - a) as f64 / ns.len() as f64;
    println!(
        "nodes per frame: reused {:.0}, painted {:.0}",
        d(before.hits, after.hits),
        d(before.misses, after.misses)
    );
    let s = summarize(ns);
    println!(
        "avg {:.3} p95 {:.3} max {:.3} ms",
        s.avg_ms, s.p95_ms, s.max_ms
    );
}
