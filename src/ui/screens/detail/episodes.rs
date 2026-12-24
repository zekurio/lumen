//! The selected season in viewing order. Keep watched episodes reachable
//! on the left and open the row at the current episode.

use crate::model::ItemText;
use rune::{Cx, El, Tx, col, el, memo, row, text};

use super::Target;
use crate::app::{Route, State, online};
use crate::i18n::{tr, trf};
use crate::model::{Availability, Item, format};
use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::font;
use crate::ui::kit;
use crate::ui::kit::Button;
use crate::ui::kit::controls::Segmented;
use crate::ui::kit::overlay::Toast;
use crate::ui::kit::tile::{Lane, Mark, Shape, Shelf, on_hover, on_remote, play_button, seen};
use crate::ui::picture::Picture;
use crate::ui::screens::cards::Selection;

/// The shelf the episodes are in.
pub(super) const SHELF: &str = "detail-episode-list";

pub(super) fn key(id: &str) -> String {
    format!("detail-ep-{id}")
}

pub(super) fn title(ep: &Item) -> String {
    match ep.episode_number {
        Some(number) => format!("{number}. {}", ep.title),
        None => ep.title.clone(),
    }
}

/// How long it runs and when it came out.
pub(super) fn facts(ep: &Item) -> String {
    [Some(ep.row_length()), ep.row_date()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ")
}

pub(super) fn state<'a>(s: &'a State, id: &str) -> Option<Result<(), &'a str>> {
    online::season_state(s, id)
}

/// The row of episodes in a window `width` points wide.
fn lane(width: f32) -> Lane {
    let gap = if width < size::COMPACT_BELOW {
        space::S3
    } else {
        space::S4
    };
    let room = width - 2. * crate::ui::shell::margin(width);
    // Never a single one, however narrow the window.
    let target = 296_f32.min((room - gap) / 2.);
    Lane::fill(room, target, gap)
}

// Reserve the title, facts and two lines of synopsis even before data arrives.
fn card_height(t: &Theme, h: f32) -> f32 {
    if t.tv {
        return h + super::tv::EPISODE_WORDS;
    }
    h + space::S2 + 21. + space::S1 + 3. * font::BODY.line_height
}

pub fn paging(s: &State, target: &Target, cx: &Cx<State>) -> (bool, bool) {
    let Some(season) = target.season else {
        return (false, false);
    };
    if state(s, &season.id).is_some() {
        return (false, false);
    }
    let episodes = s.catalog.episodes(&season.id);
    let Some(first) = episodes.first() else {
        return (false, false);
    };
    let w = lane(crate::ui::shell::content_width(s, cx)).tile;
    Shelf::directions(s, cx, &key(&first.id), episodes.len(), w)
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
                        text(tr("detail.no_episodes"))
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
    let lane = lane(width);
    let Lane { tile: w, gap } = lane;
    let h = Shape::Still.height(w);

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
        let (total, watched) = s.catalog.season_tally(&season.id);
        let tally = match load {
            Some(Ok(())) => tr("detail.loading_episodes").to_owned(),
            Some(Err(_)) => String::new(),
            None => format::season_progress(total, watched),
        };
        let mut shelf = Shelf::new(SHELF, tr("common.episodes"));
        if t.tv {
            shelf = shelf
                .heading(super::tv::seasons(s, t, target, season, &tally))
                .size(w, h)
                .above(super::tv::above_episodes);
        } else {
            let picker = picker(s, t, target, season, &tally, load.is_some(), width - 2. * m);
            shelf = shelf.compact(compact).controls(picker);
        }
        let out =
            col()
                .key("detail-episodes")
                .w_full()
                .mt(if t.tv { space::S4 } else { space::S5 });
        if let Some(state) = load {
            if state.is_ok() {
                let placeholders = (0..lane.count(width - 2. * m)).map(|_| {
                    col()
                        .w(w)
                        .min_h(card_height(t, h))
                        .a11y_hidden()
                        .child(el().size(w, h).radius(radius::R3).fill(t.surface_2))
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
                            Button::new(tr("common.try_again"))
                                .build(t)
                                .key("episodes-retry")
                                .on_press(|s: &mut State, tx: &mut Tx| {
                                    if s.tv_mode() {
                                        super::tv::retry(s, tx);
                                    } else {
                                        online::retry_season(s);
                                    }
                                }),
                        ),
                ),
            };
        }

        if episodes.is_empty() {
            return out.child(shelf.build(t)).child(
                text(tr("detail.season_empty"))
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
        let x = ((w + gap) * selected.saturating_sub(1) as f32).round();
        shelf =
            shelf
                .paging(paging)
                .tiles(episodes.into_iter().enumerate().map(|(i, ep)| {
                    episode(s, t, ep, Some(&ep.id) == next.as_ref(), (lane.width(i), h))
                }));
        // The key is not on the shelf, because the control that changes the season is in there and
        // would lose the focus.
        out.child(shelf.build(t))
            .child(el().key(format!("season-{}", season.id)).on_mount(
                move |_: &mut State, tx: &mut Tx| {
                    tx.scroll_to_instant("detail-episode-list-row", x, 0.);
                },
            ))
    })
}

/// The seasons after the heading of the row, `room` points wide, with how many episodes there
/// are. `busy` is a season on its way.
fn picker(
    s: &State,
    t: &Theme,
    target: &Target,
    season: &Item,
    tally: &str,
    busy: bool,
    room: f32,
) -> El {
    let series = target.item;
    let seasons = s.catalog.seasons(&series.id);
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
    let picker = Segmented::new("detail-seasons", tr("detail.season"), &labels, selected)
        .on_select(move |s: &mut State, i, _tx: &mut Tx| {
            if let Some(id) = ids.get(i) {
                s.screens.detail.pick_season(&series_id, &route_id, id);
            }
        })
        .build(t);

    let mut controls = row()
        .key("detail-season-bar")
        .items_center()
        .min_w(0.)
        .shrink()
        .gap(space::S4);
    let room = room - 190.;
    if names.len() as f32 * 94. > room {
        controls = controls.child(row().w(room).scroll_x().child(picker));
    } else {
        controls = controls.child(picker);
    }
    if !tally.is_empty() && (names.len() as f32 * 94. + 165. <= room || busy) {
        controls = controls.child(
            text(tally.to_owned())
                .font(font::num(font::BODY))
                .color(t.fg_3)
                .key("detail-tally")
                .truncate()
                .shrink(),
        );
    }
    controls
}

fn episode(s: &State, t: &Theme, ep: &Item, current: bool, (w, h): (f32, f32)) -> El {
    let playable = ep.availability == Availability::Available;
    let (title, facts) = (self::title(ep), self::facts(ep));
    let picture = ep
        .still
        .as_ref()
        .map(|p| s.still(p))
        .unwrap_or_else(|| Picture::still(&ep.id));
    let key = self::key(&ep.id);
    let menu = Selection::episode(&ep.id, &key);
    let mut image = el()
        .size(w, h)
        .clip_rounded(radius::R3)
        .radius(radius::R3)
        .fill(t.surface_2)
        .child(picture.el(t, w, h).a11y_hidden());
    if playable {
        let played = ep.is_played();
        if !t.tv {
            image = image
                .child(on_hover(
                    el().absolute(0., 0.)
                        .size(w, h)
                        .center()
                        .fill(t.ink.alpha(0.23))
                        .child(play_button(t, false))
                        .a11y_hidden(),
                ))
                .child(on_hover(
                    menu.button(t)
                        .absolute(w - 34. - space::S2, h - 34. - space::S4),
                ));
        }
        if played {
            image = image.child(seen(t, &Mark::Watched).absolute(w - 24. - space::S2, space::S2));
        }
        if current && !played {
            let label = if ep.is_in_progress() {
                tr("detail.continue")
            } else {
                tr("common.next_up")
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
    let mut spoken = format!("{title}, {facts}");
    if playable && ep.is_played() {
        spoken = format!("{spoken}, {}", Mark::Watched.spoken());
    }
    let mut card = col()
        .key(key)
        .min_h(card_height(t, h))
        .w(w)
        .hover_group()
        .role("button")
        .label(spoken)
        .focusable(true)
        .radius(radius::R3);
    let card = if t.tv {
        let id = ep.id.clone();
        card.hover_motion(motion::SETTLE, motion::SETTLE)
            .child(on_remote(image, t))
            .children(super::tv::episode_words(
                t,
                &title,
                &facts,
                ep.overview.as_deref(),
            ))
            .on_focus_change(move |s: &mut State, on: bool, _: &mut Tx| {
                if on {
                    s.screens.detail.episode = Some(id.clone());
                }
            })
    } else {
        card = card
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
        kit::focus_ring(card, t)
    };
    if playable {
        let id = ep.id.clone();
        menu.context(card)
            .on_press(move |s: &mut State| s.go(Route::Player(id.clone())))
    } else {
        let message = if ep.availability == Availability::Upcoming {
            trf!("detail.not_out", when = ep.row_length(),)
        } else {
            tr("detail.episode_missing").to_owned()
        };
        // Without a file there is only its synopsis to open.
        let card = if t.tv && ep.overview.is_some() {
            menu.context(card)
        } else {
            card
        };
        card.on_press(move |s: &mut State, tx: &mut Tx| {
            s.toasts.push(Toast::new(message.clone()), tx)
        })
    }
}
