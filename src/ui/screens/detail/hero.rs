//! The hero, `.sc-hero`: the backdrop under its scrim, the title in the display face, the facts
//! line with the star score, the technical badges and the actions.

use crate::model::{CatalogText, ItemText};
use rune::{El, TextStyle, Tx, col, el, icon, memo, row, text};

use super::Target;
use super::actions;
use crate::app::State;
use crate::i18n::{decimal, tr, trf};
use crate::model::Kind;
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::kit::Badge;
use crate::ui::shell;
use crate::ui::{art, font, icons, kit};

/// The hero's height on a window of ordinary height, as the board draws it.
const HERO_H: f32 = 380.0;
/// The hero's height on a short window, as the board's smallest window draws Home's.
const HERO_H_SHORT: f32 = 320.0;
/// The copy sits this far above the hero's bottom edge.
const COPY_BOTTOM: f32 = 28.0;
/// The backdrop reaches this far below the hero's top, so its horizon falls behind the copy.
const BACKDROP_H: f32 = 660.0;
/// The widest a title runs before it steps down, so it never crosses the whole backdrop.
const TITLE_MAX_W: f32 = 1040.0;

/// The display sizes a title steps through, largest first.
const TITLE_STEPS: [TextStyle; 4] = [
    font::DISPLAY_XL,
    font::DISPLAY_L,
    font::DISPLAY_M,
    font::DISPLAY_S,
];

/// The size a title takes and how many lines it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleFit {
    pub style: TextStyle,
    pub lines: u32,
}

/// The title's size for a window `width` wide with `room` points across. A wide window starts
/// at the largest size, a narrow one a step or two down. A title that does not fit steps down,
/// and one that fits no size on one line takes two lines at the largest size that fits in two.
/// It never truncates.
pub fn title_fit(title: &str, width: f32, room: f32) -> TitleFit {
    let first = if width >= size::WIDE_FROM {
        0
    } else if width >= size::COMPACT_BELOW {
        1
    } else {
        2
    };
    let ems = display_ems(title);
    let steps = &TITLE_STEPS[first..];
    for style in steps {
        if ems * style.size <= room {
            return TitleFit {
                style: *style,
                lines: 1,
            };
        }
    }
    // Two lines lose a little to the break, so ask for some slack.
    for style in steps {
        if ems * style.size <= room * 1.8 {
            return TitleFit {
                style: *style,
                lines: 2,
            };
        }
    }
    let style = TITLE_STEPS[TITLE_STEPS.len() - 1];
    let lines = (ems * style.size / (room * 0.9)).ceil().max(1.0) as u32;
    TitleFit { style, lines }
}

/// The estimated width of `s` in ems of Sofia Sans Extra Condensed at weight 750 to 800.
/// Rune offers no way to measure text while a view is built, so the hero estimates as the tile
/// caption does, from per character advances. Kerning is left out, so it errs wide.
pub fn display_ems(s: &str) -> f32 {
    s.chars()
        .map(|c| match c {
            ' ' => 0.16,
            'i' | 'j' | 'l' | 'I' | 'J' | '.' | ',' | '\'' | '’' | ':' | ';' | '!' | '|' => 0.17,
            'f' | 't' | 'r' | '-' | '(' | ')' => 0.25,
            'm' | 'w' => 0.54,
            'M' | 'W' => 0.6,
            c if c.is_uppercase() => 0.41,
            c if c.is_ascii_digit() => 0.37,
            _ => 0.36,
        })
        .sum()
}

/// The hero's height: the board's, or more when a title needs more lines.
fn hero_height(fit: TitleFit, height: f32, copy_extra: f32) -> f32 {
    let base = if height < super::SHORT_BELOW {
        HERO_H_SHORT
    } else {
        HERO_H
    };
    let title_h = fit.style.line_height * fit.lines as f32;
    // Header, breathing room, the copy, and the gap under it.
    let needed = size::HEADER + space::S5 + title_h + copy_extra + COPY_BOTTOM;
    base.max(needed)
}

/// Pin as soon as the top of the actions reaches the header. On a
/// short film page the row may never scroll completely out of view.
pub fn hero(
    s: &State,
    t: &Theme,
    target: &Target,
    width: f32,
    height: f32,
    theme_fp: u64,
    catalog_seq: u64,
) -> (El, f32) {
    let item = target.item;
    let m = shell::margin(width);
    let room = (width - 2.0 * m).min(TITLE_MAX_W);
    let fit = title_fit(&item.title, width, room);
    let compact = width < size::COMPACT_BELOW;

    let has_progress = item.kind != Kind::Series && item.progress().is_some();
    // Facts, progress and actions under the title.
    let copy_extra = 14.0
        + 20.0
        + if has_progress { 30.0 } else { 0.0 }
        + if compact { 16.0 } else { 22.0 }
        + size::CONTROL_LG;
    let hero_h = hero_height(fit, height, copy_extra);
    let actions_top = hero_h - COPY_BOTTOM - size::CONTROL_LG;

    let version = (
        theme_fp,
        catalog_seq,
        item.id.as_str(),
        width.to_bits(),
        height.to_bits(),
        s.appearance.grain,
        s.menus.is(actions::MORE_MENU),
    );
    let built = memo("detail-hero", version, || {
        let page = t;
        let t = &t.hero();
        let facts = facts(s, t, target, compact);
        let progress = film_progress(t, target);
        let title = text(item.title.clone())
            .key("detail-title")
            .font(fit.style)
            .color(t.fg)
            .role("heading")
            .ml(-fit.style.size * 0.034)
            .max_w(room)
            .wrap();

        let mut copy = col()
            .absolute(m, 0.0)
            .w(width - 2.0 * m)
            .h(hero_h - COPY_BOTTOM)
            .justify_end()
            .child(title)
            .child(facts.mt(14.0));
        if let Some(p) = progress {
            copy = copy.child(p.mt(16.0));
        }
        let layout = if compact {
            actions::Layout::Compact
        } else {
            actions::Layout::Full
        };
        copy = copy.child(actions::actions(s, t, target, layout).mt(if compact {
            16.0
        } else {
            22.0
        }));

        let backdrop_h = BACKDROP_H.max(hero_h + 8.0);
        let picture = s.still(&item.backdrop);
        picture.prioritize(t, width, backdrop_h);
        let backdrop = el()
            .size(width, hero_h - art::scrim::DETAIL_INSET)
            .fill(t.bg)
            .clip_rounded(0.)
            .child(picture.el_on(t, width, backdrop_h, t.bg).absolute(0., -8.));
        let mut scrim = art::scrim::detail_hero(page, width, hero_h);
        if s.appearance.grain && t.dark {
            scrim = art::scrim::with_grain(scrim, width, hero_h);
        }
        let art_layer = el()
            .size(width, hero_h)
            .inert()
            .a11y_hidden()
            .child(backdrop)
            .child(scrim.absolute(0., 0.));
        el().key("detail-hero")
            .w_full()
            .h(hero_h)
            .clip_rounded(0.0)
            .child(art_layer.absolute(0., 0.))
            .child(copy)
    });
    (built, actions_top)
}

/// A compact continuation of the hero below the navigation. Its title
/// returns to the synopsis without changing the selected season. It is always there and only
/// fades, because mounting it as the page moves repaints the page under it.
pub fn pinned(s: &State, t: &Theme, target: &Target, width: f32) -> El {
    let item = target.item;
    let on = s.shell.scrolled;
    let playable = s.catalog.play_id(item).and_then(|id| s.catalog.item(&id));
    let context = playable
        .and_then(|p| p.player_subtitle())
        .unwrap_or_else(|| {
            s.catalog
                .facts(item)
                .into_iter()
                .take(2)
                .collect::<Vec<_>>()
                .join("   ")
        });
    let mut words = col().min_w(0.).shrink().grow(1.).child(
        text(item.title.clone())
            .key("detail-pinned-title")
            .font(font::HEAD_M)
            .color(t.fg)
            .truncate()
            .help_when_truncated(item.title.clone()),
    );
    if !context.is_empty() {
        words = words.child(
            text(context)
                .key("detail-pinned-context")
                .font(font::BODY)
                .color(t.fg_2)
                .truncate(),
        );
    }
    let poster = s
        .poster(&item.poster)
        .el(t, 32., 48.)
        .clip_rounded(radius::R1)
        .a11y_hidden();
    let identity = row()
        .items_center()
        .gap(space::S3)
        .key("detail-pinned-top")
        .role("button")
        .label(trf!("detail.back_to", title = item.title))
        .help(tr("detail.back_to_top"))
        .focusable(true)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .child(poster)
        .child(words)
        .on_press(|_: &mut State, tx: &mut Tx| tx.scroll_to(shell::SCROLL_KEY, 0., 0.));
    let mut strip = row()
        .w_full()
        .h(space::S8)
        .px(shell::margin(width))
        .items_center()
        .gap(space::S4)
        .child(kit::focus_ring(identity, t));
    if let Some(left) = playable.and_then(|p| p.remaining_seconds())
        && width >= size::COMPACT_BELOW
    {
        strip = strip.child(
            text(crate::model::format::remaining(left))
                .font(font::num(font::BODY))
                .color(t.fg_2),
        );
    }
    let pinned = col()
        .key("detail-pinned")
        .absolute(0., size::HEADER)
        .w(width)
        .fill(t.bg)
        .opacity(if on { 1.0 } else { 0.0 })
        .opacity_motion(motion::SETTLE)
        .child(strip.child(actions::actions(s, t, target, actions::Layout::Pinned)))
        .child(el().w_full().h(1.).fill(t.line).a11y_hidden());
    if on {
        pinned
    } else {
        pinned.inert().a11y_hidden()
    }
}

/// Lead with Silo’s preferred score so a long genre list cannot separate it from the year.
pub(super) fn facts(s: &State, t: &Theme, target: &Target, compact: bool) -> El {
    let style = font::num(TextStyle::new(15.0, 400.0).family(font::TEXT).lh(18.0));
    let mut line = row()
        .key("detail-facts")
        .flex_wrap()
        .items_center()
        .gaps(6.0, 14.0);
    if let Some(score) = target.item.rating() {
        // Match Silo's rounding of a half point on the source's 100-point scale.
        let score = decimal(format_args!("{:.1}", (score * 10.).round() / 10.));
        line = line.child(
            row()
                .key("detail-score")
                .items_center()
                .gap(2.)
                .role("text")
                .label(trf!("detail.rated", score))
                // Sofia Sans figures sit just above the middle of the line box.
                .child(
                    icon(&icons::STAR_FILL, 16.)
                        .mb(1.5)
                        .color(t.warn)
                        .a11y_hidden(),
                )
                .child(
                    text(score)
                        .font(TextStyle {
                            weight: 700.,
                            ..style
                        })
                        .color(t.fg)
                        .a11y_hidden(),
                ),
        );
    }
    let mut spans = s.catalog.facts(target.item);
    if compact && spans.len() > 3 {
        // The genres go first on a narrow window: they are the longest span and the least
        // needed to pick something to watch.
        spans.pop();
    }
    for span in spans {
        line = line.child(text(span).font(style).color(t.fg_2));
    }
    let badges = s.catalog.badges(target.item);
    if !badges.is_empty() {
        line = line.child(
            row().gap(6.0).children(
                badges
                    .iter()
                    .map(|b| Badge::new(b.label()).on_art(t.dark).build(t)),
            ),
        );
    }
    line
}

/// A film part way through: a bar and the time left. Series show their progress in the rows.
pub(super) fn film_progress(t: &Theme, target: &Target) -> Option<El> {
    let item = target.item;
    if item.kind == Kind::Series {
        return None;
    }
    let fraction = item.progress()?;
    let left = item
        .remaining_seconds()
        .map(crate::model::format::remaining);
    let size = if t.tv { 16. } else { 13. };
    let style = font::num(TextStyle::new(size, 500.).family(font::TEXT).lh(size));
    Some(
        row()
            .key("detail-progress")
            .gap(space::S3)
            .items_center()
            .child(el().w(280.0).child(kit::progress::on_hero(t, fraction)))
            .children(left.map(|l| text(l).font(style).color(t.fg_2))),
    )
}
