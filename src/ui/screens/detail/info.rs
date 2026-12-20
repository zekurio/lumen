//! Under the hero, `.sc-cols`: the synopsis and the billing block on the left, the card about
//! the file on the right. On a narrow window the card drops under the credits.

use rune::{El, TextStyle, col, el, icon, row, text};

use super::Target;
use super::actions::VERSION_MENU;
use crate::app::State;
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::kit::overlay::menu;
use crate::ui::kit::tile::card;
use crate::ui::kit::{Button, brand};
use crate::ui::{font, icons};

/// The main column's width on a wide window, `.sc-main`.
const MAIN_W: f32 = 760.0;
/// The gap between the columns.
const COLS_GAP: f32 = 56.0;
/// The narrowest the version card gets beside the main column before it drops under it.
const CARD_MIN_W: f32 = 300.0;
/// The widest the version card gets when it sits under the main column.
const CARD_MAX_W: f32 = 520.0;
/// The synopsis keeps to about 68 characters a line.
const OVERVIEW_MAX_W: f32 = 660.0;
/// The billing block's measure.
const BILLING_MAX_W: f32 = 640.0;

pub fn info(s: &State, t: &Theme, target: &Target, width: f32, m: f32) -> El {
    let content = width - 2.0 * m;
    let side_by_side = content >= MAIN_W + COLS_GAP + CARD_MIN_W;
    let main = main_column(s, t, target);
    let card = version_card(s, t, target);

    let body = if side_by_side {
        row()
            .w_full()
            .items_start()
            .gap(COLS_GAP)
            .child(main.w(MAIN_W))
            .children(card.map(|c| c.grow(1.0).min_w(0.0).max_w(CARD_MAX_W)))
    } else {
        let narrow = width < size::COMPACT_BELOW;
        col()
            .w_full()
            .gap(if narrow { space::S5 } else { 28.0 })
            .child(main.w_full())
            .children(card.map(|c| c.w_full().max_w(CARD_MAX_W)))
    };
    el().key("detail-info")
        .w_full()
        .px(m)
        .pt(space::S5)
        .child(body)
}

/// The synopsis, the billing block and the studio line.
fn main_column(s: &State, t: &Theme, target: &Target) -> El {
    let item = target.item;
    let mut main = col().key("detail-main");
    if let Some(overview) = &item.overview {
        main = main.child(
            text(overview.clone())
                .key("detail-overview")
                .font(font::BODY_L)
                .color(t.fg_2)
                .max_w(OVERVIEW_MAX_W)
                .wrap(),
        );
    }
    let lines = s.catalog.billing(item);
    if !lines.is_empty() || item.studio_line().is_some() {
        let credits: Vec<(&str, &str)> = lines
            .iter()
            .flat_map(|l| l.names.iter().map(move |n| (l.job, *n)))
            .collect();
        let mut block = col()
            .key("detail-billing")
            .max_w(BILLING_MAX_W)
            .mt(if item.overview.is_some() { 20.0 } else { 0.0 });
        if !credits.is_empty() {
            block = block.child(brand::billing(t, &credits, false));
        }
        if let Some(studio) = item.studio_line() {
            let style = TextStyle::new(13.0, 400.0)
                .family(font::DISPLAY)
                .lh(13.0 * 1.12)
                .tracking(13.0 * 0.06)
                .features("'case' 1");
            block = block.child(
                text(studio.to_uppercase())
                    .key("detail-studio")
                    .font(style)
                    .color(t.fg_3)
                    .label(studio)
                    .mt(6.0)
                    .wrap(),
            );
        }
        main = main.child(block);
    }
    main
}

/// One line of the version card: an icon and its text.
fn fact(t: &Theme, glyph: &'static rune::Icon, line: String, ok: bool) -> El {
    let style = TextStyle::new(14.0, 400.0)
        .family(font::TEXT)
        .lh(14.0 * 1.3);
    row()
        .gap(10.0)
        .items_center()
        .child(
            icon(glyph, 16.0)
                .color(if ok { t.ok } else { t.fg_3 })
                .a11y_hidden(),
        )
        .child(
            text(line)
                .font(font::num(style))
                .color(if ok { t.fg } else { t.fg_2 })
                .wrap()
                .shrink()
                .min_w(0.0),
        )
}

/// The card about the file, `.sc-version`: video, sound, subtitles, how it plays, and the
/// button to pick another version. `None` when there is nothing to play.
fn version_card(s: &State, t: &Theme, target: &Target) -> Option<El> {
    let playable = s.catalog.playable(target.item)?;
    let version = playable.versions.first()?;
    let mut list = col()
        .gap(9.0)
        .child(fact(t, &icons::FILM, version.video_label(), false));
    if let Some(audio) = version.default_audio() {
        list = list.child(fact(t, &icons::AUDIO, audio.label(), false));
    }
    if let Some(subs) = version.subtitles_line() {
        list = list.child(fact(t, &icons::SUBTITLES, subs, false));
    }
    // How it plays is the server's decision, made when playback starts. Without one there is
    // nothing to promise.
    list = list.child(fact(
        t,
        &icons::INFO,
        "The server picks how it plays when you press Play".to_owned(),
        false,
    ));

    let open = s.menus.is(VERSION_MENU);
    let change = menu::trigger(
        Button::new("Change version")
            .quiet()
            .sm()
            .trailing(&icons::CHEVRON_DOWN)
            .build(t),
        VERSION_MENU,
        open,
    )
    .key("detail-version-change")
    .ml(-space::S3)
    .mt(10.0)
    .on_press(super::actions::open_versions);

    let body = col()
        .padding(space::S4)
        .pb(space::S3)
        .child(
            text("Your version")
                .font(font::HEAD_S)
                .color(t.fg)
                .role("heading")
                .mb(space::S3),
        )
        .child(list)
        .child(row().child(change));
    Some(card(t, body).key("detail-version"))
}
