//! The hero: the backdrop of what to continue, or of the first featured item, with its title,
//! a line about it, the played part, Play and the secondary actions.

use rune::{Cx, El, TextStyle, Tx, col, el, icon, memo, row, text};

use crate::app::{Route, State, online};
use crate::backend::Change;
use crate::i18n::{tr, trf};
use crate::model::{Catalog, Item, Kind, SectionType, format};
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::kit::button::Size;
use crate::ui::kit::overlay::{Entry, Item as MenuItem, Menu};
use crate::ui::kit::{self, Badge, Button, IconButton, overlay::Toast};
use crate::ui::{art, font, icons};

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
pub fn art(s: &State, item: &Item, t: &Theme, m: &Metrics, theme_rev: u64) -> El {
    let picture = backdrop(&s.catalog, item).clone();
    let (w, h) = (m.width, m.hero_h + m.section_gap);
    let version = (
        theme_rev,
        s.appearance.grain,
        picture.seed.clone(),
        picture.scene,
        w.to_bits(),
        h.to_bits(),
        m.backdrop_scale.to_bits(),
    );
    memo("home-hero-art", version, || {
        let bw = w * m.backdrop_scale;
        // Keep the focus of a widescreen backdrop above the controls.
        let bh = h.max((bw * 9. / 16.).min(h * 1.4));
        picture.prioritize(t, bw, bh);
        let scrim = art::scrim::home_hero(t, w, h);
        let scrim = if s.appearance.grain {
            art::scrim::with_grain(scrim, w, h)
        } else {
            scrim
        };
        el().key("home-hero-art")
            .size(w, h)
            .fill(t.ink)
            .clip_rounded(0.0)
            .inert()
            .a11y_hidden()
            .child(picture.el_on(t, bw, bh, t.ink))
            .child(scrim.absolute(0., 0.))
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
pub fn copy(s: &State, item: &Item, t: &Theme, m: &Metrics, rev: u64, cx: &mut Cx<State>) -> El {
    let c = &s.catalog;
    let room = m.title_room();
    let measured = cx.layout_with(MEASURE_KEY, |r| r[2]);
    let version = (
        rev,
        c.now,
        item.id.as_str(),
        measured.map(f32::to_bits),
        m.width.to_bits(),
        m.hero_h.to_bits(),
        m.short,
    );
    memo("home-hero", version, || {
        let heading = item.heading().to_owned();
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
            .pt(size::HEADER + space::S2)
            .min_h(m.hero_h)
            .justify_end()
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
                    .max_w(m.width - 2. * m.margin)
                    .child(
                        text(item.title.clone())
                            .font(m.line_font)
                            .color(t.on_ink)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
        let gap = if m.short { space::S2 } else { space::S3 };
        body.child(facts(c, item, t, m).mt(gap))
            .child(actions(c, item, t, m).mt(if m.short { space::S3 } else { space::S5 }))
    })
}

/// Duration, progress and finish time belong together. With nothing to resume,
/// use the same line for the year, running time and media badges.
fn facts(c: &Catalog, item: &Item, t: &Theme, m: &Metrics) -> El {
    let style = font::num(if m.short { font::BODY } else { font::BODY_L });
    let mut line = row().key("home-hero-facts").gap(space::S3).items_center();
    if let (Some(left), Some(p)) = (item.remaining_seconds(), item.progress()) {
        line = line
            .child(
                el().key("home-hero-progress").w(m.progress_w).child(
                    kit::progress::timeline(t, p)
                        .label(trf!("tile.played", percent = (p * 100.0).round())),
                ),
            )
            .child(
                text(format::remaining(left))
                    .font(TextStyle {
                        weight: 650.,
                        ..style
                    })
                    .color(t.on_ink),
            )
            .child(
                row()
                    .items_center()
                    .gap(space::S1)
                    .child(
                        icon(&icons::CLOCK, if m.short { 16. } else { 18. })
                            .color(t.on_ink_2)
                            .a11y_hidden(),
                    )
                    .child(
                        text(format::ends_at(c.now, left))
                            .font(style)
                            .color(t.on_ink_2),
                    ),
            );
    } else {
        let take = if item.kind == Kind::Episode { 2 } else { 3 };
        line = line.children(
            c.facts(item)
                .into_iter()
                .take(take)
                .map(|s| text(s).font(style).color(t.on_ink)),
        );
    }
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

/// Play, the secondary button and More.
fn actions(c: &Catalog, item: &Item, t: &Theme, m: &Metrics) -> El {
    let size = if m.short { Size::Lg } else { Size::Xl };
    let info = info_target(c, item);
    let mut buttons = row().key("home-hero-actions").gap(space::S3).items_center();
    if let Some(id) = c.play_id(item) {
        let playable = c.playable(item).unwrap_or(item);
        let spoken = playable.play_label();
        // Keep the episode number in the accessible name. It is already
        // visible just above the timeline when continuing an episode.
        let label = if item.kind == Kind::Episode && playable.id == item.id {
            if item.is_in_progress() {
                tr("common.resume")
            } else {
                tr("common.play")
            }
        } else {
            &spoken
        };
        buttons = buttons.child(
            Button::new(label)
                .primary()
                .icon(&icons::PLAY)
                .size(size)
                .build(t)
                .min_w(if m.short { 116. } else { 156. })
                .key("home-hero-play")
                .label(spoken)
                .on_press(move |s: &mut State| s.go(Route::Player(id.clone()))),
        );
    }
    let (info_label, glyph) = match info.kind {
        Kind::Series => (tr("common.episodes"), &icons::LAYERS),
        _ => (tr("home.more_info"), &icons::INFO),
    };
    let info_id = info.id.clone();
    buttons = buttons.child(
        Button::new(info_label)
            .icon(glyph)
            .size(size)
            .on_art(true)
            .build(t)
            .key("home-hero-info")
            .on_press(move |s: &mut State| s.go(Route::Detail(info_id.clone()))),
    );
    let more = IconButton::new(&icons::MORE, tr("actions.more"))
        .tonal(true)
        .size(size)
        .on_art(true);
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
                tr("actions.mark_unwatched")
            } else {
                tr("actions.mark_watched")
            },
        )
        .icon(&icons::EYE)
        .into(),
        MenuItem::new(
            "watchlist",
            if listed {
                tr("actions.watchlist_remove")
            } else {
                tr("actions.watchlist_add")
            },
        )
        .icon(&icons::BOOKMARK)
        .into(),
    ];
    if target.id != item.id || item.kind != Kind::Series {
        out.push(Entry::Separator);
        let go = match target.kind {
            Kind::Series => tr("home.go_to_series"),
            _ => tr("home.more_info"),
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
        .label(tr("actions.more"))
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
            if !s.is_demo() {
                return online::change(s, item_id, Change::Watched(now));
            }
            s.catalog.set_played(&[item_id], now);
            let message = if now {
                tr("actions.marked_watched")
            } else {
                tr("actions.marked_unwatched")
            };
            s.toasts.push(Toast::ok(message), tx);
        }
        "watchlist" => {
            if !s.is_demo() {
                return online::change(s, target.id, Change::Watchlist(!target.user.in_watchlist));
            }
            let Some(it) = s.catalog.item_mut(&target.id) else {
                return;
            };
            it.user.in_watchlist = !it.user.in_watchlist;
            let message = if it.user.in_watchlist {
                trf!("home.watchlist_added", title = target.title)
            } else {
                trf!("home.watchlist_removed", title = target.title,)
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
