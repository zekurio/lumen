//! Which seasons of a series to ask for. A request covers the seasons that have aired unless
//! the viewer says otherwise, so most of the time the first button is all it takes.

use std::collections::BTreeSet;

use rune::{El, Tx, col, el, icon, row, text};

use crate::app::State;
use crate::app::requests::{self, Media, SeasonChoice};
use crate::i18n::{tr, trf};
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::kit::{self, Button, overlay::surface, tv};
use crate::ui::{font, icons};

const PICKER: &str = "request-seasons";

pub struct Picker {
    id: i64,
    /// The element it was opened from.
    from: String,
    picked: BTreeSet<u32>,
    /// The viewer changed the choice, so the request names the seasons.
    touched: bool,
}

#[cfg(test)]
impl Picker {
    pub(super) fn numbers(&self) -> Vec<u32> {
        self.picked.iter().copied().collect()
    }
}

/// "Season 2", or "Seasons 1–3, 5".
pub(super) fn names(numbers: &[u32]) -> String {
    match numbers {
        [one] => trf!("item.season", number = one),
        _ => trf!("requests.seasons", numbers = ranges(numbers)),
    }
}

/// "1–3, 5"
fn ranges(numbers: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &n in numbers.iter().collect::<BTreeSet<_>>() {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == n => *end = n,
            _ => runs.push((n, n)),
        }
    }
    let runs: Vec<_> = runs
        .into_iter()
        .map(|(from, to)| match to - from {
            0 => from.to_string(),
            1 => format!("{from}, {to}"),
            _ => format!("{from}–{to}"),
        })
        .collect();
    runs.join(", ")
}

/// Asks for a series: at once when there is nothing to choose, else after the seasons are
/// chosen.
pub(super) fn request(s: &mut State, id: i64, from: &str) {
    if s.requests.status().season_requests_supported
        && s.requests.title(Media::Series, id).is_none()
    {
        s.screens.requests.waiting = Some((id, from.to_owned()));
        return;
    }
    let seasons = requests::seasons(s, id);
    let choosable = seasons.iter().filter(|c| c.choosable).count();
    if choosable < 2 && requests::seasons_optional(s, id) {
        requests::create(s, Media::Series, id, None);
        return;
    }
    s.screens.requests.picker = Some(Picker {
        id,
        from: from.to_owned(),
        picked: chosen(&seasons, |c| c.preselected),
        touched: false,
    });
}

/// Opens the picker with only season `number` chosen.
pub(super) fn request_one(s: &mut State, id: i64, number: u32, from: &str) {
    s.screens.requests.picker = Some(Picker {
        id,
        from: from.to_owned(),
        picked: BTreeSet::from([number]),
        touched: true,
    });
}

fn chosen(seasons: &[SeasonChoice], by: impl Fn(&SeasonChoice) -> bool) -> BTreeSet<u32> {
    seasons
        .iter()
        .filter(|c| c.choosable && by(c))
        .map(|c| c.number)
        .collect()
}

fn close(s: &mut State) {
    s.screens.requests.picker = None;
}

fn send(s: &mut State) {
    let Some(picker) = s.screens.requests.picker.take() else {
        return;
    };
    let leave = !picker.touched && requests::seasons_optional(s, picker.id);
    let seasons = (!leave).then(|| picker.picked.into_iter().collect());
    requests::create(s, Media::Series, picker.id, seasons);
}

fn change(s: &mut State, f: impl FnOnce(&mut BTreeSet<u32>)) {
    if let Some(picker) = &mut s.screens.requests.picker {
        f(&mut picker.picked);
        picker.touched = true;
    }
}

/// The choices that are quicker than going through a long list.
fn shortcuts(seasons: &[SeasonChoice]) -> Vec<(&'static str, &'static str, BTreeSet<u32>)> {
    let all = chosen(seasons, |_| true);
    let upcoming = chosen(seasons, |c| !c.aired);
    let latest: BTreeSet<_> = chosen(seasons, |c| c.aired)
        .pop_last()
        .into_iter()
        .collect();
    [
        ("all", tr("requests.all_seasons"), all),
        ("latest", tr("requests.latest_season"), latest),
        ("upcoming", tr("requests.upcoming_seasons"), upcoming),
    ]
    .into_iter()
    .filter(|(_, _, set)| !set.is_empty())
    .collect()
}

/// "2022 · 9 episodes"
pub(super) fn facts(season: &SeasonChoice) -> String {
    let year = season.air_date.map(|d| d.year.to_string());
    let episodes = match season.episodes {
        0 => None,
        1 => Some(tr("requests.one_episode").to_owned()),
        count => Some(trf!("requests.episodes", count)),
    };
    let facts: Vec<_> = [year, episodes].into_iter().flatten().collect();
    facts.join(" · ")
}

pub(super) fn picker(s: &State, t: &Theme, height: f32) -> Option<El> {
    let picker = s.screens.requests.picker.as_ref()?;
    let card = s.requests.card(Media::Series, picker.id)?;
    let seasons = requests::seasons(s, picker.id);
    let picked: Vec<u32> = picker.picked.iter().copied().collect();
    let whole = picked.is_empty() && !picker.touched && requests::seasons_optional(s, picker.id);
    let act = if whole {
        tr("requests.whole_series").to_owned()
    } else if picked.is_empty() {
        tr("requests.choose_season").to_owned()
    } else {
        trf!("requests.request_these", seasons = names(&picked))
    };
    let help = if whole {
        tr("requests.whole_series_help")
    } else if seasons.iter().any(|c| c.choosable && c.aired) {
        tr("requests.seasons_help")
    } else {
        tr("requests.upcoming_help")
    };
    let ready = whole || !picked.is_empty();
    let heading = trf!("requests.request_title", title = card.title);
    Some(if t.tv {
        sheet(t, picker, &heading, help, &act, ready, &seasons)
    } else {
        dialog(t, picker, &heading, help, &act, ready, &seasons, height)
    })
}

fn sheet(
    t: &Theme,
    picker: &Picker,
    heading: &str,
    help: &str,
    act: &str,
    ready: bool,
    seasons: &[SeasonChoice],
) -> El {
    let picked = &picker.picked;
    let send_line = tv::Line::new(act)
        .icon(&icons::REQUEST)
        .disabled(!ready)
        .build(t)
        .key("request-seasons-send");
    let mut list = tv::list("request-seasons-list").child(if ready {
        send_line.autofocus().on_press(send)
    } else {
        send_line
    });
    let shortcuts = shortcuts(seasons);
    if shortcuts.len() > 1 {
        for (key, label, set) in shortcuts {
            let on = *picked == set;
            list = list.child(
                tv::Line::new(label)
                    .slot(true)
                    .checked(on)
                    .build(t)
                    .key(format!("request-seasons-{key}"))
                    .on_press(move |s: &mut State| change(s, |p| *p = set.clone())),
            );
        }
    }
    list = list.child(tv::heading(t, tr("requests.season_list")));
    for season in seasons {
        let facts = facts(season);
        let on = picked.contains(&season.number);
        let mut line = tv::Line::new(&season.name)
            .detail(Some(facts.as_str()).filter(|f| !f.is_empty()))
            .value(season.note)
            .disabled(!season.choosable);
        if season.choosable {
            line = line.switch(on);
        }
        let line = line
            .build(t)
            .key(format!("request-season-{}", season.number));
        let number = season.number;
        list = list.child(if season.choosable {
            line.role("checkbox")
                .checked(on)
                .on_press(move |s: &mut State| toggle(s, number))
        } else {
            line
        });
    }
    let sheet = tv::Sheet {
        key: PICKER,
        title: heading,
        detail: Some(help),
        return_to: &picker.from,
    };
    tv::sheet(t, sheet, list, close)
}

fn toggle(s: &mut State, number: u32) {
    change(s, |picked| {
        if !picked.remove(&number) {
            picked.insert(number);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn dialog(
    t: &Theme,
    picker: &Picker,
    heading: &str,
    help: &str,
    act: &str,
    ready: bool,
    seasons: &[SeasonChoice],
    height: f32,
) -> El {
    let picked = &picker.picked;
    let mut quick = row().gap(space::S2).flex_wrap();
    let shortcuts = shortcuts(seasons);
    if shortcuts.len() > 1 {
        for (key, label, set) in shortcuts {
            quick = quick.child(
                Button::new(label)
                    .sm()
                    .build(t)
                    .key(format!("request-seasons-{key}"))
                    .on_press(move |s: &mut State| change(s, |p| *p = set.clone())),
            );
        }
    }
    let mut list = col().w_full().px(space::S3).gap(2.);
    for season in seasons {
        list = list.child(choice(t, season, picked.contains(&season.number)));
    }
    let send_button = Button::new(act)
        .primary()
        .disabled(!ready)
        .build(t)
        .key("request-seasons-send");
    let card = surface::pop(
        col()
            .w(480.)
            .max_w_full()
            .py(space::S5)
            .gap(space::S3)
            .radius(radius::R4)
            .fill(t.surface_2)
            .border(1., t.line_2)
            .child(
                col()
                    .px(space::S5)
                    .gap(space::S2)
                    .child(
                        text(heading.to_owned())
                            .font(font::HEAD_M)
                            .color(t.fg)
                            .wrap()
                            .role("heading"),
                    )
                    .child(text(help.to_owned()).font(font::BODY).color(t.fg_2).wrap())
                    .child(quick.mt(space::S1)),
            )
            .child(
                col()
                    .key("request-seasons-scroll")
                    .w_full()
                    .max_h((height - 340.).clamp(120., 420.))
                    .scroll(rune::ScrollSpec::default())
                    .child(list),
            )
            .child(
                row()
                    .w_full()
                    .px(space::S5)
                    .pt(space::S2)
                    .gap(space::S2)
                    .justify_end()
                    .child(
                        Button::new(tr("common.cancel"))
                            .build(t)
                            .key("request-seasons-close")
                            .on_press(close),
                    )
                    .child(if ready {
                        send_button.autofocus().on_press(send)
                    } else {
                        send_button
                    }),
            ),
        t,
    );
    surface::dialog(t, PICKER, &picker.from, card, close)
}

/// A season as a line with a box to tick.
fn choice(t: &Theme, season: &SeasonChoice, on: bool) -> El {
    let (fill, edge) = if on {
        (t.accent, t.accent)
    } else {
        (t.sunken, t.line_2)
    };
    let ink = if season.choosable { t.fg } else { t.fg_4 };
    let mut tick = el()
        .size(18., 18.)
        .center()
        .radius(radius::R1)
        .fill(fill)
        .border(1., edge)
        .a11y_hidden();
    if on {
        tick = tick.child(icon(&icons::CHECK, 14.).color(t.on_accent));
    }
    let number = season.number;
    let facts = facts(season);
    let mut line = row()
        .key(format!("request-season-{number}"))
        .w_full()
        .min_h(44.)
        .px(space::S3)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .role("checkbox")
        .label(season.name.clone())
        .description(facts.clone())
        .checked(on)
        .disabled(!season.choosable)
        .child(tick)
        .child(
            text(season.name.clone())
                .font(font::STRONG)
                .color(ink)
                .truncate()
                .shrink()
                .a11y_hidden(),
        )
        .child(
            text(facts)
                .font(font::num(font::BODY))
                .color(t.fg_3)
                .grow(1.)
                .truncate()
                .a11y_hidden(),
        );
    if let Some(note) = season.note {
        line = line.child(text(note).font(font::BODY).color(t.fg_3));
    }
    if !season.choosable {
        return line;
    }
    kit::focus_ring(
        line.focusable(true)
            .hover_fill(t.surface_3)
            .hover_motion(motion::SNAP, motion::SNAP),
        t,
    )
    .on_press(move |s: &mut State, _: &mut Tx| toggle(s, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasons_in_a_row_share_a_range() {
        assert_eq!(ranges(&[1, 2, 3, 5]), "1–3, 5");
        assert_eq!(ranges(&[5, 4, 1]), "1, 4, 5");
        assert_eq!(ranges(&[2]), "2");
    }
}
