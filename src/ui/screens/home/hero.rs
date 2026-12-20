//! The hero: the backdrop of what to continue, or of the first featured item, with its title,
//! a line about it, the played part, Play and the secondary actions.

use rune::{Cx, El, TextStyle, Tx, col, el, memo, row, text};

use crate::app::{Route, State, online};
use crate::model::{Catalog, Item, Kind, SectionType, format};
use crate::silo::Change;
use crate::theme::{Theme, tok::space};
use crate::ui::kit::overlay::{Entry, Item as MenuItem, Menu};
use crate::ui::kit::{self, Badge, Button, IconButton, overlay::Toast};
use crate::ui::{art, icons};

use super::layout::Metrics;

/// The menu the hero's More button opens.
pub const MORE_MENU: &str = "home-hero-menu";
/// The key of the hero's More button, which anchors that menu.
pub const MORE_KEY: &str = "home-hero-more";
/// A copy of the title at the largest size, laid out unseen, so the view can read how wide
/// the title runs and step it down when it does not fit.
const MEASURE_KEY: &str = "home-hero-measure";

/// What the hero shows: the first thing to continue, else the first featured item.
pub fn item(c: &Catalog) -> Option<&Item> {
    if let Some(first) = c.continue_watching().into_iter().next() {
        return Some(first);
    }
    let home = c.home();
    home.iter()
        .find(|s| s.section.section_type == SectionType::Featured)
        .or_else(|| home.first())
        .and_then(|s| s.items.first().copied())
}

/// The page the secondary button opens: the series for an episode or a season.
fn info_target(c: &Catalog, item: &Item) -> Item {
    match item.kind {
        Kind::Episode | Kind::Season => c.series_of(item).unwrap_or(item).clone(),
        _ => item.clone(),
    }
}

/// The hero's backdrop: the series' for an episode, so the hero shows the show, not a frame.
fn backdrop<'a>(c: &'a Catalog, item: &'a Item) -> &'a crate::ui::picture::Picture {
    match item.kind {
        Kind::Episode | Kind::Season => c
            .series_of(item)
            .map(|s| &s.backdrop)
            .unwrap_or(&item.backdrop),
        _ => &item.backdrop,
    }
}

/// The picture under the hero with its scrim and grain, clipped to the hero. It sits behind
/// the page at the top left and does not take part in layout.
pub fn art(c: &Catalog, item: &Item, t: &Theme, m: &Metrics, theme_rev: u64) -> El {
    let picture = backdrop(c, item).clone();
    let (w, h) = (m.width, m.hero_h);
    let version = (
        theme_rev,
        picture.seed.clone(),
        picture.scene,
        w.to_bits(),
        h.to_bits(),
        m.backdrop_scale.to_bits(),
    );
    memo("home-hero-art", version, || {
        let bw = w * m.backdrop_scale;
        let bh = h + m.backdrop_below;
        el().key("home-hero-art")
            .size(w, h)
            .fill(t.ink)
            .clip_rounded(0.0)
            .inert()
            .a11y_hidden()
            .child(picture.el(t, bw, bh))
            .child(art::scrim::with_grain(art::scrim::home_hero(t, w, h), w, h).absolute(0.0, 0.0))
    })
    .absolute(0.0, 0.0)
}

/// The largest display size at which `title` fits `room`, or the smallest, which then wraps.
fn title_style(
    styles: &[TextStyle],
    measured: Option<f32>,
    title: &str,
    room: f32,
) -> (TextStyle, bool) {
    let first = styles[0];
    // Before the first layout, a rough guess from the condensed face's average advance.
    let at_first = measured.unwrap_or(title.chars().count() as f32 * 0.4 * first.size);
    for style in styles {
        if at_first * style.size / first.size <= room {
            return (*style, false);
        }
    }
    (styles[styles.len() - 1], true)
}

/// The hero's words and buttons, in the page's flow. Over the picture they take the night
/// roles.
pub fn copy(s: &State, item: &Item, t: &Theme, m: &Metrics, cx: &mut Cx<State>) -> El {
    let c = &s.catalog;
    let heading = item.heading().to_owned();
    let room = m.title_room();
    let measured = cx.layout_with(MEASURE_KEY, |r| r[2]);
    let (style, wraps) = title_style(m.titles, measured, &heading, room);
    let mut title = text(heading.clone())
        .key("home-hero-title")
        .font(style)
        .color(t.on_ink)
        .role("heading")
        .ml(-style.size / 44.0)
        .max_w(room);
    if wraps {
        title = title.wrap();
    }
    // The unseen copy at the largest size that the step down reads.
    let measure = text(heading)
        .key(MEASURE_KEY)
        .font(m.titles[0])
        .absolute(-10_000.0, 0.0)
        .opacity(0.0)
        .inert()
        .a11y_hidden();

    let mut body = col()
        .key("home-hero")
        .w_full()
        .px(m.margin)
        .pt(m.top)
        .items_start()
        .child(measure)
        .child(title);

    // The line under the title: the episode for an episode.
    if let (Some(long), Kind::Episode) = (item.episode_long(), item.kind) {
        let quiet = TextStyle {
            weight: 500.0,
            ..m.line_font
        };
        body = body.child(
            row()
                .key("home-hero-episode")
                .mt(m.line_gap)
                .gap(if m.short { 10.0 } else { space::S3 })
                .items_baseline()
                .child(text(long).font(quiet).color(t.on_ink_2))
                .child(text(item.title.clone()).font(m.line_font).color(t.on_ink)),
        );
    }
    body = body.child(facts(c, item, t).mt(space::S2));
    if let Some(p) = item.progress() {
        body = body.child(
            el().key("home-hero-progress")
                .w(m.progress_w)
                .mt(m.progress_gap)
                .child(kit::progress(t, p).label(format!("{}% played", (p * 100.0).round()))),
        );
    }
    body.child(actions(c, item, t, m).mt(space::S4))
}

/// "23 min left · Ends at 22:14 · 4K DV ATMOS", or for something not started, its facts.
fn facts(c: &Catalog, item: &Item, t: &Theme) -> El {
    let style = crate::ui::font::num(crate::ui::font::SMALL);
    let mut spans: Vec<String> = Vec::new();
    match item.remaining_seconds() {
        Some(left) => {
            if item.kind == Kind::Episode {
                spans.push(format::remaining(left));
            } else {
                spans.push(item.continue_line());
            }
            spans.push(format::ends_at(c.now, left));
        }
        None => {
            let line = item.continue_line();
            if item.kind == Kind::Episode || line.is_empty() {
                // An episode's code is already in the line above: its air date and length.
                let take = if item.kind == Kind::Episode { 2 } else { 3 };
                spans.extend(c.facts(item).into_iter().take(take));
            } else {
                spans.push(line);
            }
        }
    }
    let mut line = row()
        .key("home-hero-facts")
        .h(18.0)
        .gap(14.0)
        .items_center()
        .children(
            spans
                .into_iter()
                .map(|s| text(s).font(style).color(t.on_ink_2)),
        );
    let badges = c.badges(item);
    if !badges.is_empty() {
        line = line.child(
            row().gap(6.0).items_center().children(
                badges
                    .into_iter()
                    .map(|b| Badge::new(b.label()).on_art(true).build(t)),
            ),
        );
    }
    line
}

/// A hero button at the window's size.
fn sized<'a>(b: Button<'a>, m: &Metrics) -> Button<'a> {
    if m.large_buttons { b.lg() } else { b }
}

/// Play, the secondary button and More.
fn actions(c: &Catalog, item: &Item, t: &Theme, m: &Metrics) -> El {
    let plays = c
        .play_id(item)
        .map(|id| (id, c.playable(item).unwrap_or(item).play_label()));
    let info = info_target(c, item);
    let mut buttons = row().key("home-hero-actions").gap(space::S2).items_center();
    if let Some((id, label)) = plays {
        buttons = buttons.child(
            sized(Button::new(&label).primary().icon(&icons::PLAY), m)
                .build(t)
                .key("home-hero-play")
                .on_press(move |s: &mut State| s.go(Route::Player(id.clone()))),
        );
    }
    let info_label = match info.kind {
        Kind::Series => "Episodes",
        _ => "More info",
    };
    let info_id = info.id.clone();
    buttons = buttons.child(
        sized(Button::new(info_label).on_art(true), m)
            .build(t)
            .key("home-hero-info")
            .on_press(move |s: &mut State| s.go(Route::Detail(info_id.clone()))),
    );
    let more = IconButton::new(&icons::MORE, "More actions")
        .tonal(true)
        .on_art(true);
    let more = if m.large_buttons { more.lg() } else { more };
    buttons.child(
        kit::overlay::menu::trigger(more.build(t), MORE_MENU, false)
            .key(MORE_KEY)
            .on_press(|s: &mut State| {
                let entries = hero_entries(s);
                s.menus.toggle(MORE_MENU, &entries);
            }),
    )
}

/// What the More menu offers for the hero's item.
fn hero_entries(s: &State) -> Vec<Entry> {
    let c = &s.catalog;
    let Some(item) = item(c) else {
        return Vec::new();
    };
    let target = info_target(c, item);
    let watched = item.is_played();
    let listed = target.user.in_watchlist;
    let mut out: Vec<Entry> = vec![
        MenuItem::new(
            "watched",
            if watched {
                "Mark as unwatched"
            } else {
                "Mark as watched"
            },
        )
        .icon(&icons::EYE)
        .into(),
        MenuItem::new(
            "watchlist",
            if listed {
                "Remove from watchlist"
            } else {
                "Add to watchlist"
            },
        )
        .icon(&icons::BOOKMARK)
        .into(),
    ];
    if target.id != item.id || item.kind != Kind::Series {
        out.push(Entry::Separator);
        let go = match target.kind {
            Kind::Series => "Go to series",
            _ => "More info",
        };
        out.push(MenuItem::new("info", go).icon(&icons::INFO).into());
    }
    out
}

/// The More menu, for the page's overlay layer. `None` while it is closed.
pub fn menu(s: &State, t: &Theme) -> Option<El> {
    if !s.menus.is(MORE_MENU) {
        return None;
    }
    let entries = hero_entries(s);
    Menu::new(MORE_MENU, MORE_KEY, &entries)
        .label("More actions")
        .build(t, &s.menus, menus, pick)
}

/// Where the window keeps its open menu.
fn menus(s: &mut State) -> &mut kit::overlay::Open {
    &mut s.menus
}

/// Does what the menu item `id` names.
fn pick(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(item) = item(&s.catalog) else { return };
    let item_id = item.id.clone();
    let target = info_target(&s.catalog, item);
    match id {
        "watched" => {
            let now = !item.user.played;
            if !s.demo {
                return online::change(s, item_id, Change::Watched(now));
            }
            s.catalog.set_played(&[item_id], now);
            let message = if now {
                "Marked as watched"
            } else {
                "Marked as unwatched"
            };
            s.toasts.push(Toast::ok(message), tx);
        }
        "watchlist" => {
            if !s.demo {
                return online::change(s, target.id, Change::Watchlist(!target.user.in_watchlist));
            }
            let Some(it) = s.catalog.item_mut(&target.id) else {
                return;
            };
            it.user.in_watchlist = !it.user.in_watchlist;
            let message = if it.user.in_watchlist {
                format!("Added {} to your watchlist", target.title)
            } else {
                format!("Removed {} from your watchlist", target.title)
            };
            s.toasts.push(Toast::ok(message), tx);
        }
        "info" => s.go(Route::Detail(target.id)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::font;

    #[test]
    fn a_short_title_takes_the_largest_size() {
        let (style, wraps) = title_style(
            &[font::DISPLAY_XL, font::DISPLAY_L],
            Some(300.0),
            "Tidewater",
            800.0,
        );
        assert_eq!(style.size, font::DISPLAY_XL.size);
        assert!(!wraps);
    }

    #[test]
    fn a_long_title_steps_down_then_wraps() {
        let styles = [font::DISPLAY_XL, font::DISPLAY_L, font::DISPLAY_M];
        let (style, wraps) = title_style(&styles, Some(1000.0), "x", 800.0);
        assert_eq!(style.size, font::DISPLAY_L.size);
        assert!(!wraps);
        let (style, wraps) = title_style(&styles, Some(4000.0), "x", 800.0);
        assert_eq!(style.size, font::DISPLAY_M.size);
        assert!(wraps);
    }
}
