//! The library bar, `.sc-lib-bar`: the name and count, the filter chips, the sort menu and the
//! grid or list switch. Wide windows set it on one line. Narrower ones put the chips on a
//! second line that scrolls sideways, so the bar never grows past two lines.

use crate::model::{SortByText, SortOrderText};
use rune::{Align, Cx, El, Side, Tx, col, row, text};

use super::{Kept, SCROLL, edit, here};
use crate::app::State;
use crate::i18n::{tr, trf};
use crate::model::{Library, LibraryKind, SortBy, SortOrder, format};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::Button;
use crate::ui::kit::controls::{Chip, Kbd, Segmented};
use crate::ui::kit::overlay::{Entry, Item, Lens, Menu, Open, menu};
use crate::ui::shell;
use crate::ui::{font, icons};

/// The sort menu.
pub const SORT: &str = "library-sort";
/// The genre chip's menu.
pub const GENRE: &str = "library-genre";
/// The year chip's menu.
pub const YEAR: &str = "library-year";

/// From this width the bar fits on one line.
const ONE_LINE_FROM: f32 = 1160.;

/// The key of the element that opens `menu`.
pub fn trigger_key(menu: &str) -> String {
    format!("{menu}-trigger")
}

/// The count shares the name’s baseline and uses tabular figures.
fn count_style() -> rune::TextStyle {
    rune::TextStyle {
        size: 16.,
        weight: 450.,
        line_height: 20.,
        ..font::num(font::BODY)
    }
}

/// What the library's items are called, for the spoken count.
pub(super) fn nouns(kind: &LibraryKind) -> (&'static str, &'static str) {
    match kind {
        LibraryKind::Movies => (tr("units.film"), tr("units.films")),
        LibraryKind::Series => (tr("units.one_series"), tr("units.series")),
        LibraryKind::Audiobooks => (tr("units.audiobook"), tr("units.audiobooks")),
        LibraryKind::Ebooks => (tr("units.book"), tr("units.books")),
        LibraryKind::Podcasts => (tr("units.podcast"), tr("units.podcasts")),
        _ => (tr("units.item"), tr("units.items")),
    }
}

/// The name and the count, `.sc-lib-title`.
pub(super) fn title(t: &Theme, library_name: &str, kind: &LibraryKind, count: u32) -> El {
    let (one, many) = nouns(kind);
    row()
        .key("library-title")
        .items_baseline()
        .min_w(0.)
        .shrink()
        .gap(10.0)
        .role("heading")
        .label(format!(
            "{library_name}, {}",
            format::count(count, one, many)
        ))
        .child(
            text(library_name.to_owned())
                .font(if t.tv { font::PANE } else { font::DISPLAY_S })
                .shrink()
                .min_w(0.)
                .truncate()
                .color(t.fg)
                .a11y_hidden(),
        )
        .child(
            text(format::thousands(count))
                .font(count_style())
                .color(t.fg_3)
                .a11y_hidden(),
        )
}

/// The name of a library with nothing in it, without the count or the controls.
pub fn heading(t: &Theme, library_name: &str, m: f32) -> El {
    row().w_full().pt(20.0).pb(18.0).px(m).child(
        text(library_name.to_owned())
            .font(font::DISPLAY_S)
            .truncate()
            .shrink()
            .color(t.fg)
            .role("heading"),
    )
}

/// The label of the year chip: "Year", "2010s" or "1998 to 2004".
pub(super) fn year_label(years: Option<(u16, u16)>) -> String {
    match years {
        None => tr("library.year").to_owned(),
        Some((a, b)) if a % 10 == 0 && b == a + 9 => trf!("library.decade", decade = a),
        Some((a, b)) => format::year_range(a, Some(b)),
    }
}

/// The names of the filters that are set, in the bar's order, for the empty state.
pub fn filter_names(kept: &Kept) -> Vec<String> {
    let f = &kept.query.filter;
    let mut out = Vec::new();
    if f.unwatched {
        out.push(tr("library.unwatched").to_owned());
    }
    if f.uhd {
        out.push("4K".to_owned());
    }
    if f.favourite {
        out.push(tr("common.favourites").to_owned());
    }
    if let Some(g) = &f.genre {
        out.push(g.clone());
    }
    if f.years.is_some() {
        out.push(year_label(f.years));
    }
    if let Some(text) = &f.text {
        out.push(format!("\u{201c}{text}\u{201d}"));
    }
    out
}

/// After the query changes the grid starts again at the top.
fn to_top(tx: &mut Tx) {
    tx.scroll_to_y(SCROLL, 0.0);
}

/// The filter chips.
fn chips(s: &State, t: &Theme, kept: &Kept) -> Vec<El> {
    let f = &kept.query.filter;
    let toggle = |label: &str, key: &str, on: bool, flip: fn(&mut Kept)| {
        Chip::new(label)
            .on(on)
            .build(t)
            .key(key.to_owned())
            .on_press(move |s: &mut State, tx: &mut Tx| {
                edit(s, flip);
                to_top(tx);
            })
    };
    let genre = Chip::new(f.genre.as_deref().unwrap_or(tr("library.genre")))
        .on(f.genre.is_some())
        .trailing(&icons::CHEVRON_DOWN)
        .build(t)
        .key(trigger_key(GENRE))
        .on_press(|s: &mut State| {
            let entries = genre_entries(s);
            s.menus.toggle(GENRE, &entries);
        });
    let years = year_label(f.years);
    let year = Chip::new(&years)
        .on(f.years.is_some())
        .trailing(&icons::CHEVRON_DOWN)
        .build(t)
        .key(trigger_key(YEAR))
        .on_press(|s: &mut State| {
            let entries = year_entries(s);
            s.menus.toggle(YEAR, &entries);
        });
    vec![
        toggle(
            tr("library.unwatched"),
            "library-unwatched",
            f.unwatched,
            |k| k.query.filter.unwatched ^= true,
        ),
        toggle("4K", "library-4k", f.uhd, |k| k.query.filter.uhd ^= true),
        toggle(
            tr("common.favourites"),
            "library-favourites",
            f.favourite,
            |k| k.query.filter.favourite ^= true,
        ),
        menu::trigger(genre, GENRE, s.menus.is(GENRE)),
        menu::trigger(year, YEAR, s.menus.is(YEAR)),
    ]
}

/// The sort button and the layout switch.
fn tools(s: &State, t: &Theme, kept: &Kept) -> El {
    let open = s.menus.is(SORT);
    let mut sort = Button::new(kept.query.sort.label())
        .quiet()
        .icon(&icons::SORT)
        .trailing(&icons::CHEVRON_DOWN)
        .build(t)
        .key(trigger_key(SORT))
        .on_press(|s: &mut State| {
            let entries = here(s)
                .map(|id| sort_entries(&s.screens.library.kept(id)))
                .unwrap_or_default();
            s.menus.toggle(SORT, &entries);
        });
    if open {
        sort = sort.fill(t.surface_2);
    }
    let layout = Segmented::new(
        "library-layout",
        tr("library.layout"),
        &[tr("library.grid"), tr("library.list")],
        usize::from(kept.list),
    )
    .icons(&[&icons::GRID, &icons::LIST])
    .tight(true)
    .on_select(|s: &mut State, i, _tx: &mut Tx| edit(s, |k| k.list = i == 1))
    .build(t);
    row()
        .gap(8.0)
        .items_center()
        .child(menu::trigger(sort, SORT, open))
        .child(layout)
}

/// Use only the gap the filters leave. The hints never move the controls
/// when focus changes, or replace the title on a narrow window.
fn shortcuts(t: &Theme, cx: &Cx<State>) -> El {
    const SLOT: &str = "library-shortcut-space";
    let slot = row().key(SLOT).w(0.).grow(1.).center().clip_x().inert();
    let Some(action) = cx.key_context_value("LibraryTitle") else {
        return slot;
    };
    if !cx
        .window_layout_with(SLOT, |rect| rect[2] >= 196.)
        .unwrap_or(false)
    {
        return slot;
    }
    let hint = |key: &str, action: &str| {
        row()
            .items_center()
            .gap(space::S2)
            .child(Kbd::new(key).build(t))
            .child(text(action.to_owned()).font(font::BODY).color(t.fg_2))
    };
    let mut hints = row()
        .key("library-shortcuts")
        .items_center()
        .gap(space::S4)
        .group_opacity(0., 1.)
        .group_focus_within("library-page")
        .child(hint("Enter", tr("library.details")));
    if action == "play" {
        hints = hints.child(hint("P", tr("common.play")).key("library-play-shortcut"));
    }
    slot.child(hints)
}

/// The whole bar, with a second row for filters in narrower windows.
pub fn bar(s: &State, t: &Theme, library: &Library, kept: &Kept, count: u32, cx: &Cx<State>) -> El {
    let w = shell::content_width(s, cx);
    let m = t.margin(w);
    let name = title(t, &library.name, &library.kind, count);
    if w >= ONE_LINE_FROM {
        return row()
            .key("library-bar")
            .w_full()
            .pt(20.0)
            .pb(18.0)
            .px(m)
            .gap(8.0)
            .items_center()
            .fill(t.bg)
            .child(name.mr(20.0))
            .children(chips(s, t, kept))
            .child(shortcuts(t, cx))
            .child(tools(s, t, kept));
    }
    let top = row()
        .w_full()
        .px(m)
        .gap(8.0)
        .items_center()
        .child(name)
        .child(shortcuts(t, cx))
        .child(tools(s, t, kept));
    // The chips scroll sideways under the name rather than wrap onto a third line.
    let chips = row().w_full().scroll_x().child(
        row()
            .px(m)
            .py(2.0)
            .gap(8.0)
            .items_center()
            .children(chips(s, t, kept)),
    );
    col()
        .key("library-bar")
        .w_full()
        .pt(16.0)
        .pb(12.0)
        .gap(12.0)
        .fill(t.bg)
        .child(top)
        .child(chips)
}

/// The sort menu's entries for what `kept` sorts by.
pub fn sort_entries(kept: &Kept) -> Vec<Entry> {
    let q = &kept.query;
    let mut out = vec![Entry::heading(tr("library.sort_by"))];
    for (i, by) in SortBy::ALL.iter().enumerate() {
        out.push(
            Item::new(format!("by-{i}"), by.label())
                .checked(q.sort == *by)
                .into(),
        );
    }
    if q.sort.has_order() {
        out.push(Entry::Separator);
        let first = q.sort.default_order();
        let second = match first {
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::Ascending,
        };
        for order in [first, second] {
            let id = match order {
                SortOrder::Ascending => "ascending",
                SortOrder::Descending => "descending",
            };
            out.push(
                Item::new(id, order.label(q.sort))
                    .checked(q.order == order)
                    .into(),
            );
        }
    }
    out
}

pub(super) fn pick_sort(s: &mut State, id: &str, tx: &mut Tx) {
    edit(s, |k| {
        let q = &mut k.query;
        match id {
            "ascending" => q.order = SortOrder::Ascending,
            "descending" => q.order = SortOrder::Descending,
            by => {
                let Some(by) = by
                    .strip_prefix("by-")
                    .and_then(|i| i.parse::<usize>().ok())
                    .and_then(|i| SortBy::ALL.get(i).copied())
                else {
                    return;
                };
                if by == SortBy::Random {
                    // Picking Random again deals a new shuffle.
                    q.seed = q.seed.wrapping_add(1);
                }
                q.sort = by;
                q.order = by.default_order();
            }
        }
    });
    to_top(tx);
}

/// The genre menu: any genre, then the library's genres.
pub(super) fn genre_entries(s: &State) -> Vec<Entry> {
    let Some(id) = here(s) else { return Vec::new() };
    let current = s.screens.library.kept(id).query.filter.genre;
    let mut out = vec![
        Entry::heading(tr("library.genre")),
        Item::new("any", tr("library.any_genre"))
            .checked(current.is_none())
            .into(),
    ];
    for g in s.catalog.genres(id) {
        out.push(
            Item::new(format!("g:{g}"), g)
                .checked(current.as_deref() == Some(g))
                .into(),
        );
    }
    out
}

pub(super) fn pick_genre(s: &mut State, id: &str, tx: &mut Tx) {
    let genre = id.strip_prefix("g:").map(str::to_owned);
    edit(s, |k| k.query.filter.genre = genre);
    to_top(tx);
}

/// The year menu: any year, then each decade the library spans, newest first.
pub(super) fn year_entries(s: &State) -> Vec<Entry> {
    let Some(id) = here(s) else { return Vec::new() };
    let current = s.screens.library.kept(id).query.filter.years;
    let mut out = vec![
        Entry::heading(tr("library.year")),
        Item::new("any", tr("library.any_year"))
            .checked(current.is_none())
            .into(),
    ];
    if let Some((lo, hi)) = s.catalog.year_span(id) {
        let mut d = hi / 10 * 10;
        while d >= lo / 10 * 10 {
            out.push(
                Item::new(format!("d:{d}"), trf!("library.decade", decade = d))
                    .checked(current == Some((d, d + 9)))
                    .into(),
            );
            if d < 10 {
                break;
            }
            d -= 10;
        }
    }
    out
}

pub(super) fn pick_year(s: &mut State, id: &str, tx: &mut Tx) {
    let years = id
        .strip_prefix("d:")
        .and_then(|d| d.parse::<u16>().ok())
        .map(|d| (d, d + 9));
    edit(s, |k| k.query.filter.years = years);
    to_top(tx);
}

/// Finds the menu state.
fn lens(s: &mut State) -> &mut Open {
    &mut s.menus
}

/// The open menu of the bar, if one is open.
pub fn menus(s: &State, t: &Theme, kept: &Kept) -> Vec<El> {
    let mut out = Vec::new();
    if s.menus.is(SORT) {
        let entries = sort_entries(kept);
        let trigger = trigger_key(SORT);
        out.extend(
            Menu::new(SORT, &trigger, &entries)
                .label(tr("library.sort_by"))
                .width(208.0)
                .place(Side::Bottom, Align::End)
                .build(t, &s.menus, lens as Lens<State, Open>, pick_sort),
        );
    }
    if s.menus.is(GENRE) {
        let entries = genre_entries(s);
        let trigger = trigger_key(GENRE);
        out.extend(
            Menu::new(GENRE, &trigger, &entries)
                .label(tr("library.genre"))
                .build(t, &s.menus, lens as Lens<State, Open>, pick_genre),
        );
    }
    if s.menus.is(YEAR) {
        let entries = year_entries(s);
        let trigger = trigger_key(YEAR);
        out.extend(
            Menu::new(YEAR, &trigger, &entries)
                .label(tr("library.year"))
                .build(t, &s.menus, lens as Lens<State, Open>, pick_year),
        );
    }
    out
}
