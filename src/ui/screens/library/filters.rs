//! A library's filters in a window: the Filter button, the panel under it with everything there is
//! to pick, and a pill in the bar for each filter that is set. A television has them in its sheet.
//!
//! A filter with a list shows it in the panel's place, with the way back on top.

use rune::{Align, El, Key, KeyEvent, Side, Tx, col, el, icon, row, text};

use super::toolbar::{
    self, CHOICES, Choice, SCORE, SOURCE, TOGGLES, TOP_SCORE, pick_source, picked, source_entries,
    to_top, trigger_key,
};
use super::{Kept, edit, relist};
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::model::{Filter, Library};
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::kit::controls::{Chip, RangeSlider, Switch};
use crate::ui::kit::overlay::{self, Entry, Item, Menu, menu};
use crate::ui::kit::{self, Button};
use crate::ui::{font, icons};

/// The panel, as a menu.
pub(super) const FILTERS: &str = "library-filters";
/// How wide the panel and the lists in its place are.
const PANEL: f32 = 300.;
/// The line that takes every filter off.
const CLEAR: &str = "library-filters-clear";
/// The item of a list that leads back to the panel.
const BACK: &str = "back";

/// Whether the panel, or a list in its place, is open.
fn open(s: &State) -> bool {
    [FILTERS, SOURCE]
        .into_iter()
        .chain(CHOICES.iter().map(|c| c.menu))
        .any(|menu| s.menus.is(menu))
}

/// Opens the panel.
pub(super) fn button(s: &State, t: &Theme) -> El {
    let open = open(s);
    let mut button = Button::new(tr("library.filters"))
        .quiet()
        .icon(&icons::FILTER)
        .build(t)
        .key(trigger_key(FILTERS))
        .on_press(|s: &mut State| s.menus.toggle(FILTERS, &[]));
    if open {
        button = button.fill(t.surface_2);
    }
    menu::trigger(button, FILTERS, open)
}

/// The key of the pill for the filter `key` names.
fn pill_key(key: &str) -> String {
    format!("{key}-pill")
}

/// A filter that is set. A press takes it off.
fn pill(t: &Theme, key: &str, label: &str, off: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    Chip::new(label)
        .on(true)
        .trailing(&icons::X)
        .build(t)
        .key(pill_key(key))
        .label(trf!("library.remove", filter = label))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            off(s, tx);
            // The pill is gone.
            tx.focus(trigger_key(FILTERS), tx.by_keys());
        })
}

/// The filters that are set.
pub(super) fn pills(s: &State, t: &Theme, library: &Library, kept: &Kept) -> Vec<El> {
    let f = &kept.query.filter;
    let toggles = TOGGLES
        .iter()
        .filter(|toggle| (toggle.on)(f))
        .map(|toggle| {
            pill(t, toggle.key, (toggle.name)(), |s, tx| {
                flip(s, toggle.flip, tx)
            })
        });
    let choices = CHOICES.iter().filter_map(|choice| {
        let label = choice.label(f)?;
        Some(pill(t, choice.menu, &label, |s, tx| {
            (choice.pick)(s, toolbar::ANY, tx)
        }))
    });
    let library = picked(s, &library.id, kept).map(|lib| {
        pill(t, SOURCE, &lib.name, |s, tx| {
            pick_source(s, toolbar::ANY, tx)
        })
    });
    toggles.chain(choices).chain(library).collect()
}

fn flip(s: &mut State, flip: fn(&mut Filter), tx: &mut Tx) {
    edit(s, |kept| flip(&mut kept.query.filter));
    to_top(tx);
}

/// One line of the panel, with what is at its end.
fn line(t: &Theme, name: &str, end: El) -> El {
    let el = row()
        .w_full()
        .h(36.)
        .px(10.)
        .gap(space::S3)
        .items_center()
        .radius(radius::R2)
        .hover_fill(t.line_2)
        .hover_motion(motion::SNAP, motion::SNAP)
        .label(name.to_owned())
        .child(
            text(name.to_owned())
                .font(font::LABEL_M)
                .color(t.fg)
                .grow(1.)
                .a11y_hidden(),
        )
        .child(end.a11y_hidden());
    kit::focus_ring(el.focusable(true), t)
}

/// A line that leads to a list, with what is picked from it.
fn leads(t: &Theme, name: &str, value: Option<&str>, menu: &str) -> El {
    let end = row()
        .min_w(0.)
        .shrink()
        .gap(space::S1)
        .items_center()
        .child(
            text(value.unwrap_or(tr("library.any")).to_owned())
                .font(font::quiet(font::LABEL_M))
                .color(if value.is_some() {
                    t.accent_text
                } else {
                    t.fg_3
                })
                .min_w(0.)
                .shrink()
                .truncate(),
        )
        .child(icon(&icons::CHEVRON_RIGHT, 14.).color(t.fg_3));
    let line = line(t, name, end)
        .key(trigger_key(menu))
        .role("button")
        .label(trf!(
            "library.named",
            name,
            value = value.unwrap_or(tr("library.any"))
        ));
    menu::trigger(line, menu, false)
}

/// The scores in the panel itself, from the lowest to the best. All of them is no filter, which
/// also shows what has no score. Up and Down go to `before` and `after`, as from any other line.
fn scores(t: &Theme, choice: &Choice, f: &Filter, before: String, after: Option<String>) -> El {
    let value = (choice.value)(f);
    let (from, to) = f.score.unwrap_or((0, TOP_SCORE));
    let slider = RangeSlider {
        key: SCORE,
        label: choice.name(),
        ends: [tr("library.score_least"), tr("library.score_most")],
        values: [from, to].map(|tenths| f32::from(tenths) / 10.),
        range: [0., f32::from(TOP_SCORE) / 10.],
        step: 0.5,
    };
    let slider = slider.build(t, |s: &mut State, values, tx| {
        let [from, to] = values.map(|v| (v * 10.).round() as u8);
        edit(s, |kept| {
            kept.query.filter.score = ((from, to) != (0, TOP_SCORE)).then_some((from, to));
        });
        to_top(tx);
    });
    let head = row()
        .w_full()
        .gap(space::S3)
        .items_center()
        .a11y_hidden()
        .child(text(choice.name()).font(font::LABEL_M).color(t.fg).grow(1.))
        .child(
            text(value.as_deref().unwrap_or(tr("library.any")).to_owned())
                .font(font::num(font::quiet(font::LABEL_M)))
                .color(if value.is_some() {
                    t.accent_text
                } else {
                    t.fg_3
                }),
        );
    col()
        .w_full()
        .px(10.)
        .py(space::S2)
        .gap(space::S2)
        .child(head)
        .child(slider)
        .on_key(move |_: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            match (&ev.key, &after) {
                (Key::Up, _) => tx.focus(before.clone(), true),
                (Key::Down, Some(after)) => tx.focus(after.clone(), true),
                (Key::Down, None) => {}
                _ => return false,
            }
            true
        })
}

fn panel(s: &State, t: &Theme, library: &Library, kept: &Kept) -> El {
    let f = &kept.query.filter;
    let rule = || el().h(1.).mx(10.).my(space::S1).fill(t.line).a11y_hidden();
    let toggles = TOGGLES.iter().map(|toggle| {
        let (name, on) = ((toggle.name)(), (toggle.on)(f));
        line(t, name, Switch::new(on, name).face(t))
            .key(toggle.key)
            .role("switch")
            .checked(on)
            .on_press(|s: &mut State, tx: &mut Tx| flip(s, toggle.flip, tx))
    });
    let sources = s.catalog.parts(&library.id).next().is_some();
    let offered: Vec<&'static Choice> = CHOICES.iter().filter(|c| c.offered(s, f)).collect();
    let choices = offered.iter().enumerate().map(|(i, &choice)| {
        if choice.menu == SCORE {
            let before = i.checked_sub(1).map_or_else(
                || TOGGLES[TOGGLES.len() - 1].key.to_owned(),
                |i| trigger_key(offered[i].menu),
            );
            let after = offered.get(i + 1).map(|next| trigger_key(next.menu));
            let after = after
                .or_else(|| sources.then(|| trigger_key(SOURCE)))
                .or_else(|| kept.filtered().then(|| CLEAR.to_owned()));
            return scores(t, choice, f, before, after);
        }
        let value = (choice.value)(f);
        leads(t, choice.name(), value.as_deref(), choice.menu).on_press(|s: &mut State| {
            let entries = (choice.entries)(s);
            s.menus
                .show(choice.menu, &with_back(choice.name(), entries));
        })
    });
    let mut list = col()
        .w(PANEL - 2. * space::S1)
        .children(toggles)
        .child(rule())
        .children(choices);
    // Not every page has it. At the end it leaves the others where they are.
    if sources {
        let name = tr("common.library");
        let value = picked(s, &library.id, kept).map(|lib| lib.name.as_str());
        list = list.child(
            leads(t, name, value, SOURCE).on_press(move |s: &mut State| {
                let entries = source_entries(s);
                s.menus.show(SOURCE, &with_back(name, entries));
            }),
        );
    }
    if kept.filtered() {
        let words = tr("library.clear_filters");
        list = list
            .child(rule())
            .child(line(t, words, el()).key(CLEAR).role("button").on_press(
                |s: &mut State, tx: &mut Tx| {
                    relist(s, Kept::clear);
                    to_top(tx);
                    // The line goes away with the filters.
                    tx.focus(TOGGLES[0].key, tx.by_keys());
                },
            ));
    }
    let button = trigger_key(FILTERS);
    overlay::popover(
        t,
        &menu::surface_key(FILTERS),
        &button,
        tr("library.filters"),
        list,
        |s: &mut State| s.menus.close(),
    )
    .padding(space::S1)
    .scroll(rune::ScrollSpec::default())
    .anchored_fit(button, Side::Bottom, Align::End, space::S1 + 2.)
    .anchored_round()
}

/// The list in the panel's place: its heading leads back.
fn with_back(name: &str, mut entries: Vec<Entry>) -> Vec<Entry> {
    entries[0] = Item::new(BACK, name).icon(&icons::CHEVRON_LEFT).into();
    entries.insert(1, Entry::Separator);
    entries
}

/// Back to the panel, at the line the list came from.
fn back(s: &mut State, menu: &str, tx: &mut Tx) {
    s.menus.show(FILTERS, &[]);
    tx.focus_when_shown(trigger_key(menu), tx.by_keys());
}

fn list(
    s: &State,
    t: &Theme,
    menu: &'static str,
    name: &str,
    entries: Vec<Entry>,
    pick: fn(&mut State, &str, &mut Tx),
) -> Option<El> {
    let button = trigger_key(FILTERS);
    Menu::new(menu, &button, &with_back(name, entries))
        .label(name)
        .width(PANEL)
        .place(Side::Bottom, Align::End)
        .back(BACK)
        .build(
            t,
            &s.menus,
            |s: &mut State| &mut s.menus,
            move |s, id, tx| {
                if id != BACK {
                    pick(s, id, tx);
                }
                back(s, menu, tx);
            },
        )
}

/// The panel, or the list open in its place.
pub(super) fn overlay(s: &State, t: &Theme, library: &Library, kept: &Kept) -> Option<El> {
    if s.menus.is(FILTERS) {
        return Some(panel(s, t, library, kept));
    }
    if s.menus.is(SOURCE) {
        let entries = source_entries(s);
        return list(s, t, SOURCE, tr("common.library"), entries, pick_source);
    }
    let choice: &'static Choice = CHOICES.iter().find(|c| s.menus.is(c.menu))?;
    let entries = (choice.entries)(s);
    list(s, t, choice.menu, choice.name(), entries, choice.pick)
}
