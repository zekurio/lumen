//! The `kit-player` gallery: the whole chrome over a picture, then each part alone.

use rune::{Cx, El, col, el, row};

use super::{
    Action, Chapter, Chrome, Marker, MarkerKind, OnAction, Panel, Playback, Track, bars, chrome,
    controls, lists, on_action, seek_bar,
};
use crate::app::State;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::picture::Picture;
use crate::ui::{kit, screens};

pub(super) const PLAYBACK: &str = "player.playback";
pub(super) const CHROME: &str = "player.chrome";
pub(super) const LOG: &str = "player.log";

/// Tidewater S2 E7, as the board shows it.
pub(super) fn sample() -> Playback {
    let ch = |start: f64, title: &str| Chapter {
        start,
        title: title.to_owned(),
    };
    let duration = 47.0 * 60.0 + 56.0;
    Playback {
        skip_back: 10,
        skip_forward: 10,
        title: "Tidewater".into(),
        episode: "S2 E7, The Breakwater".into(),
        position: 29.0 * 60.0 + 44.0,
        duration,
        buffered: duration * 0.71,
        paused: false,
        volume: 0.7,
        muted: false,
        speed: 1.0,
        chapters: vec![
            ch(0.0, "Cold open"),
            ch(duration * 0.06, "Titles"),
            ch(duration * 0.21, "The causeway"),
            ch(duration * 0.37, "Harbour board"),
            ch(duration * 0.52, "Storm warning"),
            ch(duration * 0.74, "The breakwater"),
            ch(duration * 0.93, "Credits"),
        ],
        markers: vec![
            Marker {
                kind: MarkerKind::Intro,
                start: duration * 0.016,
                end: duration * 0.058,
            },
            Marker {
                kind: MarkerKind::Credits,
                start: duration * 0.93,
                end: duration,
            },
        ],
        subtitles: vec![
            Track::new("English", "SRT"),
            Track::new("English SDH", "PGS"),
            Track::new("Deutsch", "SRT"),
            Track::new("Deutsch (forced)", "SRT"),
        ],
        subtitle: Some(0),
        audio: vec![
            Track::new("English", "5.1"),
            Track::new("English, commentary", "2.0"),
            Track::new("Deutsch", "5.1"),
        ],
        audio_track: 0,
        plan: Some(super::Plan {
            summary: "Direct play".into(),
            qualities: vec![
                "Auto".into(),
                "Original".into(),
                "1080p".into(),
                "720p".into(),
            ],
            selected: 0,
            subtitle_scale: 1.,
            subtitle_search: true,
        }),
        badges: vec!["4K".into(), "HDR10".into()],
        has_previous: true,
        has_next: true,
        fullscreen: false,
        clock: Some(21.0 * 3600.0 + 32.0 * 60.0 + 4.0),
        preview: Some(Picture::still("Tidewater harbour").scene(0)),
    }
}

pub(super) fn setup(s: &mut State) {
    s.scratch.set(PLAYBACK, sample());
    s.scratch.set(CHROME, Chrome::default());
    s.scratch.set(LOG, Vec::<Action>::new());
}

/// The demo's handler: the controls and the sample playback follow every action, and the log
/// keeps them in order for the tests.
pub(super) fn demo_on() -> OnAction<State> {
    on_action(|s: &mut State, a: Action, _| {
        if let Some(c) = s.scratch.get_mut::<Chrome>(CHROME) {
            c.apply(&a);
        }
        if let Some(p) = s.scratch.get_mut::<Playback>(PLAYBACK) {
            p.apply(&a);
        }
        if let Some(log) = s.scratch.get_mut::<Vec<Action>>(LOG) {
            log.push(a);
        }
    })
}

fn noop() -> OnAction<State> {
    on_action(|_, _, _| {})
}

/// A picture with the chrome over it.
fn stage(t: &Theme, p: &Playback, c: &Chrome, w: f32, h: f32, on: &OnAction<State>) -> El {
    el().size(w, h)
        .radius(radius::R2)
        .clip_rounded(radius::R2)
        .fill(t.ink)
        .child(
            Picture::still("The Breakwater")
                .scene(3)
                .el(t, w, h)
                .absolute(0.0, 0.0),
        )
        .child(chrome(t, p, c, w, h, on).absolute(0.0, 0.0))
}

/// A dark panel for one part on its own.
fn on_ink(t: &Theme, body: El) -> El {
    row()
        .padding(space::S4)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .fill(t.ink)
        .child(body)
}

fn caption(t: &Theme, label: &str, body: El) -> El {
    col()
        .gap(space::S2)
        .child(
            rune::text(label.to_owned())
                .font(crate::ui::font::CAPTION)
                .color(t.fg_3),
        )
        .child(body)
}

pub(super) fn gallery(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let p = s.scratch.or(PLAYBACK, sample());
    let c = s.scratch.or(CHROME, Chrome::default());
    let on = demo_on();
    let none = noop();
    let avail = (cx.window_width() - 2.0 * space::S6).max(320.0);
    let w = avail.min(1280.0);
    let h = (w * 9.0 / 16.0).round();

    let main = kit::specimen(
        t,
        "Player, playing, controls showing",
        stage(t, &p, &c, w, h, &on).key("player-demo"),
    );

    let base = sample();
    let rest = Chrome::default();
    let narrow_w = avail.min(640.0);
    let narrow_open = Chrome {
        open: Some(Panel::More),
        ..Chrome::default()
    };
    let narrow = kit::specimen(
        t,
        "Narrow window, 640 × 360, cluster folded",
        kit::samples([
            stage(
                t,
                &base,
                &rest,
                narrow_w,
                (narrow_w * 9.0 / 16.0).round(),
                &none,
            ),
            stage(
                t,
                &base,
                &narrow_open,
                narrow_w,
                (narrow_w * 9.0 / 16.0).round(),
                &none,
            ),
        ]),
    );

    let subtitles_open = Chrome {
        open: Some(Panel::Subtitles),
        ..Chrome::default()
    };
    let hidden = Chrome {
        visible: false,
        ..Chrome::default()
    };
    let small_w = ((avail - space::S3) / 2.0).min(620.0);
    let small_h = (small_w * 9.0 / 16.0).round();
    let states = kit::specimen(
        t,
        "Subtitles open, and the chrome faded out",
        kit::samples([
            stage(t, &base, &subtitles_open, small_w, small_h, &none),
            stage(t, &base, &hidden, small_w, small_h, &none),
        ]),
    );

    // The seek bar on its own: at rest, hovered with the bubble, and dragging.
    let seek_w = (avail - 2.0 * space::S4).min(720.0);
    let hover_at = base.duration * 0.24;
    let seek = |c: &Chrome, p: &Playback, top: f32| {
        el().pt(top)
            .child(on_ink(t, seek_bar(t, p, c, seek_w, &none)).w(seek_w + 2.0 * space::S4))
    };
    let no_still = Playback {
        preview: None,
        ..base.clone()
    };
    let seeks = kit::specimen(
        t,
        "Seek bar",
        col().gap(space::S4).children([
            caption(t, "At rest", seek(&rest, &base, 0.0)),
            caption(
                t,
                "Hovered, with the still and the chapter",
                seek(
                    &Chrome {
                        hover: Some(hover_at),
                        ..Chrome::default()
                    },
                    &base,
                    170.0,
                ),
            ),
            caption(
                t,
                "Hovered, no sprite sheet",
                seek(
                    &Chrome {
                        hover: Some(base.duration * 0.5),
                        ..Chrome::default()
                    },
                    &no_still,
                    60.0,
                ),
            ),
            caption(
                t,
                "Dragging",
                seek(
                    &Chrome {
                        scrub: Some(base.duration * 0.83),
                        ..Chrome::default()
                    },
                    &no_still,
                    60.0,
                ),
            ),
        ]),
    );

    let paused = Playback {
        paused: true,
        ..base.clone()
    };
    let film = Playback {
        has_previous: false,
        has_next: false,
        ..base.clone()
    };
    let transport = kit::specimen(
        t,
        "Transport",
        kit::samples([
            caption(
                t,
                "Playing",
                on_ink(t, controls::transport(t, &base, &none)),
            ),
            caption(
                t,
                "Paused",
                on_ink(t, controls::transport(t, &paused, &none)),
            ),
            caption(t, "A film", on_ink(t, controls::transport(t, &film, &none))),
        ]),
    );

    let remaining = Chrome {
        remaining: true,
        ..Chrome::default()
    };
    let no_clock = Playback {
        clock: None,
        ..base.clone()
    };
    let long = Playback {
        duration: 2.0 * 3600.0 + 14.0 * 60.0 + 3.0,
        position: 3600.0 + 2.0 * 60.0 + 45.0,
        ..base.clone()
    };
    let times = kit::specimen(
        t,
        "Times",
        kit::samples([
            caption(
                t,
                "Total",
                on_ink(t, controls::time_labels(t, &base, &rest, true, &none)),
            ),
            caption(
                t,
                "Remaining",
                on_ink(t, controls::time_labels(t, &base, &remaining, true, &none)),
            ),
            caption(
                t,
                "Over an hour",
                on_ink(t, controls::time_labels(t, &long, &rest, false, &none)),
            ),
            caption(
                t,
                "No clock",
                on_ink(t, controls::time_labels(t, &no_clock, &rest, true, &none)),
            ),
        ]),
    );

    let open = Chrome {
        volume_hover: true,
        ..Chrome::default()
    };
    let level = |v: f32, muted: bool| Playback {
        volume: v,
        muted,
        ..base.clone()
    };
    let volumes = kit::specimen(
        t,
        "Volume",
        kit::samples([
            caption(
                t,
                "At rest",
                on_ink(t, controls::volume(t, &base, &rest, &none)),
            ),
            caption(
                t,
                "Muted",
                on_ink(t, controls::volume(t, &level(0.7, true), &open, &none)),
            ),
            caption(
                t,
                "Nothing",
                on_ink(t, controls::volume(t, &level(0.0, false), &open, &none)),
            ),
            caption(
                t,
                "Low",
                on_ink(t, controls::volume(t, &level(0.25, false), &open, &none)),
            ),
            caption(
                t,
                "High",
                on_ink(t, controls::volume(t, &level(0.9, false), &open, &none)),
            ),
        ]),
    );

    let cluster = kit::specimen(
        t,
        "Right-hand cluster",
        kit::samples([
            caption(
                t,
                "At rest",
                on_ink(t, controls::cluster(t, &base, &rest, &none)),
            ),
            caption(
                t,
                "Subtitles open",
                on_ink(t, controls::cluster(t, &base, &subtitles_open, &none)),
            ),
            caption(
                t,
                "Folded",
                on_ink(t, controls::more_button(t, &narrow_open, &none)),
            ),
        ]),
    );

    let at_chapter = Chrome::default();
    let lists = kit::specimen(
        t,
        "Lists",
        row().gap(space::S4).flex_wrap().items_start().children([
            lists::list_panel(
                t,
                lists::panel_content(t, &base, &at_chapter, Panel::Subtitles, &none),
            ),
            lists::list_panel(
                t,
                lists::panel_content(t, &base, &at_chapter, Panel::Audio, &none),
            ),
            lists::list_panel(
                t,
                lists::panel_content(t, &base, &at_chapter, Panel::Speed, &none),
            ),
            lists::list_panel(
                t,
                lists::panel_content(t, &base, &at_chapter, Panel::Chapters, &none),
            ),
            lists::list_panel(
                t,
                lists::panel_content(t, &base, &at_chapter, Panel::More, &none),
            ),
        ]),
    );

    let in_intro = Playback {
        position: base.duration * 0.03,
        ..base.clone()
    };
    let bars = kit::specimen(
        t,
        "Top bar and skip intro",
        col().gap(space::S3).children([
            el().w(w)
                .radius(radius::R2)
                .clip_rounded(radius::R2)
                .child(
                    Picture::still("The Breakwater")
                        .scene(3)
                        .el(t, w, 168.0)
                        .absolute(0.0, 0.0),
                )
                .child(bars::top_bar(t, &base, w, &none)),
            on_ink(
                t,
                bars::skip_intro(t, &in_intro, &rest, &none).unwrap_or_else(el),
            ),
        ]),
    );

    screens::gallery::page(
        t,
        kit::gallery_page(
            t,
            "Player controls",
            [
                main, narrow, states, seeks, transport, times, volumes, cluster, lists, bars,
            ],
        ),
    )
}
