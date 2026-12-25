//! The library bar, `.sc-lib-bar`: the name and count, the filters that are set, and the buttons
//! for the filters, the sort order and the grid or list. It is one line on every page, whatever is
//! set, so nothing under it moves.

use crate::model::{SortByText, SortOrderText};
use rune::{Align, Cx, El, Side, Tx, row, text};

use super::{Kept, SCROLL, edit, filters, here, relist, shown};
use crate::app::{State, keys::Act};
use crate::i18n::{self, later, tr, trf};
use crate::model::{Filter, Library, LibraryKind, LibraryText, SortBy, SortOrder, Span, format};
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::kit::Button;
use crate::ui::kit::controls::{Kbd, Segmented};
use crate::ui::kit::overlay::{Entry, Item, Lens, Menu, Open, menu};
use crate::ui::shell;
use crate::ui::{font, icons};

/// The sort menu.
pub const SORT: &str = "library-sort";
/// The list of libraries, on a page that spans several.
pub const SOURCE: &str = "library-source";
/// The scores. A television picks from the list, and the panel has a slider.
pub(super) const SCORE: &str = "library-score";
/// The item that takes a pick back.
pub(super) const ANY: &str = "any";

/// A filter that is on or off.
pub(super) struct Toggle {
    pub key: &'static str,
    pub name: fn() -> &'static str,
    pub on: fn(&Filter) -> bool,
    pub flip: fn(&mut Filter),
}

/// The filters without a list, in order.
pub(super) const TOGGLES: [Toggle; 3] = [
    Toggle {
        key: "library-unwatched",
        name: || tr("library.unwatched"),
        on: |f| f.unwatched,
        flip: |f| f.unwatched ^= true,
    },
    Toggle {
        key: "library-4k",
        name: || "4K",
        on: |f| f.uhd,
        flip: |f| f.uhd ^= true,
    },
    Toggle {
        key: "library-favourites",
        name: || tr("common.favourites"),
        on: |f| f.favourite,
        flip: |f| f.favourite ^= true,
    },
];

/// A filter that picks one value from a list.
pub(super) struct Choice {
    /// Its menu, whose items this makes the ids of.
    pub menu: &'static str,
    /// The text key of its name.
    name: &'static str,
    /// The value by itself does not say what it is about.
    named: bool,
    /// What is picked.
    pub value: fn(&Filter) -> Option<String>,
    /// The heading, "any", and the values.
    pub entries: fn(&State) -> Vec<Entry>,
    pub pick: fn(&mut State, &str, &mut Tx),
}

/// The filters with a list, in order.
pub(super) const CHOICES: [Choice; 7] = [
    Choice {
        menu: "library-genre",
        name: later("library.genre"),
        named: false,
        value: |f| f.genre.clone(),
        entries: genre_entries,
        pick: |s, id, tx| pick(s, tx, |f| f.genre = value(id)),
    },
    Choice {
        menu: "library-year",
        name: later("library.year"),
        named: false,
        value: |f| f.years.map(year_label),
        entries: year_entries,
        pick: |s, id, tx| {
            let decade = value(id).and_then(|d| d.parse::<u16>().ok());
            pick(s, tx, |f| f.years = decade.map(|d| (d, d + 9)));
        },
    },
    Choice {
        menu: SCORE,
        name: later("library.score"),
        named: true,
        value: |f| f.score.map(score_label),
        entries: score_entries,
        pick: |s, id, tx| {
            let from = value(id).and_then(|n| n.parse().ok());
            pick(s, tx, |f| f.score = from.map(|from| (from, TOP_SCORE)));
        },
    },
    Choice {
        menu: "library-age",
        name: later("library.age"),
        named: false,
        value: |f| f.content_rating.clone(),
        entries: age_entries,
        pick: |s, id, tx| pick(s, tx, |f| f.content_rating = value(id)),
    },
    Choice {
        menu: "library-original",
        name: later("library.original"),
        named: true,
        value: |f| f.original_language.as_deref().map(format::language_tag),
        entries: original_entries,
        pick: |s, id, tx| pick(s, tx, |f| f.original_language = value(id)),
    },
    Choice {
        menu: "library-audio",
        name: later("library.audio"),
        named: true,
        value: |f| f.audio.as_deref().map(tags_name),
        entries: audio_entries,
        pick: |s, id, tx| {
            relist(s, |kept| kept.query.filter.audio = value(id));
            to_top(tx);
        },
    },
    Choice {
        menu: "library-subtitles",
        name: later("library.subtitles"),
        named: true,
        value: |f| f.subtitles.as_deref().map(tags_name),
        entries: subtitle_entries,
        pick: |s, id, tx| {
            relist(s, |kept| kept.query.filter.subtitles = value(id));
            to_top(tx);
        },
    },
];

impl Choice {
    pub fn name(&self) -> &'static str {
        tr(self.name)
    }

    /// What the bar says once something is picked.
    pub fn label(&self, f: &Filter) -> Option<String> {
        let value = (self.value)(f)?;
        Some(if self.named {
            trf!("library.named", name = self.name(), value)
        } else {
            value
        })
    }

    /// Whether there is something to pick, or something picked to take back.
    pub fn offered(&self, s: &State, f: &Filter) -> bool {
        (self.value)(f).is_some() || (self.entries)(s).len() > 2
    }
}

/// The value an item of a [`Choice`] stands for. "Any" has none.
fn value(id: &str) -> Option<String> {
    id.strip_prefix("v:").map(str::to_owned)
}

fn pick(s: &mut State, tx: &mut Tx, f: impl FnOnce(&mut Filter)) {
    edit(s, |kept| f(&mut kept.query.filter));
    to_top(tx);
}

/// The key of the element that opens `menu`.
pub fn trigger_key(menu: &str) -> String {
    format!("{menu}-trigger")
}

/// The count shares the name’s baseline and uses tabular figures.
fn count_style() -> rune::TextStyle {
    font::num(font::BODY_L).lh(20.)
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
    row().w_full().pt(16.0).pb(12.0).px(m).child(
        text(library_name.to_owned())
            .font(font::DISPLAY_S)
            .truncate()
            .shrink()
            .color(t.fg)
            .role("heading"),
    )
}

/// A range of years: "2010s" or "1998 to 2004".
fn year_label((from, to): (u16, u16)) -> String {
    if from % 10 == 0 && to == from + 9 {
        trf!("library.decade", decade = from)
    } else {
        format::year_range(from, Some(to))
    }
}

/// The best score, in tenths.
pub(super) const TOP_SCORE: u8 = 100;

/// A score in tenths: "7" or "6.5".
pub(super) fn score_name(tenths: u8) -> String {
    i18n::decimal(f32::from(tenths) / 10.)
}

/// A range of scores: "6.5 to 8".
fn score_label((from, to): (u8, u8)) -> String {
    trf!(
        "library.score_range",
        from = score_name(from),
        to = score_name(to)
    )
}

/// The names of the filters that are set, in order, for the empty state.
pub fn filter_names(kept: &Kept) -> Vec<String> {
    let f = &kept.query.filter;
    let toggles = TOGGLES.iter().filter(|toggle| (toggle.on)(f));
    let mut out: Vec<String> = toggles.map(|toggle| (toggle.name)().to_owned()).collect();
    out.extend(CHOICES.iter().filter_map(|choice| choice.label(f)));
    if let Some(text) = &f.text {
        out.push(format!("\u{201c}{text}\u{201d}"));
    }
    out
}

/// After the query changes the grid starts again at the top.
pub(super) fn to_top(tx: &mut Tx) {
    tx.scroll_to_y(SCROLL, 0.0);
}

/// The library the page is narrowed to.
pub(super) fn picked<'a>(s: &'a State, id: &str, kept: &Kept) -> Option<&'a Library> {
    s.catalog.library(&Span::part(id, kept.library.as_deref()?))
}

/// The filter and sort buttons and the layout switch.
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
        .child(filters::button(s, t))
        .child(menu::trigger(sort, SORT, open))
        .child(layout)
}

/// Use only the gap the bar leaves. The hints never move the controls
/// when focus changes, or replace the title on a narrow window.
fn shortcuts(s: &State, t: &Theme, cx: &Cx<State>) -> El {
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
    if action == "play"
        && let Some(keys) = s.connection.keys_label(Act::PlayTitle)
    {
        hints = hints.child(hint(&keys, tr("common.play")).key("library-play-shortcut"));
    }
    slot.child(hints)
}

/// The whole bar.
pub fn bar(s: &State, t: &Theme, library: &Library, kept: &Kept, count: u32, cx: &Cx<State>) -> El {
    let w = shell::content_width(s, cx);
    let m = t.margin(w);
    let mut bar = row()
        .key("library-bar")
        .w_full()
        .h(16. + size::CONTROL + 12.)
        .pt(16.0)
        .pb(12.0)
        .px(m)
        .gap(8.0)
        .items_center()
        .fill(t.bg)
        .child(title(t, library.label(), &library.kind, count));
    let pills = filters::pills(s, t, library, kept);
    if !pills.is_empty() {
        // They give up their room first, and scroll sideways then. The padding is for the ring.
        bar = bar.child(
            row()
                .key("library-pills")
                .min_w(0.)
                .shrink_by(1000.)
                .ml(space::S2)
                .scroll_x()
                .child(row().padding(2.).gap(6.).items_center().children(pills)),
        );
    }
    bar.child(shortcuts(s, t, cx)).child(tools(s, t, kept))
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

/// The library menu: all of them, then each one, in the server's order.
pub(super) fn source_entries(s: &State) -> Vec<Entry> {
    let Some(id) = here(s) else { return Vec::new() };
    let current = s.screens.library.kept(id).library;
    let mut out = vec![
        Entry::heading(tr("common.library")),
        Item::new(ANY, tr("library.any_library"))
            .checked(current.is_none())
            .into(),
    ];
    for part in s.catalog.parts(id) {
        let library = Span::parse(&part.id).and_then(|span| span.library);
        out.push(
            Item::new(
                format!("l:{}", library.unwrap_or_default()),
                part.name.clone(),
            )
            .checked(current.as_deref() == library)
            .into(),
        );
    }
    out
}

pub(super) fn pick_source(s: &mut State, id: &str, tx: &mut Tx) {
    super::pick_library(s, id.strip_prefix("l:").map(str::to_owned));
    to_top(tx);
}

/// The entries of a [`Choice`]: its name, `any`, and the values with their labels.
fn entries(
    name: &str,
    any: &str,
    current: Option<&str>,
    values: impl IntoIterator<Item = (String, String)>,
) -> Vec<Entry> {
    let mut out = vec![
        Entry::heading(name),
        Item::new(ANY, any).checked(current.is_none()).into(),
    ];
    out.extend(values.into_iter().map(|(value, label)| {
        let on = current == Some(&value);
        Item::new(format!("v:{value}"), label).checked(on).into()
    }));
    out
}

/// What the open page filters by.
fn filter(s: &State) -> Filter {
    here(s).map_or_else(Filter::default, |id| {
        s.screens.library.kept(id).query.filter
    })
}

fn genre_entries(s: &State) -> Vec<Entry> {
    let list = shown(s).unwrap_or_default();
    let genres = s.catalog.genres(&list).into_iter();
    entries(
        tr("library.genre"),
        tr("library.any_genre"),
        filter(s).genre.as_deref(),
        genres.map(|g| (g.to_owned(), g.to_owned())),
    )
}

/// Each decade the library spans, newest first.
fn year_entries(s: &State) -> Vec<Entry> {
    let span = s.catalog.year_span(&shown(s).unwrap_or_default());
    let decades = span.into_iter().flat_map(|(first, last)| {
        (first / 10..=last / 10)
            .rev()
            .map(|d| (d * 10).to_string())
            .map(|d| (d.clone(), trf!("library.decade", decade = d)))
    });
    let current = filter(s).years.map(|(from, _)| from.to_string());
    entries(
        tr("library.year"),
        tr("library.any_year"),
        current.as_deref(),
        decades,
    )
}

fn score_entries(s: &State) -> Vec<Entry> {
    let current = filter(s).score.filter(|(_, to)| *to == TOP_SCORE);
    let current = current.map(|(from, _)| from.to_string());
    let scores = (5..=9)
        .rev()
        .map(|n| (n * 10, score_label((n * 10, TOP_SCORE))))
        .map(|(from, label)| (from.to_string(), label));
    entries(
        tr("library.score"),
        tr("library.any"),
        current.as_deref(),
        scores,
    )
}

fn age_entries(s: &State) -> Vec<Entry> {
    let list = shown(s).unwrap_or_default();
    let ages = s.catalog.content_ratings(&list).into_iter();
    entries(
        tr("library.age"),
        tr("library.any"),
        filter(s).content_rating.as_deref(),
        ages.map(|age| (age.to_owned(), age.to_owned())),
    )
}

fn original_entries(s: &State) -> Vec<Entry> {
    let list = shown(s).unwrap_or_default();
    entries(
        tr("library.original"),
        tr("library.any"),
        filter(s).original_language.as_deref(),
        languages(s.catalog.original_languages(&list)),
    )
}

fn audio_entries(s: &State) -> Vec<Entry> {
    let found = here(s).and_then(|id| s.online.languages.get(id));
    let tags = found.map_or(&[][..], |found| &found.audio);
    entries(
        tr("library.audio"),
        tr("library.any"),
        filter(s).audio.as_deref(),
        languages(tags.iter().map(String::as_str)),
    )
}

fn subtitle_entries(s: &State) -> Vec<Entry> {
    let found = here(s).and_then(|id| s.online.languages.get(id));
    let tags = found.map_or(&[][..], |found| &found.subtitles);
    entries(
        tr("library.subtitles"),
        tr("library.any"),
        filter(s).subtitles.as_deref(),
        languages(tags.iter().map(String::as_str)),
    )
}

/// Languages to pick from, the window's own first and the others by name. Tags that mean the
/// same language are one value, with commas between them.
fn languages<'a>(tags: impl IntoIterator<Item = &'a str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for tag in tags {
        // Not a language, or none that is known.
        if matches!(tag, "" | "xx" | "und" | "zxx" | "mul" | "mis") {
            continue;
        }
        let name = format::language_tag(tag);
        match out.iter_mut().find(|(_, other)| *other == name) {
            Some((tags, _)) => {
                tags.push(',');
                tags.push_str(tag);
            }
            None => out.push((tag.to_owned(), name)),
        }
    }
    let own = format::language(i18n::code()).to_owned();
    out.sort_by_cached_key(|(_, name)| (*name != own, name.to_lowercase()));
    out
}

/// The language a value of [`languages`] stands for.
fn tags_name(tags: &str) -> String {
    format::language_tag(tags.split(',').next().unwrap_or(tags))
}

/// Finds the menu state.
fn lens(s: &mut State) -> &mut Open {
    &mut s.menus
}

/// The open menu of the bar, if one is open.
pub fn menus(s: &State, t: &Theme, library: &Library, kept: &Kept) -> Vec<El> {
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
    out.extend(filters::overlay(s, t, library, kept));
    out
}
