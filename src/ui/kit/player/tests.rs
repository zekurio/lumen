use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime};

use super::controls::volume_icon;
use super::gallery::{CHROME, LOG, PLAYBACK, demo_on, sample, setup};
use super::*;
use crate::ui::icons;

const W: f32 = 1280.0;
const H: f32 = 720.0;

/// The chrome alone over the window, driven by the gallery's sample state.
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = s.theme(cx.system_dark());
    let p = s.scratch.or(PLAYBACK, sample());
    let c = s.scratch.or(CHROME, Chrome::default());
    chrome(&t, &p, &c, W, H, &demo_on())
}

fn runtime() -> Runtime<State> {
    let mut s = State::default();
    setup(&mut s);
    let mut rt = Runtime::new(s, view, (W, H), Env::default());
    rt.frame(0.0);
    rt
}

fn log(rt: &Runtime<State>) -> Vec<Action> {
    rt.state.scratch.or(LOG, Vec::<Action>::new())
}

fn playback(rt: &Runtime<State>) -> Playback {
    rt.state.scratch.or(PLAYBACK, sample())
}

fn seeks(rt: &Runtime<State>) -> Vec<Action> {
    log(rt)
        .into_iter()
        .filter(|a| matches!(a, Action::Scrubbing(_) | Action::SeekTo(_)))
        .collect()
}

fn press_key(rt: &mut Runtime<State>, key: Key, shift: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(0.0);
}

#[test]
fn pressing_play_reports_and_toggles() {
    let mut rt = runtime();
    assert!(!playback(&rt).paused);
    rt.click("play");
    assert!(log(&rt).contains(&Action::TogglePlay));
    assert!(playback(&rt).paused);
    rt.click("play");
    assert!(!playback(&rt).paused);
}

#[test]
fn a_drag_on_the_seek_bar_scrubs_in_order_and_seeks_once() {
    let mut rt = runtime();
    let (cx, cy) = rt.find("seek").expect("seek bar");
    let seek_w = W - 2.0 * 16.0 - 2.0 * 12.0 - 2.0 * 4.0;
    let x0 = cx - seek_w / 2.0;
    let duration = playback(&rt).duration;
    for (i, f) in [0.25f32, 0.4, 0.6, 0.75].into_iter().enumerate() {
        let x = x0 + seek_w * f;
        if i == 0 {
            rt.pointer_down(x, cy);
        } else {
            rt.pointer_move(x, cy);
        }
        rt.frame(0.0);
    }
    let during = seeks(&rt);
    assert!(
        during.iter().all(|a| matches!(a, Action::Scrubbing(_))),
        "{during:?}"
    );
    let times: Vec<f64> = during
        .iter()
        .map(|a| match a {
            Action::Scrubbing(at) => *at,
            _ => unreachable!(),
        })
        .collect();
    assert!(times.len() >= 2, "{times:?}");
    assert!(times.windows(2).all(|w| w[0] <= w[1]), "{times:?}");
    // The bar follows the drag.
    let shown = rt.state.scratch.or(CHROME, Chrome::default()).scrub;
    assert!(shown.is_some());

    rt.pointer_up(x0 + seek_w * 0.75, cy);
    rt.frame(0.0);
    let all = seeks(&rt);
    let finals: Vec<_> = all
        .iter()
        .filter(|a| matches!(a, Action::SeekTo(_)))
        .collect();
    assert_eq!(finals.len(), 1, "{all:?}");
    assert!(matches!(all.last(), Some(Action::SeekTo(_))));
    let Action::SeekTo(end) = *finals[0] else {
        unreachable!()
    };
    assert!((end / duration - 0.75).abs() < 0.01, "{end}");
    assert!((playback(&rt).position - end).abs() < 1e-6);
    assert_eq!(rt.state.scratch.or(CHROME, Chrome::default()).scrub, None);
}

#[test]
fn arrow_keys_seek_by_5_and_by_30_with_shift() {
    let mut rt = runtime();
    rt.focus_by_role("slider", "Seek");
    rt.frame(0.0);
    let start = playback(&rt).position;
    press_key(&mut rt, Key::Right, false);
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(start + 5.0)));
    press_key(&mut rt, Key::Right, true);
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(start + 35.0)));
    press_key(&mut rt, Key::Left, true);
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(start + 5.0)));
    press_key(&mut rt, Key::Left, false);
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(start)));
    press_key(&mut rt, Key::Home, false);
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(0.0)));
    press_key(&mut rt, Key::End, false);
    let duration = playback(&rt).duration;
    assert_eq!(seeks(&rt).last(), Some(&Action::SeekTo(duration)));
}

#[test]
fn times_format_as_the_board_does() {
    assert_eq!(format_time(3765.0), "1:02:45");
    assert_eq!(format_time(42.0 * 60.0 + 7.0), "42:07");
    assert_eq!(format_time(29.0 * 60.0 + 44.9), "29:44");
    assert_eq!(format_time(5.0), "0:05");
    assert_eq!(format_time(-3.0), "0:00");
    assert_eq!(format_time(f64::NAN), "0:00");
    assert_eq!(spoken_time(3765.0), "1 hour 2 minutes 45 seconds");
    assert_eq!(spoken_time(0.0), "0 seconds");
    assert_eq!(clock_time(22.0 * 3600.0 + 14.0 * 60.0), "22:14");
}

#[test]
fn the_mute_icon_follows_the_level() {
    assert_eq!(volume_icon(0.7, true).name, icons::VOLUME_OFF.name);
    assert_eq!(volume_icon(0.0, false).name, icons::VOLUME_SILENT.name);
    assert_eq!(volume_icon(0.25, false).name, icons::VOLUME_LOW.name);
    assert_eq!(volume_icon(0.9, false).name, icons::VOLUME.name);

    let mut rt = runtime();
    rt.click("mute");
    assert!(playback(&rt).muted);
    assert!(rt.find_by_role("button", "Unmute").is_ok());
    rt.click("mute");
    assert!(!playback(&rt).muted);
}

#[test]
fn the_volume_slider_opens_on_hover_and_takes_arrows() {
    let mut rt = runtime();
    assert!(rt.find("volume-slider").is_none());
    let (x, y) = rt.find("mute").expect("mute");
    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert!(rt.find("volume-slider").is_some());
    rt.focus_by_role("slider", "Volume");
    rt.frame(0.0);
    let before = playback(&rt).volume;
    press_key(&mut rt, Key::Right, false);
    assert!((playback(&rt).volume - (before + 0.05)).abs() < 1e-4);
}

#[test]
fn opening_a_list_and_picking_closes_it() {
    let mut rt = runtime();
    rt.click("subtitles");
    assert_eq!(
        rt.state.scratch.or(CHROME, Chrome::default()).open,
        Some(Panel::Subtitles)
    );
    rt.click("track-2");
    assert_eq!(playback(&rt).subtitle, Some(2));
    assert_eq!(rt.state.scratch.or(CHROME, Chrome::default()).open, None);
}

#[test]
fn the_bars_hide_only_while_playing_and_idle() {
    let p = sample();
    let c = Chrome::default();
    assert!(c.should_hide(&p, 3.0));
    assert!(!c.should_hide(&p, 2.9));
    let paused = Playback {
        paused: true,
        ..p.clone()
    };
    assert!(!c.should_hide(&paused, 10.0));
    let open = Chrome {
        open: Some(Panel::Audio),
        ..Chrome::default()
    };
    assert!(!open.should_hide(&p, 10.0));
}
