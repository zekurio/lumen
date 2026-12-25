//! The top bar, the control bar, "Skip intro", and the chrome that composes them over the
//! picture and fades them out.

use rune::{Color, Cursor, El, PointerEvent, Tx, col, el, row, text};

use super::controls::{self, SIDE};
use super::lists::{list_panel, panel_content};
use super::seek::{self, seek_bar};
use super::{Action, Chrome, MarkerKind, NARROW_BELOW, OnAction, Panel, Playback};

use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{motion, radius},
};
use crate::ui::kit::{Badge, Button};
use crate::ui::{font, icons};

/// The top bar's gradient, as tall as the board draws it.
const TOP_H: f32 = 168.0;
/// The control bar's inset from the window's edges.
const INSET: f32 = 16.0;
/// The control bar's padding: top, sides, bottom.
const PAD: (f32, f32, f32) = (10.0, 12.0, 8.0);
/// The seek bar's inset inside the control bar.
const SEEK_INSET: f32 = 4.0;
/// The control bar's height: padding, seek bar, its gap and the row of buttons.
pub const BAR_H: f32 = PAD.0 + seek::HEIGHT + SEEK_INSET + controls::SIDE_LG + PAD.2;
const LIST_W: f32 = 228.0;
/// Sets the back arrow level with the title.
const BACK_DROP: f32 = 2.0;
/// The least room a list gets above the bar.
const ROW_MIN: f32 = 120.0;
/// How far below the window's top edge an open list may reach.
const LIST_TOP: f32 = 56.0;

fn press<S: 'static>(el: El, on: &OnAction<S>, action: Action) -> El {
    let on = on.clone();
    el.on_press(move |s: &mut S, tx: &mut Tx| on(s, action, tx))
}

/// Where the top bar's content starts, clear of the window's own buttons.
fn top_corner(insets: rune::ChromeInsets) -> (f32, f32) {
    let left = if insets.leading > 0.0 {
        20.0_f32.max(insets.leading + 12.0)
    } else {
        20.0
    };
    (left, 16.0 + insets.top)
}

fn back<S: 'static>(t: &Theme, on: &OnAction<S>) -> El {
    press(
        controls::sized(t, &icons::ARROW_LEFT, tr("common.back"), 40.0, 24.0, false),
        on,
        Action::Back,
    )
    .key("back")
}

/// The top bar's back arrow without the bar, in the same place. For a video that is still
/// opening.
pub fn back_alone<S: 'static>(t: &Theme, insets: rune::ChromeInsets, on: &OnAction<S>) -> El {
    let (left, top) = top_corner(insets);
    back(t, on).absolute(left, top + BACK_DROP)
}

/// The bar over the top of the picture: back, the title over the episode line, then the
/// technical badges. `w` is the window's width.
pub fn top_bar<S: 'static>(t: &Theme, p: &Playback, w: f32, on: &OnAction<S>) -> El {
    top_bar_with_insets(t, p, w, rune::ChromeInsets::default(), on)
}

/// [`top_bar`] with window chrome insets for native controls (macOS traffic lights) and the
/// revealed macOS full-screen menu bar.
pub fn top_bar_with_insets<S: 'static>(
    t: &Theme,
    p: &Playback,
    w: f32,
    insets: rune::ChromeInsets,
    on: &OnAction<S>,
) -> El {
    let narrow = w < NARROW_BELOW;
    let (pad_left, pad_top) = top_corner(insets);
    let pad_right = if insets.trailing > 0.0 {
        20.0_f32.max(insets.trailing + 12.0)
    } else {
        20.0
    };
    let back = back(t, on).mt(BACK_DROP);
    let mut title = col()
        .h(44.0)
        .justify_center()
        .gap(3.0)
        .shrink()
        .min_w(0.0)
        .child(
            text(p.title.clone())
                .font(if narrow { font::HEAD_S } else { font::HEAD_M })
                .color(t.on_ink),
        );
    if !p.episode.is_empty() {
        title = title.child(
            text(p.episode.clone())
                .font(rune::TextStyle {
                    line_height: 14.0 * 1.2,
                    ..font::BODY
                })
                .color(t.on_ink_2),
        );
    }
    let mut end = row().gap(6.0).items_center().mt(4.0);
    if !narrow {
        for b in &p.badges {
            end = end.child(Badge::new(b).on_art(true).build(t));
        }
    }
    let shade = |a: f32| crate::theme::VIDEO_BLACK.alpha(a);
    row()
        .key("top-bar")
        .size(w, TOP_H + insets.top)
        .items_start()
        .gap(12.0)
        .pl(pad_left)
        .pr(pad_right)
        .pt(pad_top)
        .pb(16.0)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, shade(0.85)),
                (0.38, shade(0.42)),
                (0.70, shade(0.12)),
                (1.0, shade(0.0)),
            ],
        )
        .children([back, title, el().grow(1.0), end])
}

/// The frosted control bar: the seek bar over transport, times, volume and the cluster. `w`
/// is the bar's own width. Below [`NARROW_BELOW`] the end time goes and the cluster folds into
/// one "more" button.
pub fn bottom_bar<S: 'static>(
    t: &Theme,
    p: &Playback,
    c: &Chrome,
    w: f32,
    narrow: bool,
    on: &OnAction<S>,
) -> El {
    let seek_w = w - 2.0 * PAD.1 - 2.0 * SEEK_INSET;
    let right = if narrow {
        controls::more_button(t, c, on)
    } else {
        controls::cluster(t, p, c, on)
    };
    let buttons = row()
        .items_center()
        .gap(2.0)
        .child(controls::transport(t, p, on))
        .child(
            controls::time_labels(t, p, c, !narrow, on)
                .ml(if narrow { 4.0 } else { 8.0 })
                .shrink(),
        )
        .child(el().grow(1.0))
        .child(controls::volume(t, p, c, on).mr(8.0))
        .child(right);
    col()
        .key("control-bar")
        .w(w)
        .h(BAR_H)
        .pt(PAD.0)
        .px(PAD.1)
        .pb(PAD.2)
        .radius(radius::R4)
        .fill(t.scrim)
        .backdrop_blur(20.0)
        .border(1.0, Color::WHITE.alpha(0.07))
        .child(
            el().mx(SEEK_INSET)
                .mb(SEEK_INSET)
                .child(seek_bar(t, p, c, seek_w, on)),
        )
        .child(buttons)
}

/// "Skip intro" or "Skip credits", while the playhead is inside that marker. `None` outside.
pub fn skip_intro<S: 'static>(t: &Theme, p: &Playback, c: &Chrome, on: &OnAction<S>) -> Option<El> {
    let at = c.shown(p);
    let (kind, label) = [
        (MarkerKind::Intro, tr("player.skip_intro")),
        (MarkerKind::Credits, tr("player.skip_credits")),
    ]
    .into_iter()
    .find(|(kind, _)| p.marker_at(*kind, at).is_some())?;
    Some(
        press(
            Button::new(label)
                .on_art(true)
                .trailing(&icons::SKIP_FORWARD)
                .build(t),
            on,
            Action::SkipMarker(kind),
        )
        .key("skip"),
    )
}

/// Where the centre of an open list's button is, from the control bar's right edge. The
/// cluster is laid out right to left: fullscreen, quality or PiP, chapters, speed, audio,
/// subtitles.
fn button_from_right(p: &Playback, panel: Panel) -> f32 {
    let step = SIDE + 2.0;
    let chapters = if p.chapters.is_empty() { 0.0 } else { 1.0 };
    let index = match panel {
        Panel::More => 0.0,
        Panel::Quality => 1.0,
        Panel::Chapters => 2.0,
        Panel::Speed => 2.0 + chapters,
        Panel::Audio => 3.0 + chapters,
        Panel::Subtitles | Panel::SubtitleSize => 4.0 + chapters,
    };
    index * step + SIDE / 2.0
}

/// Everything over the picture, `w` by `h`: the top bar, the control bar, the open list and
/// "Skip intro". With `c.visible` false the bars fade out over [`motion::SETTLE`], stop taking
/// the pointer, and the pointer hides. Moving the pointer reports [`Action::Activity`].
///
/// The app fades the bars by setting `c.visible`: false once [`Chrome::should_hide`] holds,
/// true on [`Action::Activity`] and on any key.
pub fn chrome<S: 'static>(
    t: &Theme,
    p: &Playback,
    c: &Chrome,
    w: f32,
    h: f32,
    on: &OnAction<S>,
) -> El {
    chrome_with_insets(t, p, c, w, h, rune::ChromeInsets::default(), on)
}

/// [`chrome`] with window chrome insets for native controls and the macOS full-screen menu bar.
pub fn chrome_with_insets<S: 'static>(
    t: &Theme,
    p: &Playback,
    c: &Chrome,
    w: f32,
    h: f32,
    insets: rune::ChromeInsets,
    on: &OnAction<S>,
) -> El {
    let narrow = w < NARROW_BELOW;
    let bar_w = w - 2.0 * INSET;
    let bar_y = h - INSET - BAR_H;
    let alpha = if c.visible { 1.0 } else { 0.0 };
    let fade = |el: El| {
        let el = el.opacity(alpha).opacity_motion(motion::SETTLE);
        if c.visible { el } else { el.inert() }
    };
    let activity = on.clone();
    let keys = on.clone();
    let mut root = el()
        .key("chrome")
        .size(w, h)
        .on_pointer_move_local(move |s: &mut S, _: PointerEvent, tx: &mut Tx| {
            activity(s, Action::Activity, tx)
        })
        .on_key(move |s: &mut S, _: &rune::KeyEvent, tx: &mut Tx| {
            keys(s, Action::Activity, tx);
            false
        })
        .child(fade(
            top_bar_with_insets(t, p, w, insets, on).absolute(0.0, 0.0),
        ))
        .child(fade(
            bottom_bar(t, p, c, bar_w, narrow, on).absolute(INSET, bar_y),
        ));
    if !c.visible {
        root = root.cursor(Cursor::Hidden);
    }
    if let Some(skip) = skip_intro(t, p, c, on) {
        // Above the bar on the right, clear of any open list, which opens further left.
        root = root.child(
            row()
                .w(w)
                .justify_end()
                .pr(INSET)
                .absolute(0.0, bar_y - 32.0 - 24.0)
                .child(skip),
        );
    }
    if let Some(panel) = c.open.filter(|_| c.visible) {
        // On a narrow window every list opens from the folded "more" button.
        let from = if narrow { Panel::More } else { panel };
        let center = INSET + bar_w - PAD.1 - button_from_right(p, from);
        let x = (center - LIST_W / 2.0).clamp(INSET, (w - INSET - LIST_W).max(INSET));
        // A short window scrolls a long list instead of pushing it off the top. The first row
        // of the top bar stays clear, so Back and the window buttons can still be pressed.
        let room = (bar_y - 2.0 * INSET - (LIST_TOP + insets.top)).max(ROW_MIN);
        let content = col()
            .max_h(room - 10.0)
            .min_h(0.0)
            .scroll(rune::ScrollSpec::default())
            .child(panel_content(t, p, c, panel, on));
        let list = list_panel(t, content)
            .max_h(room)
            .key("player-list")
            .focus_group()
            .focus_group_axis(rune::FocusGroupAxis::Vertical)
            .transition_motion(motion::SETTLE, motion::SNAP);
        // Bottom edge 16 points above the bar; the column grows upwards from there.
        root = root.child(
            col()
                .w(LIST_W)
                .h(bar_y - INSET)
                .justify_end()
                .absolute(x, 0.0)
                .pb(INSET)
                .child(list),
        );
    }
    root
}
