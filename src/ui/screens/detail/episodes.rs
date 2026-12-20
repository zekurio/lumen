//! A series' seasons and episodes, `.sc-seasons` and `.sc-eps`: the season picker with the
//! season's tally, the folded line for the watched run, and one row per episode.

use rune::{El, Tx, col, el, row, text};

use super::Target;
use super::actions;
use crate::app::{Route, State, online};
use crate::model::{Availability, Item, format};
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::font;
use crate::ui::kit::Button;
use crate::ui::kit::IconButton;
use crate::ui::kit::controls::Segmented;
use crate::ui::kit::overlay::Toast;
use crate::ui::kit::tile::{Lead, ListRow, Mark, folded, rows};
use crate::ui::{icons, picture::Picture};

pub fn section(s: &State, t: &Theme, target: &Target, width: f32, m: f32) -> El {
    let series = target.item;
    let seasons = s.catalog.seasons(&series.id);
    let mut out = col().key("detail-episodes").w_full().px(m).mt(28.0);
    let Some(season) = target.season else {
        return out.child(
            text("No episodes yet. They show here once the server has them.")
                .font(font::BODY)
                .color(t.fg_3),
        );
    };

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
    let picker = Segmented::new("detail-seasons", "Season", &labels, selected)
        .on_select(move |s: &mut State, i, _tx: &mut Tx| {
            if let Some(id) = ids.get(i) {
                s.screens.detail.pick_season(&series_id, &route_id, id);
            }
        })
        .build(t);

    let picker = if labels.len() as f32 * 96. > width - 2. * m {
        row().w_full().scroll_x().child(picker)
    } else {
        picker
    };
    let load = online::season_state(s, &season.id);
    let (total, watched) = s.catalog.season_tally(&season.id);
    let tally = text(match load {
        Some(Ok(())) => "Loading episodes…".to_owned(),
        Some(Err(_)) => String::new(),
        None => format::season_progress(total, watched),
    })
    .key("detail-tally")
    .font(font::num(font::SMALL))
    .color(t.fg_3);
    out = out.child(
        row()
            .key("detail-season-bar")
            .w_full()
            .flex_wrap()
            .items_center()
            .gaps(space::S2, space::S4)
            .mb(10.0)
            .child(picker)
            .child(tally),
    );
    match load {
        Some(Ok(())) => out,
        Some(Err(message)) => out.child(
            row()
                .key("episodes-error")
                .role("alert")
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
                    Button::new("Try again")
                        .build(t)
                        .key("episodes-retry")
                        .on_press(online::retry_season),
                ),
        ),
        None => out.child(list(s, t, series, season, width)),
    }
}

/// The rows of one season, with the watched run folded unless it was opened.
fn list(s: &State, t: &Theme, series: &Item, season: &Item, width: f32) -> El {
    let compact = width < size::COMPACT_BELOW;
    let episodes = s.catalog.episodes(&season.id);
    let next = s.catalog.play_id(series);
    let unfolded = s.screens.detail.unfolded.contains(&season.id);
    let fold = if unfolded {
        None
    } else {
        s.catalog.folded_watched(&season.id)
    };

    let mut items: Vec<(El, bool)> = Vec::new();
    if let Some((first, last)) = fold {
        let season_id = season.id.clone();
        let show = Button::new("Show")
            .quiet()
            .sm()
            .trailing(&icons::CHEVRON_DOWN)
            .build(t)
            .key("detail-fold-show")
            .expanded(false)
            .on_press(move |s: &mut State| {
                s.screens.detail.unfolded.insert(season_id.clone());
            });
        let line = format::folded_watched(first, last);
        let fold_row = if compact {
            // The kit's fold leaves room for a wide still. A compact row has a narrow one.
            row()
                .w_full()
                .gap(space::S4)
                .items_center()
                .px(space::S3)
                .py(space::S2)
                .child(el().w(22.0 + space::S4 + 112.0).a11y_hidden())
                .child(
                    text(line)
                        .font(font::SMALL)
                        .color(t.fg_3)
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(show)
        } else {
            folded(t, &line, show)
        };
        items.push((fold_row.key("detail-fold"), false));
    }
    for ep in episodes {
        let n = ep.episode_number.unwrap_or(0);
        if fold.is_some_and(|(first, last)| n >= first && n <= last) {
            continue;
        }
        let current = next.as_deref() == Some(ep.id.as_str());
        items.push((episode_row(t, ep, current, compact), current));
    }
    el().key("detail-episode-list")
        .w_full()
        .mx(-space::S3)
        .child(rows(t, items))
}

/// One episode as a row of the list. Pressing it plays the episode.
fn episode_row(t: &Theme, ep: &Item, current: bool, compact: bool) -> El {
    let upcoming = ep.availability != Availability::Available;
    let lead = if upcoming {
        Lead::Upcoming
    } else {
        Lead::Still(ep.still.clone().unwrap_or_else(|| Picture::still(&ep.id)))
    };
    let mark = if ep.is_played() {
        Some(Mark::Watched)
    } else if current && !ep.is_in_progress() {
        Some(Mark::label("Next up"))
    } else {
        None
    };
    let mut end = vec![ep.row_length()];
    end.extend(ep.row_date());
    let left = ep
        .remaining_seconds()
        .map(format::remaining)
        .filter(|_| ep.is_in_progress());
    let mut r = ListRow::new(&ep.title)
        .lead(lead)
        .synopsis(ep.overview_or_placeholder().to_owned())
        .end(end)
        .left(left)
        .progress(ep.progress())
        .mark(mark)
        .current(current)
        .compact(compact);
    if let Some(n) = ep.episode_number {
        r = r.number(n);
    }
    if !upcoming {
        let id = ep.id.clone();
        let played = ep.is_played();
        r = r.actions([IconButton::new(
            &icons::CHECK,
            if played {
                "Mark as unwatched"
            } else {
                "Mark as watched"
            },
        )
        .sm()
        .on(played)
        .build(t)
        .key(format!("detail-ep-watched-{}", ep.id))
        .on_press(move |s: &mut State, tx: &mut Tx| actions::toggle_episode(s, &id, tx))]);
    }
    let id = ep.id.clone();
    let row = r.build(t).key(format!("detail-ep-{}", ep.id));
    if upcoming {
        let message = if ep.availability == Availability::Upcoming {
            format!("This episode is not out yet. {}.", ep.row_length())
        } else {
            "This episode is missing from the library.".to_owned()
        };
        row.on_press(move |s: &mut State, tx: &mut Tx| {
            s.toasts.push(Toast::new(message.clone()), tx);
        })
    } else {
        row.on_press(move |s: &mut State| s.go(Route::Player(id.clone())))
    }
}
