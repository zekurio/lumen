//! What the cluster's lists hold: tracks, speeds, chapters and the folded cluster. Each is a
//! plain column of rows that a menu surface can hold. The rows follow `.k-menu .item` and take
//! the theme's colours, because they sit on the menu, not on the picture.

use rune::{El, Icon, Tx, col, el, icon, row, text};

use super::controls::speed_label;
use super::{Action, Chrome, OnAction, Panel, Playback, format_time};

use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::{font, icons, kit};

/// The speeds the speed list offers.
pub const SPEEDS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

const ROW_H: f32 = 30.0;
const LEAD: f32 = 16.0;

/// One row. `lead` is a check, an icon or a blank of the same width.
fn item(t: &Theme, lead: Option<&'static Icon>, label: &str, end: &str, on_row: bool) -> El {
    let ink = if on_row { t.accent_text } else { t.fg };
    let lead = match lead {
        Some(i) => icon(i, LEAD)
            .color(if on_row { t.accent_text } else { t.fg_3 })
            .a11y_hidden(),
        None => el().size(LEAD, LEAD).a11y_hidden(),
    };
    let mut el = row()
        .h(ROW_H)
        .px(10.0)
        .gap(10.0)
        .items_center()
        .radius(radius::R2)
        .hover_fill(t.line_2)
        .press_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .focusable(true)
        .label(label)
        .child(lead)
        .child(
            text(label.to_owned())
                .font(rune::TextStyle {
                    line_height: 14.0,
                    ..font::BODY
                })
                .color(ink)
                .grow(1.0)
                .a11y_hidden(),
        );
    if !end.is_empty() {
        el = el.child(
            text(end.to_owned())
                .font(font::num(rune::TextStyle {
                    size: 12.0,
                    line_height: 12.0,
                    ..font::BODY
                }))
                .color(t.fg_3)
                .a11y_hidden(),
        );
    }
    kit::focus_ring(el, t).focus_ring_radius(radius::R2)
}

/// A radio row: the check on the current one.
fn choice<S: 'static>(
    t: &Theme,
    label: &str,
    end: &str,
    on_row: bool,
    on: &OnAction<S>,
    action: Action,
) -> El {
    let on = on.clone();
    item(t, on_row.then_some(&icons::CHECK), label, end, on_row)
        .role("menuitemradio")
        .checked(on_row)
        .on_press(move |s: &mut S, tx: &mut Tx| on(s, action, tx))
}

/// A plain row that does something.
fn command<S: 'static>(
    t: &Theme,
    glyph: &'static Icon,
    label: &str,
    end: &str,
    on: &OnAction<S>,
    action: Action,
) -> El {
    let on = on.clone();
    item(t, Some(glyph), label, end, false)
        .role("menuitem")
        .on_press(move |s: &mut S, tx: &mut Tx| on(s, action, tx))
}

fn heading(t: &Theme, title: &str) -> El {
    text(title.to_owned())
        .font(rune::TextStyle {
            size: 12.0,
            weight: 500.0,
            line_height: 12.0,
            ..font::BODY
        })
        .color(t.fg_3)
        .pt(6.0)
        .pb(4.0)
        .px(10.0)
        .a11y_hidden()
}

fn separator(t: &Theme) -> El {
    el().h(1.0).mx(6.0).my(4.0).fill(t.line).a11y_hidden()
}

fn list(title: &str) -> El {
    col().role("group").label(title)
}

/// A track list: a heading, then each track with the current one checked. `pick` turns a
/// choice into the action to report. With `subtitles`, an "Off" row comes first, which `pick`
/// gets as `None`, and search and settings close the list.
pub fn track_list<S: 'static>(
    t: &Theme,
    title: &str,
    tracks: &[super::Track],
    current: Option<usize>,
    subtitles: Option<bool>,
    pick: fn(Option<usize>) -> Action,
    on: &OnAction<S>,
) -> El {
    let mut el = list(title).child(heading(t, title));
    if subtitles.is_some() {
        el = el.child(
            choice(t, tr("common.off"), "", current.is_none(), on, pick(None)).key("track-off"),
        );
    }
    for (i, track) in tracks.iter().enumerate() {
        if track.unavailable {
            el = el.child(
                item(t, None, &track.label, tr("common.unavailable"), false)
                    .key(format!("track-{i}"))
                    .role("menuitem")
                    .label(trf!("player.track_unavailable", track = track.label))
                    .disabled(true)
                    .opacity(0.6),
            );
            continue;
        }
        el = el.child(
            choice(
                t,
                &track.label,
                &track.detail,
                current == Some(i),
                on,
                pick(Some(i)),
            )
            .key(format!("track-{i}")),
        );
    }
    if let Some(search) = subtitles {
        el = el.child(separator(t));
        if search {
            el = el.child(
                command(
                    t,
                    &icons::SEARCH,
                    tr("player.search_subtitles"),
                    "",
                    on,
                    Action::SubtitleSearch,
                )
                .key("find-subtitles"),
            );
        }
        el = el.child(command(
            t,
            &icons::SLIDERS,
            tr("player.subtitle_settings"),
            "",
            on,
            Action::SubtitleSettings,
        ));
    }
    el
}

/// The subtitle list for a playback.
pub(super) fn subtitle_list<S: 'static>(t: &Theme, p: &Playback, on: &OnAction<S>) -> El {
    track_list(
        t,
        tr("common.subtitles"),
        &p.subtitles,
        p.subtitle,
        Some(p.plan.as_ref().is_none_or(|p| p.subtitle_search)),
        Action::PickSubtitle,
        on,
    )
}

/// The audio list for a playback.
pub(super) fn audio_list<S: 'static>(t: &Theme, p: &Playback, on: &OnAction<S>) -> El {
    track_list(
        t,
        tr("common.audio"),
        &p.audio,
        Some(p.audio_track),
        None,
        |i| Action::PickAudio(i.unwrap_or(0)),
        on,
    )
}

/// The speeds, the current one checked.
pub fn speed_list<S: 'static>(t: &Theme, speed: f32, on: &OnAction<S>) -> El {
    let mut el = list(tr("player.speed")).child(heading(t, tr("player.speed")));
    for s in SPEEDS {
        let end = if s == 1.0 {
            tr("player.speed_normal")
        } else {
            ""
        };
        el = el.child(
            choice(
                t,
                &speed_label(s),
                end,
                (speed - s).abs() < 0.01,
                on,
                Action::SetSpeed(s),
            )
            .key(format!("speed-{s}")),
        );
    }
    el
}

/// The chapters with their start times, the one playing checked.
pub fn chapter_list<S: 'static>(t: &Theme, p: &Playback, c: &Chrome, on: &OnAction<S>) -> El {
    let now = p.chapter_at(c.shown(p));
    let mut el = list(tr("player.chapters")).child(heading(t, tr("player.chapters")));
    for (i, ch) in p.chapters.iter().enumerate() {
        el = el.child(
            choice(
                t,
                &ch.title,
                &format_time(ch.start),
                now == Some(i),
                on,
                Action::PickChapter(i),
            )
            .key(format!("chapter-{i}")),
        );
    }
    el
}

/// The folded cluster on a narrow window: one row per control, with its current value.
pub fn more_list<S: 'static>(t: &Theme, p: &Playback, on: &OnAction<S>) -> El {
    let sub = p
        .subtitle
        .and_then(|i| p.subtitles.get(i))
        .map_or(tr("common.off").to_owned(), |tr| tr.label.clone());
    let audio = p
        .audio
        .get(p.audio_track)
        .map_or(String::new(), |tr| tr.label.clone());
    let mut el = list(tr("player.more"))
        .child(
            command(
                t,
                &icons::SUBTITLES,
                tr("common.subtitles"),
                &sub,
                on,
                Action::Open(Some(Panel::Subtitles)),
            )
            .key("more-subtitles"),
        )
        .child(
            command(
                t,
                &icons::AUDIO,
                tr("common.audio"),
                &audio,
                on,
                Action::Open(Some(Panel::Audio)),
            )
            .key("more-audio"),
        )
        .child(
            command(
                t,
                &icons::SPEED,
                tr("player.speed"),
                &speed_label(p.speed),
                on,
                Action::Open(Some(Panel::Speed)),
            )
            .key("more-speed"),
        );
    if !p.chapters.is_empty() {
        el = el.child(
            command(
                t,
                &icons::CHAPTERS,
                tr("player.chapters"),
                "",
                on,
                Action::Open(Some(Panel::Chapters)),
            )
            .key("more-chapters"),
        );
    }
    let full = if p.fullscreen {
        tr("player.leave_fullscreen")
    } else {
        tr("common.fullscreen")
    };
    el = el.child(separator(t));
    if p.plan.is_some() {
        el = el.child(
            command(
                t,
                &icons::SETTINGS,
                tr("common.video_quality"),
                "",
                on,
                Action::Open(Some(Panel::Quality)),
            )
            .key("more-quality"),
        );
    } else {
        el = el.child(command(
            t,
            &icons::PIP,
            tr("player.picture_in_picture"),
            "",
            on,
            Action::PictureInPicture,
        ));
    }
    el.child(command(
        t,
        &icons::FULLSCREEN,
        full,
        "",
        on,
        Action::Fullscreen,
    ))
}

/// The list for an open panel.
pub fn panel_content<S: 'static>(
    t: &Theme,
    p: &Playback,
    c: &Chrome,
    panel: Panel,
    on: &OnAction<S>,
) -> El {
    match panel {
        Panel::Subtitles => subtitle_list(t, p, on),
        Panel::Audio => audio_list(t, p, on),
        Panel::Speed => speed_list(t, p.speed, on),
        Panel::Chapters => chapter_list(t, p, c, on),
        Panel::More => more_list(t, p, on),
        Panel::Quality => {
            let mut rows =
                list(tr("common.video_quality")).child(heading(t, tr("common.video_quality")));
            if let Some(plan) = &p.plan {
                rows = rows
                    .child(
                        text(plan.summary.clone())
                            .key("quality-summary")
                            .font(font::STRONG)
                            .color(t.fg)
                            .px(10.)
                            .pb(6.)
                            .wrap(),
                    )
                    .child(separator(t));
                for (i, label) in plan.qualities.iter().enumerate() {
                    rows = rows.child(
                        choice(t, label, "", i == plan.selected, on, Action::PickQuality(i))
                            .key(format!("quality-{i}")),
                    );
                }
            }
            rows
        }
        Panel::SubtitleSize => {
            let mut rows =
                list(tr("common.subtitle_size")).child(heading(t, tr("common.subtitle_size")));
            for scale in [0.75, 1., 1.25, 1.5, 2.] {
                let active = p.plan.as_ref().is_some_and(|p| p.subtitle_scale == scale);
                rows = rows.child(choice(
                    t,
                    &format!("{}%", (scale * 100.) as u32),
                    "",
                    active,
                    on,
                    Action::SetSubtitleScale(scale),
                ));
            }
            rows
        }
    }
}

/// A stand-in menu surface, `.k-menu`, for the gallery and until the overlay package's menu
/// lands: 228 points wide, padded, raised.
pub fn list_panel(t: &Theme, content: El) -> El {
    let el = col()
        .w(228.0)
        .padding(4.0)
        .radius(radius::R3)
        .fill(t.surface_2)
        .border(1.0, t.line_2)
        .role("menu")
        .child(content);
    kit::pop_shadow(el, t)
}
