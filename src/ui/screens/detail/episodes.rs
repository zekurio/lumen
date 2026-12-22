//! The selected season in viewing order. Keep watched episodes reachable
//! on the left and open the row at the current episode.

use rune::{Cx, El, Tx, col, el, icon, memo, row, text};

use super::Target;
use super::actions;
use crate::app::{Route, State, online};
use crate::i18n::{tr, trf};
use crate::model::{Availability, Item, format};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::font;
use crate::ui::kit;
use crate::ui::kit::Button;
use crate::ui::kit::controls::Segmented;
use crate::ui::kit::overlay::Toast;
use crate::ui::kit::tile::{Shape, Shelf, on_hover, play_button};
use crate::ui::{icons, picture::Picture};

pub(super) fn state<'a>(s: &'a State, id: &str) -> Option<Result<(), &'a str>> {
    #[cfg(any(debug_assertions, test))]
    if s.screens.detail.loading_episodes {
        return Some(Ok(()));
    }
    online::season_state(s, id)
}

// Reserve the title, facts and two lines of synopsis even before data arrives.
fn card_height(w: f32) -> f32 {
    Shape::Still.height(w) + space::S2 + 21. + space::S1 + 3. * font::BODY.line_height
}

pub fn paging(s: &State, target: &Target, cx: &Cx<State>) -> (bool, bool) {
    let Some(season) = target.season else {
        return (false, false);
    };
    if state(s, &season.id).is_some() {
        return (false, false);
    }
    let width = cx.window_width();
    let m = crate::ui::shell::margin(width);
    let compact = width < size::COMPACT_BELOW;
    let episodes = s.catalog.episodes(&season.id);
    let Some(first) = episodes.first() else {
        return (false, false);
    };
    let gap = if compact { space::S3 } else { space::S4 };
    let span = width - 2. * m + gap;
    let count = (span / 312.).round().max(2.);
    let w = span / count - gap;
    Shelf::directions(cx, &format!("detail-ep-{}", first.id), episodes.len(), w)
}

pub fn section(
    s: &State,
    t: &Theme,
    target: &Target,
    width: f32,
    paging: (bool, bool),
    theme_fp: u64,
    catalog_seq: u64,
) -> El {
    let m = crate::ui::shell::margin(width);
    let compact = width < size::COMPACT_BELOW;
    let series = target.item;
    let Some(season) = target.season else {
        return memo(
            "detail-episodes",
            (
                theme_fp,
                catalog_seq,
                series.id.as_str(),
                width.to_bits(),
                0u8,
            ),
            || {
                col()
                    .key("detail-episodes")
                    .w_full()
                    .mt(space::S5)
                    .px(m)
                    .child(
                        text(tr(
                            "No episodes yet. They show here once the server has them.",
                        ))
                        .font(font::BODY)
                        .color(t.fg_3),
                    )
            },
        );
    };

    let load = state(s, &season.id);
    let load_tag: u8 = match load {
        None => 0,
        Some(Ok(())) => 1,
        Some(Err(_)) => 2,
    };
    let load_err = load.and_then(Result::err).unwrap_or("");
    let gap = if compact { space::S3 } else { space::S4 };
    let span = width - 2. * m + gap;
    let count = (span / 312.).round().max(2.);
    let w = span / count - gap;

    let version = (
        theme_fp,
        catalog_seq,
        series.id.as_str(),
        target.route_id,
        season.id.as_str(),
        load_tag,
        load_err,
        width.to_bits(),
        paging,
    );
    memo("detail-episodes", version, || {
        let episodes = if load.is_none() {
            s.catalog.episodes(&season.id)
        } else {
            Vec::new()
        };
        let seasons = s.catalog.seasons(&series.id);
        let out = col().key("detail-episodes").w_full().mt(space::S5);
        let names: Vec<String> = seasons
            .iter()
            .map(|x| {
                x.season_number
                    .map(format::season_name)
                    .unwrap_or_else(|| x.title.clone())
            })
            .collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let selected = seasons.iter().position(|x| x.id == season.id).unwrap_or(0);
        let ids: Vec<String> = seasons.iter().map(|x| x.id.clone()).collect();
        let series_id = series.id.clone();
        let route_id = target.route_id.to_owned();
        let picker = Segmented::new("detail-seasons", tr("Season"), &labels, selected)
            .on_select(move |s: &mut State, i, _tx: &mut Tx| {
                if let Some(id) = ids.get(i) {
                    s.screens.detail.pick_season(&series_id, &route_id, id);
                }
            })
            .build(t);

        let (total, watched) = s.catalog.season_tally(&season.id);
        let tally = match load {
            Some(Ok(())) => tr("Loading episodes…").to_owned(),
            Some(Err(_)) => String::new(),
            None => format::season_progress(total, watched),
        };
        let mut controls = row()
            .key("detail-season-bar")
            .items_center()
            .min_w(0.)
            .shrink()
            .gap(space::S4);
        let room = width - 2. * m - 190.;
        if names.len() as f32 * 94. > room {
            controls = controls.child(row().w(room).scroll_x().child(picker));
        } else {
            controls = controls.child(picker);
        }
        if !tally.is_empty() && (names.len() as f32 * 94. + 165. <= room || load.is_some()) {
            controls = controls.child(
                text(tally)
                    .font(font::num(font::BODY))
                    .color(t.fg_3)
                    .key("detail-tally")
                    .truncate()
                    .shrink(),
            );
        }
        let mut shelf = Shelf::new("detail-episode-list", tr("Episodes"))
            .compact(compact)
            .controls(controls);
        if let Some(state) = load {
            if state.is_ok() {
                let placeholders = (0..count as usize).map(|_| {
                    col()
                        .w(w)
                        .min_h(card_height(w))
                        .a11y_hidden()
                        .child(
                            el().size(w, Shape::Still.height(w))
                                .radius(radius::R3)
                                .fill(t.surface_2),
                        )
                        .child(
                            el().mt(space::S2)
                                .size(w * 0.68, 21.)
                                .radius(radius::R2)
                                .fill(t.surface_2),
                        )
                });
                shelf = shelf.paging((false, false)).tiles(placeholders);
            }
            let header = out.child(shelf.build(t));
            return match state {
                Ok(()) => header,
                Err(message) => header.child(
                    row()
                        .key("episodes-error")
                        .role("alert")
                        .px(m)
                        .items_center()
                        .gap(space::S3)
                        .child(
                            text(message.to_owned())
                                .wrap()
                                .shrink()
                                .font(font::BODY)
                                .color(t.fg_2),
                        )
                        .child(
                            Button::new(tr("Try again"))
                                .build(t)
                                .key("episodes-retry")
                                .on_press(online::retry_season),
                        ),
                ),
            };
        }

        if episodes.is_empty() {
            return out.child(shelf.build(t)).child(
                text(tr("No episodes in this season yet."))
                    .font(font::BODY)
                    .color(t.fg_3)
                    .ml(m),
            );
        }
        let next = s.catalog.play_id(series);
        let selected = episodes
            .iter()
            .position(|ep| ep.id == target.route_id)
            .or_else(|| episodes.iter().position(|ep| Some(&ep.id) == next.as_ref()))
            .unwrap_or(0);
        let x = (w + gap) * selected.saturating_sub(1) as f32;
        shelf = shelf.paging(paging).tiles(
            episodes
                .into_iter()
                .map(|ep| episode(t, ep, Some(&ep.id) == next.as_ref(), w)),
        );
        out.child(
            col()
                .w_full()
                .key(format!("season-{}", season.id))
                .child(shelf.build(t))
                .on_mount(move |_: &mut State, tx: &mut Tx| {
                    tx.scroll_to_instant("detail-episode-list-row", x, 0.);
                }),
        )
    })
}

fn episode(t: &Theme, ep: &Item, current: bool, w: f32) -> El {
    let h = Shape::Still.height(w);
    let playable = ep.availability == Availability::Available;
    let title = match ep.episode_number {
        Some(number) => format!("{number}. {}", ep.title),
        None => ep.title.clone(),
    };
    let facts = [Some(ep.row_length()), ep.row_date()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
    let picture = ep.still.clone().unwrap_or_else(|| Picture::still(&ep.id));
    let mut image = el()
        .size(w, h)
        .clip_rounded(radius::R3)
        .radius(radius::R3)
        .fill(t.surface_2)
        .child(picture.el(t, w, h).a11y_hidden());
    if playable {
        let played = ep.is_played();
        let id = ep.id.clone();
        let label = if played {
            tr("Mark as unwatched")
        } else {
            tr("Mark as watched")
        };
        let status = row()
            .key(format!("detail-ep-watched-{id}"))
            .absolute(w - 40., 8.)
            .size(32., 32.)
            .center()
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .radius(radius::FULL)
            .fill(if played { t.accent } else { t.scrim })
            .hover_scale(1.08)
            .press_scale(0.95)
            .child(icon(&icons::CHECK, 18.).color(if played { t.on_accent } else { t.on_ink }))
            .on_press(move |s: &mut State, tx: &mut Tx| actions::toggle_episode(s, &id, tx));
        let status = if played { status } else { on_hover(status) };
        image = image
            .child(on_hover(
                el().absolute(0., 0.)
                    .size(w, h)
                    .center()
                    .fill(t.ink.alpha(0.23))
                    .child(play_button(t, false))
                    .a11y_hidden(),
            ))
            .child(kit::focus_ring(status, t));
        if current && !played {
            let label = if ep.is_in_progress() {
                tr("Continue")
            } else {
                tr("Next up")
            };
            image = image.child(
                row()
                    .absolute(8., 8.)
                    .h(24.)
                    .px(10.)
                    .center()
                    .radius(radius::FULL)
                    .fill(t.accent)
                    .child(text(label).font(font::STRONG).color(t.on_accent)),
            );
        }
        if let Some(progress) = ep.progress() {
            image = image.child(
                el().absolute(8., h - 11.)
                    .w(w - 16.)
                    .child(kit::progress(t, progress)),
            );
        }
    }
    let mut card = col()
        .key(format!("detail-ep-{}", ep.id))
        .min_h(card_height(w))
        .w(w)
        .hover_group()
        .role("button")
        .label(format!("{title}, {facts}"))
        .focusable(true)
        .radius(radius::R3)
        .child(image)
        .child(
            text(title.clone())
                .w_full()
                .mt(space::S2)
                .font(font::BODY_L.lh(21.))
                .color(t.fg)
                .truncate()
                .help_when_truncated(title),
        )
        .child(
            text(facts)
                .w_full()
                .font(font::num(font::BODY))
                .color(t.fg_3)
                .truncate(),
        );
    if let Some(synopsis) = &ep.overview {
        card = card.child(
            text(synopsis.clone())
                .w_full()
                .mt(space::S1)
                .font(font::BODY)
                .color(t.fg_2)
                .wrap()
                .max_lines(2)
                .help_when_truncated(synopsis.clone()),
        );
    }
    let card = kit::focus_ring(card, t);
    if playable {
        let id = ep.id.clone();
        card.on_press(move |s: &mut State| s.go(Route::Player(id.clone())))
    } else {
        let message = if ep.availability == Availability::Upcoming {
            trf!(
                "This episode is not out yet. {when}.",
                when = ep.row_length(),
            )
        } else {
            tr("This episode is missing from the library.").to_owned()
        };
        card.on_press(move |s: &mut State, tx: &mut Tx| {
            s.toasts.push(Toast::new(message.clone()), tx)
        })
    }
}
