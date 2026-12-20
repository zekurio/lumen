//! The hero, `.sc-hero`: the backdrop under its scrim, the title in the display face, the facts
//! line with the technical badges, the ratings and the actions.

use rune::{El, TextStyle, col, el, row, text};

use super::Target;
use super::actions;
use crate::app::State;
use crate::model::Kind;
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::kit::Badge;
use crate::ui::shell;
use crate::ui::{art, font, kit};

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
    let base = if height < 560.0 { HERO_H_SHORT } else { HERO_H };
    let title_h = fit.style.line_height * fit.lines as f32;
    // Header, breathing room, the copy, and the gap under it.
    let needed = size::HEADER + space::S5 + title_h + copy_extra + COPY_BOTTOM;
    base.max(needed)
}

pub fn hero(s: &State, t: &Theme, target: &Target, width: f32, height: f32) -> El {
    let item = target.item;
    let m = shell::margin(width);
    let room = (width - 2.0 * m).min(TITLE_MAX_W);
    let fit = title_fit(&item.title, width, room);
    let compact = width < size::COMPACT_BELOW;

    let facts = facts(s, t, target, compact);
    let ratings = ratings(t, target);
    let has_ratings = !item.ratings.is_empty() && height >= 420.0;
    let progress = film_progress(t, target);
    // Facts, ratings, progress and actions under the title.
    let copy_extra = 14.0
        + 20.0
        + if has_ratings { 12.0 + 16.0 } else { 0.0 }
        + if progress.is_some() { 30.0 } else { 0.0 }
        + if compact { 16.0 } else { 22.0 }
        + 40.0;
    let hero_h = hero_height(fit, height, copy_extra);

    let title = text(item.title.clone())
        .key("detail-title")
        .font(fit.style)
        .color(t.on_ink)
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
    if has_ratings {
        copy = copy.child(ratings.mt(12.0));
    }
    if let Some(p) = progress {
        copy = copy.child(p.mt(16.0));
    }
    copy = copy.child(actions::hero_actions(s, t, target, compact).mt(if compact {
        16.0
    } else {
        22.0
    }));

    let backdrop_h = BACKDROP_H.max(hero_h + 8.0);
    el().key("detail-hero")
        .w_full()
        .h(hero_h)
        .fill(t.ink)
        .clip_rounded(0.0)
        .child(
            item.backdrop
                .el(t, width, backdrop_h)
                .absolute(0.0, -8.0)
                .a11y_hidden(),
        )
        .child(
            art::scrim::with_grain(art::scrim::detail_hero(t, width, hero_h), width, hero_h)
                .absolute(0.0, 0.0),
        )
        .child(copy)
}

/// The facts line: years, seasons, rating, genres, then the technical badges.
fn facts(s: &State, t: &Theme, target: &Target, compact: bool) -> El {
    let style = font::num(TextStyle::new(15.0, 400.0).family(font::TEXT).lh(18.0));
    let mut line = row()
        .key("detail-facts")
        .flex_wrap()
        .items_center()
        .gaps(6.0, 14.0);
    let mut spans = s.catalog.facts(target.item);
    if compact && spans.len() > 3 {
        // The genres go first on a narrow window: they are the longest span and the least
        // needed to pick something to watch.
        spans.pop();
    }
    for span in spans {
        line = line.child(text(span).font(style).color(t.on_ink_2));
    }
    let badges = s.catalog.badges(target.item);
    if !badges.is_empty() {
        line = line.child(
            row().gap(6.0).children(
                badges
                    .iter()
                    .map(|b| Badge::new(b.label()).on_art(true).build(t)),
            ),
        );
    }
    line
}

/// The ratings, `.sc-ratings`: each source's name and its number. No logos, as Silo sends a
/// number per source and the name is enough to read it.
fn ratings(t: &Theme, target: &Target) -> El {
    let name = TextStyle::new(12.0, 500.0)
        .family(font::TEXT)
        .lh(12.0)
        .tracking(0.12);
    let value = font::num(TextStyle::new(15.0, 700.0).family(font::TEXT).lh(15.0));
    row()
        .key("detail-ratings")
        .flex_wrap()
        .items_baseline()
        .gaps(6.0, 20.0)
        .children(target.item.ratings.iter().map(|r| {
            row()
                .items_baseline()
                .gap(5.0)
                .role("text")
                .label(format!("{} {}", r.name, r.display))
                .child(
                    text(r.name.clone())
                        .font(name)
                        .color(t.on_ink_2)
                        .a11y_hidden(),
                )
                .child(
                    text(r.display.clone())
                        .font(value)
                        .color(t.on_ink)
                        .a11y_hidden(),
                )
        }))
}

/// A film part way through: a bar and the time left. Series show their progress in the rows.
fn film_progress(t: &Theme, target: &Target) -> Option<El> {
    let item = target.item;
    if item.kind == Kind::Series {
        return None;
    }
    let fraction = item.progress()?;
    let left = item
        .remaining_seconds()
        .map(crate::model::format::remaining);
    let style = font::num(TextStyle::new(13.0, 500.0).family(font::TEXT).lh(13.0));
    Some(
        row()
            .key("detail-progress")
            .gap(space::S3)
            .items_center()
            .child(el().w(280.0).child(kit::progress(t, fraction)))
            .children(left.map(|l| text(l).font(style).color(t.on_ink_2))),
    )
}
