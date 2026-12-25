//! Keep the synopsis readable. Wide windows can put billing beside the
//! synopsis, while compact windows stack the file below both.

use crate::model::{AudioTrackText, CatalogText, MediaVersionText};
use rune::{El, TextStyle, col, el, icon, memo, row, spacer, text};

use super::Target;
use super::actions::VERSION_MENU;
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::overlay::menu;

use crate::ui::kit::{Button, brand};
use crate::ui::{font, icons};

pub fn info(
    s: &State,
    t: &Theme,
    target: &Target,
    width: f32,
    m: f32,
    theme_fp: u64,
    catalog_seq: u64,
) -> El {
    let item = target.item;
    let version = (
        theme_fp,
        catalog_seq,
        item.id.as_str(),
        width.to_bits(),
        s.menus.is(VERSION_MENU),
    );
    memo("detail-info", version, || {
        let available = width - 2. * m;
        let lines = s.catalog.billing(item);
        let version = version_card(s, t, target);
        let has_text =
            item.tagline.is_some() || item.overview.is_some() || item.original_title.is_some();
        let mut synopsis = col().key("detail-main").w_full().max_w(856.).gap(space::S2);
        if let Some(tagline) = &item.tagline {
            synopsis = synopsis.child(text(tagline.clone()).font(font::HEAD_M).color(t.fg).wrap());
        }
        if let Some(overview) = &item.overview {
            synopsis = synopsis.child(
                text(overview.clone())
                    .key("detail-overview")
                    .font(font::BODY_L)
                    .color(t.fg_2)
                    .wrap(),
            );
        }
        if let Some(original) = &item.original_title {
            synopsis = synopsis.child(
                text(trf!("detail.original_title", title = original))
                    .font(font::BODY)
                    .color(t.fg_3)
                    .wrap(),
            );
        }
        let credits = (!lines.is_empty()).then(|| {
            brand::billing(
                t,
                lines
                    .into_iter()
                    .map(|line| (line.job, line.names.join(", "))),
                false,
            )
            .key("detail-billing")
            .max_w(760.)
        });
        let large = available >= 1512.;
        let main = if large && has_text && credits.is_some() {
            row()
                .w_full()
                .items_start()
                .gap(space::S7)
                .child(synopsis.grow(1.).shrink().min_w(0.))
                .children(credits.map(|c| c.grow(1.).shrink().min_w(0.)))
        } else {
            col()
                .w_full()
                .max_w(856.)
                .gap(space::S4)
                .children(has_text.then_some(synopsis))
                .children(credits)
        };
        let body = if available >= 952. {
            row()
                .w_full()
                .items_start()
                .gap(space::S7)
                .child(main.shrink().min_w(0.))
                .children(version.map(|c| c.w((available * 0.32).clamp(340., 520.))))
        } else {
            col()
                .w_full()
                .gap(space::S5)
                .child(main)
                .children(version.map(|c| c.w_full().max_w(640.)))
        };
        el().key("detail-info")
            .w_full()
            .px(m)
            .pt(space::S5)
            .child(body)
    })
}

/// Give the icon one line of height even when the value wraps.
pub(super) fn fact(t: &Theme, glyph: &'static rune::Icon, line: String) -> El {
    let style = font::num(TextStyle::new(15., 450.).family(font::TEXT).lh(22.));
    row()
        .w_full()
        .gap(space::S3)
        .items_start()
        .child(
            el().size(18., style.line_height)
                .center()
                .child(icon(glyph, 18.).color(t.fg_3))
                .a11y_hidden(),
        )
        .child(
            text(line)
                .font(style)
                .color(t.fg_2)
                .wrap()
                .shrink()
                .min_w(0.),
        )
}

/// Only show the selector when there is another file to play.
fn version_card(s: &State, t: &Theme, target: &Target) -> Option<El> {
    let playable = s.catalog.playable(target.item)?;
    let version = playable.versions.first()?;
    let mut head = row().w_full().items_center().child(
        text(tr("detail.media"))
            .key("detail-version-title")
            .font(font::HEAD_M)
            .color(t.fg)
            .role("heading"),
    );
    if playable.versions.len() > 1 {
        let open = s.menus.is(VERSION_MENU);
        let change = menu::trigger(
            Button::new(tr("detail.change_version"))
                .sm()
                .trailing(if open {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                })
                .build(t),
            VERSION_MENU,
            open,
        )
        .key("detail-version-change")
        .on_press(super::actions::open_versions);
        head = head.child(spacer()).child(change);
    }
    let mut body = col()
        .w_full()
        .py(space::S4)
        .gap(space::S2)
        .child(head.mb(space::S1))
        .child(fact(t, &icons::FILM, version.label()).key("detail-version-video"));
    if let Some(audio) = version.default_audio() {
        body = body.child(fact(t, &icons::AUDIO, audio.label()));
    }
    if let Some(subs) = version.subtitles_line() {
        body = body.child(fact(t, &icons::SUBTITLES, subs));
    }
    Some(body.key("detail-version"))
}
