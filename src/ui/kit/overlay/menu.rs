//! The menu, `.k-menu`: a raised list of actions or choices that opens next to its trigger.
//!
//! Menus take their items as data and report the chosen item's id to one handler. Which menu
//! is open and which item is highlighted live in [`Open`], which the app keeps in its state.

use std::rc::Rc;

use rune::{
    Align, Color, El, HasPopup, Icon, Key, KeyEvent, ScrollSpec, Side, Tx, col, el, icon, row, text,
};

use super::{Lens, keycap, surface};

use crate::theme::{
    Theme,
    tok::{motion, radius, size, space},
};
use crate::ui::{font, icons, kit::tv};

/// What the trailing part of a menu item shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum End {
    #[default]
    None,
    /// A keyboard shortcut, drawn as key caps: `["Ctrl", "K"]`.
    Keys(Vec<String>),
    /// A short quiet word, such as a subtitle format: "SRT".
    Hint(String),
    /// A chevron: the item opens more.
    More,
}

/// One action or choice in a menu.
#[derive(Clone, Debug)]
pub struct Item {
    /// What the handler receives when this item is chosen.
    pub id: String,
    pub label: String,
    pub icon: Option<&'static Icon>,
    pub end: End,
    /// `Some` for a choice among others. `Some(true)` is the current one and shows a check.
    pub checked: Option<bool>,
    pub disabled: bool,
    /// Removes or forgets something. Drawn in the danger colour with its icon.
    pub danger: bool,
}

impl Item {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Item {
            id: id.into(),
            label: label.into(),
            icon: None,
            end: End::None,
            checked: None,
            disabled: false,
            danger: false,
        }
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A shortcut shown as key caps after the label.
    pub fn keys<S: Into<String>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.end = End::Keys(keys.into_iter().map(Into::into).collect());
        self
    }

    /// A quiet word after the label.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.end = End::Hint(hint.into());
        self
    }

    /// A chevron after the label, for an item that leads on.
    pub fn more(mut self) -> Self {
        self.end = End::More;
        self
    }

    /// The item is one of several choices. `on` marks the current one with a check.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A destructive action. Give it an icon: with a red accent, colour alone does not tell it
    /// apart.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// A row of a menu.
#[derive(Clone, Debug)]
pub enum Entry {
    Item(Item),
    /// A hairline between groups.
    Separator,
    /// A small heading over a group, such as "Sort by".
    Heading(String),
}

impl Entry {
    pub fn heading(label: impl Into<String>) -> Self {
        Entry::Heading(label.into())
    }

    fn enabled_item(&self) -> Option<&Item> {
        match self {
            Entry::Item(item) if !item.disabled => Some(item),
            _ => None,
        }
    }
}

impl From<Item> for Entry {
    fn from(item: Item) -> Self {
        Entry::Item(item)
    }
}

/// Which menu is open and which of its items is highlighted. The app keeps one in its state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Open {
    /// The key of the open menu.
    pub menu: Option<String>,
    /// Index into the open menu's entries.
    pub highlight: Option<usize>,
    /// Where a context menu opens, in window points. `None` opens it next to its trigger.
    pub at: Option<[f32; 2]>,
}

impl Open {
    pub fn is(&self, menu: &str) -> bool {
        self.menu.as_deref() == Some(menu)
    }

    /// Opens `menu` with its current choice highlighted, or its first item that can be chosen.
    pub fn show(&mut self, menu: &str, entries: &[Entry]) {
        self.menu = Some(menu.to_owned());
        self.at = None;
        self.highlight = entries
            .iter()
            .position(|e| e.enabled_item().is_some_and(|i| i.checked == Some(true)))
            .or_else(|| first(entries));
    }

    /// Opens `menu` at a point, as a context menu does.
    pub fn show_at(&mut self, menu: &str, entries: &[Entry], at: [f32; 2]) {
        self.show(menu, entries);
        self.at = Some(at);
    }

    /// Opens `menu`, or closes it when it is already open.
    pub fn toggle(&mut self, menu: &str, entries: &[Entry]) {
        if self.is(menu) {
            self.close();
        } else {
            self.show(menu, entries);
        }
    }

    pub fn close(&mut self) {
        *self = Open::default();
    }
}

fn first(entries: &[Entry]) -> Option<usize> {
    entries.iter().position(|e| e.enabled_item().is_some())
}

fn last(entries: &[Entry]) -> Option<usize> {
    entries.iter().rposition(|e| e.enabled_item().is_some())
}

/// The next item that can be chosen after `from`, `step` 1 or -1, wrapping around.
fn step(entries: &[Entry], from: Option<usize>, step: isize) -> Option<usize> {
    let n = entries.len() as isize;
    if n == 0 {
        return None;
    }
    let start = match from {
        Some(i) => i as isize,
        None if step > 0 => -1,
        None => n,
    };
    (1..=n)
        .map(|k| (start + step * k).rem_euclid(n) as usize)
        .find(|&i| entries[i].enabled_item().is_some())
}

/// The next item after `from` whose label starts with `c`, wrapping around.
fn typeahead(entries: &[Entry], from: Option<usize>, c: char) -> Option<usize> {
    let n = entries.len();
    let start = from.map_or(0, |i| i + 1);
    let c = c.to_lowercase().next().unwrap_or(c);
    (0..n).map(|k| (start + k) % n).find(|&i| {
        entries[i].enabled_item().is_some_and(|item| {
            item.label
                .chars()
                .next()
                .and_then(|f| f.to_lowercase().next())
                == Some(c)
        })
    })
}

/// The element key of the item `id` in the menu keyed `menu`.
pub fn item_key(menu: &str, id: &str) -> String {
    format!("{menu}-item-{id}")
}

/// The element key of the open surface of the menu keyed `menu`.
pub fn surface_key(menu: &str) -> String {
    format!("{menu}-menu")
}

const ROW_HEIGHT: f32 = size::CONTROL;
const PADDING: f32 = radius::R4 - radius::R3;
const RULE_HEIGHT: f32 = 1.;

/// Space for a desktop action menu before any compact labels wrap.
pub fn height(entries: &[Entry]) -> f32 {
    let rows = entries.iter().map(|entry| match entry {
        Entry::Separator => RULE_HEIGHT + 2. * space::S1,
        _ => ROW_HEIGHT,
    });
    2. * PADDING + rows.sum::<f32>()
}

/// Marks `trigger` as the button that opens the menu keyed `menu`, for assistive technology.
pub fn trigger(trigger: El, menu: &str, open: bool) -> El {
    trigger
        .has_popup(HasPopup::Menu)
        .expanded(open)
        .controls(surface_key(menu))
}

/// A menu's colours.
struct Look {
    fill: Color,
    edge: Color,
    ink: Color,
    icon: Color,
    quiet: Color,
    on: Color,
    hover: Color,
    off: Color,
    danger: Color,
    line: Color,
}

fn look(t: &Theme, on_art: bool) -> Look {
    if on_art {
        // Over a picture the menu is a pane of night, whatever the theme.
        let pane = |a: f32| Color::WHITE.alpha(a);
        return Look {
            fill: t.scrim,
            edge: pane(0.12),
            ink: t.on_ink,
            icon: t.on_ink_2,
            quiet: t.on_ink_2,
            on: t.on_ink,
            hover: pane(0.16),
            off: pane(0.36),
            danger: t.danger,
            line: pane(0.12),
        };
    }
    Look {
        fill: t.surface_1,
        edge: t.line,
        ink: t.fg,
        icon: t.fg_2,
        quiet: t.fg_3,
        on: t.accent_text,
        hover: t.line,
        off: t.fg_4,
        danger: t.danger,
        line: t.line,
    }
}

/// A menu. Draw it open in place with [`Menu::surface`], or let it float next to its trigger
/// with [`Menu::build`].
#[must_use]
pub struct Menu<'a> {
    key: &'a str,
    anchor: &'a str,
    entries: &'a [Entry],
    label: &'a str,
    subject: Option<&'a str>,
    under: Option<&'a str>,
    back: Option<&'a str>,
    stays: bool,
    on_art: bool,
    width: Option<f32>,
    side: Side,
    align: Align,
}

impl<'a> Menu<'a> {
    /// The menu keyed `key`, opened by the element keyed `anchor`.
    pub fn new(key: &'a str, anchor: &'a str, entries: &'a [Entry]) -> Self {
        Menu {
            key,
            anchor,
            entries,
            label: "",
            subject: None,
            under: None,
            back: None,
            stays: false,
            on_art: false,
            width: None,
            side: Side::Bottom,
            align: Align::Start,
        }
    }

    /// What assistive technology calls the menu, and the heading of its sheet on a television.
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// What the menu acts on, such as a film's title. A sheet leads with it, because it covers
    /// the thing the menu would otherwise hang from.
    pub fn subject(mut self, subject: &'a str) -> Self {
        self.subject = Some(subject).filter(|s| !s.is_empty());
        self
    }

    /// On a television, the menu whose line opened this one. Keep drawing it: this one's sheet
    /// covers it, and Back and Left return to that line.
    pub fn under(mut self, menu: &'a str) -> Self {
        self.under = Some(menu);
        self
    }

    /// The item that leads back to where the menu came from. Escape and Left choose it too.
    pub fn back(mut self, item: &'a str) -> Self {
        self.back = Some(item);
        self
    }

    /// The sheet stays open after a choice, for a list of filters. A menu next to its trigger
    /// closes either way.
    pub fn stays(mut self, stays: bool) -> Self {
        self.stays = stays;
        self
    }

    /// The menu floats over artwork, in the player, and takes the night colours.
    pub fn on_art(mut self, on_art: bool) -> Self {
        self.on_art = on_art;
        self
    }

    /// A fixed width. Without one the menu is at least 200 points and fits its items.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// The side of the trigger it opens on and how it lines up. It flips when it would leave
    /// the window. Under the trigger, start-aligned by default.
    pub fn place(mut self, side: Side, align: Align) -> Self {
        self.side = side;
        self.align = align;
        self
    }

    /// The menu drawn open, with `highlight` highlighted, and without behaviour. For still
    /// renders and the gallery.
    pub fn surface(&self, t: &Theme, highlight: Option<usize>) -> El {
        self.draw::<()>(t, highlight, None)
    }

    /// The open menu as an overlay next to its anchor, or `None` while it is closed. Put it in
    /// the overlay layer at the end of the root view. `lens` finds the [`Open`] in the state,
    /// and `on_pick` receives the id of the chosen item after the menu closes.
    pub fn build<S: 'static>(
        self,
        t: &Theme,
        open: &Open,
        lens: Lens<S, Open>,
        on_pick: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Option<El> {
        if !open.is(self.key) {
            return None;
        }
        let wiring = Wiring {
            menu: self.key.to_owned(),
            lens,
            entries: Rc::new(self.entries.to_vec()),
            pick: Rc::new(on_pick),
            stays: self.stays && t.tv,
            back: self.back.map(str::to_owned),
        };
        if t.tv {
            return Some(self.sheet(t, open.highlight, &wiring));
        }
        let keys = wiring.clone();
        let surface = self
            .draw(t, open.highlight, Some(&wiring))
            .modal(true, move |s: &mut S| lens(s).close())
            .focus_return(self.anchor)
            .on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys.key(s, ev, tx));
        let gap = space::S2;
        // The `_fit` forms keep the menu inside the window: it goes to the side with more room
        // and is at most that room long. Its items then scroll.
        Some(match open.at {
            Some([x, y]) => surface
                .anchored_rect_fit([x, y, 0.0, 0.0], Side::Bottom, Align::Start, 0.0)
                .anchored_scope(self.anchor),
            None => surface
                .anchored_fit(self.anchor, self.side, self.align, gap)
                .anchored_round(),
        })
    }

    /// The menu on a television: a sheet with a line for every item. Focus is the highlight, so
    /// the arrows move the one thing the viewer sees.
    fn sheet<S: 'static>(&self, t: &Theme, highlight: Option<usize>, wiring: &Wiring<S>) -> El {
        let slot = self
            .entries
            .iter()
            .any(|e| matches!(e, Entry::Item(i) if i.icon.is_some()));
        let mut list = tv::list(&format!("{}-list", self.key)).role("menu");
        for (i, entry) in self.entries.iter().enumerate() {
            list = list.child(match entry {
                Entry::Separator => el()
                    .h(1.)
                    .mx(space::S4)
                    .my(space::S2)
                    .fill(t.line)
                    .a11y_hidden(),
                Entry::Heading(words) => tv::heading(t, words),
                Entry::Item(item) => {
                    let mut line = tv::Line::new(&item.label)
                        .icon(item.icon)
                        .slot(slot)
                        .danger(item.danger)
                        .disabled(item.disabled)
                        .checked(item.checked == Some(true));
                    match &item.end {
                        End::Hint(hint) => line = line.value(hint.as_str()),
                        End::More => line = line.more(),
                        End::Keys(_) | End::None => {}
                    }
                    let mut line = line.build(t).key(item_key(self.key, &item.id)).role(
                        if item.checked.is_some() {
                            "menuitemradio"
                        } else {
                            "menuitem"
                        },
                    );
                    if let Some(on) = item.checked {
                        line = line.checked(on);
                    }
                    if highlight == Some(i) {
                        line = line.autofocus();
                    }
                    if item.disabled {
                        line
                    } else {
                        let (pick, id) = (wiring.clone(), item.id.clone());
                        line.on_press(move |s: &mut S, tx: &mut Tx| pick.pick(s, &id, tx))
                    }
                }
            });
        }
        let lens = wiring.lens;
        let under = self.under.map(str::to_owned);
        let sheet = tv::sheet(
            t,
            tv::Sheet {
                key: &surface_key(self.key),
                title: self.subject.unwrap_or(self.label),
                detail: self.subject.map(|_| self.label).filter(|l| !l.is_empty()),
                return_to: self.anchor,
            },
            list,
            move |s: &mut S| match &under {
                Some(menu) => lens(s).show(menu, &[]),
                None => lens(s).close(),
            },
        );
        // The sheet below has dimmed the page already.
        if self.under.is_some() {
            sheet.fill(t.scrim.alpha(0.))
        } else {
            sheet
        }
    }

    fn draw<S: 'static>(
        &self,
        t: &Theme,
        highlight: Option<usize>,
        wiring: Option<&Wiring<S>>,
    ) -> El {
        let look = look(t, self.on_art);
        // Every item keeps a column for an icon or check when any item has one.
        let slot = self
            .entries
            .iter()
            .any(|e| matches!(e, Entry::Item(i) if i.icon.is_some() || i.checked.is_some()));
        let mut body = col()
            .key(surface_key(self.key))
            .role("menu")
            .label(self.label)
            .padding(PADDING)
            .radius(radius::R4)
            .fill(look.fill)
            .border(1.0, look.edge);
        body = match self.width {
            Some(w) => body.w(w),
            None => body.min_w(200.0),
        };
        if self.on_art {
            body = body.backdrop_blur(20.0);
        }
        // The live menu scrolls when the window is too short for it. The still for the gallery
        // sits in the page's flow and keeps its full height.
        if wiring.is_some() {
            body = body.scroll(ScrollSpec::default());
        }
        body = surface::pop(body, t);
        body.children(self.entries.iter().enumerate().map(|(i, entry)| {
            match entry {
                Entry::Item(item) => {
                    self.item(t, &look, item, i, highlight == Some(i), slot, wiring)
                }
                Entry::Separator => el()
                    .h(RULE_HEIGHT)
                    .mx(space::S3)
                    .my(space::S1)
                    .fill(look.line)
                    .role("separator")
                    .a11y_hidden(),
                Entry::Heading(label) => text(label.clone())
                    .font(font::LABEL_XS)
                    .color(look.quiet)
                    .px(space::S3)
                    .pt(6.0)
                    .pb(space::S1)
                    .role("heading"),
            }
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn item<S: 'static>(
        &self,
        t: &Theme,
        look: &Look,
        item: &Item,
        index: usize,
        lit: bool,
        slot: bool,
        wiring: Option<&Wiring<S>>,
    ) -> El {
        let on = item.checked == Some(true);
        let (ink, glyph) = if item.disabled {
            (look.off, look.off)
        } else if item.danger {
            (look.danger, look.danger)
        } else if on {
            (look.on, look.on)
        } else {
            (look.ink, look.icon)
        };
        // A poster-width menu can be narrower than the usual 200 points.
        let width = self.width.unwrap_or(200.);
        let compact = width < 200.;
        let style = font::quiet(if width < 160. {
            font::LABEL_S
        } else {
            font::LABEL_M
        });
        let style = if width < 180. {
            font::condensed(style)
        } else {
            style
        };
        let style = style.lh(if compact { 16. } else { 14. });
        let lead = match (on, item.icon) {
            (true, _) => Some(&icons::CHECK),
            (false, Some(i)) => Some(i),
            (false, None) => None,
        };
        let mut el = row()
            .key(item_key(self.key, &item.id))
            .px(if compact { 6. } else { space::S3 })
            .gap(if compact { 6. } else { space::S2 })
            .items_center()
            .radius(radius::R3)
            .role(if item.checked.is_some() {
                "menuitemradio"
            } else {
                "menuitem"
            })
            .label(item.label.clone())
            .disabled(item.disabled);
        if item.checked.is_some() {
            el = el.checked(on);
        }
        if let Some(i) = lead {
            el = el.child(icon(i, 16.0).color(glyph).a11y_hidden());
        } else if slot {
            el = el.child(el_spacer(16.0));
        }
        let label = text(item.label.clone())
            .font(style)
            .color(ink)
            .grow(1.)
            .a11y_hidden();
        el = if compact {
            el.min_h(ROW_HEIGHT)
                .py(5.)
                .child(label.min_w(0.).shrink().wrap())
        } else {
            el.h(ROW_HEIGHT).child(label)
        };
        el = match &item.end {
            End::None => el,
            End::Keys(keys) => el.child(
                row()
                    .gap(space::S1)
                    .ml(space::S4)
                    .children(keys.iter().map(|k| keycap(t, k, look.quiet, look.edge)))
                    .a11y_hidden(),
            ),
            End::Hint(hint) => el.child(
                text(hint.clone())
                    .font(font::quiet(font::LABEL_XS))
                    .color(look.quiet)
                    .ml(space::S4)
                    .a11y_hidden(),
            ),
            End::More => el.child(
                icon(&icons::CHEVRON_RIGHT, 14.0)
                    .color(look.quiet)
                    .ml(space::S4)
                    .a11y_hidden(),
            ),
        };
        if lit && !item.disabled {
            el = el.fill(look.hover);
        }
        let Some(wiring) = wiring else {
            return el;
        };
        if item.disabled {
            return el;
        }
        let pick = wiring.clone();
        let id = item.id.clone();
        let hover = wiring.lens;
        let mut el = el
            .focusable(true)
            .no_focus_ring()
            .hover_fill(look.hover)
            .hover_motion(motion::SNAP, motion::SNAP)
            .on_hover(move |s: &mut S| hover(s).highlight = Some(index))
            .on_press(move |s: &mut S, tx: &mut Tx| pick.pick(s, &id, tx));
        if lit {
            el = el.autofocus();
        }
        el
    }
}

fn el_spacer(w: f32) -> El {
    el().w(w).h(1.0).a11y_hidden()
}

/// The handler that receives the chosen item's id.
type Pick<S> = dyn Fn(&mut S, &str, &mut Tx);

/// What the open menu's handlers share.
struct Wiring<S> {
    menu: String,
    lens: Lens<S, Open>,
    entries: Rc<Vec<Entry>>,
    pick: Rc<Pick<S>>,
    stays: bool,
    back: Option<String>,
}

impl<S> Clone for Wiring<S> {
    fn clone(&self) -> Self {
        Self {
            menu: self.menu.clone(),
            lens: self.lens,
            entries: self.entries.clone(),
            pick: self.pick.clone(),
            stays: self.stays,
            back: self.back.clone(),
        }
    }
}
impl<S> Wiring<S> {
    fn pick(&self, s: &mut S, id: &str, tx: &mut Tx) {
        if !self.stays {
            (self.lens)(s).close();
        }
        (self.pick)(s, id, tx);
    }

    fn highlight(&self, s: &mut S, to: Option<usize>, tx: &mut Tx) -> bool {
        let Some(i) = to else {
            return true;
        };
        (self.lens)(s).highlight = Some(i);
        if let Entry::Item(item) = &self.entries[i] {
            tx.focus(item_key(&self.menu, &item.id), false);
        }
        true
    }

    fn key(&self, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
            return false;
        }
        let entries = &self.entries;
        let now = (self.lens)(s).highlight;
        match &ev.key {
            Key::Escape | Key::Left if self.back.is_some() => {
                let back = self.back.clone().unwrap_or_default();
                self.pick(s, &back, tx);
                true
            }
            Key::Down => self.highlight(s, step(entries, now, 1), tx),
            Key::Up => self.highlight(s, step(entries, now, -1), tx),
            Key::Home | Key::PageUp => self.highlight(s, first(entries), tx),
            Key::End | Key::PageDown => self.highlight(s, last(entries), tx),
            Key::Enter => self.activate(s, now, tx),
            Key::Text(t) if t == " " => self.activate(s, now, tx),
            Key::Text(t) => match t.chars().next() {
                Some(c) if c.is_alphanumeric() && t.chars().count() == 1 => {
                    self.highlight(s, typeahead(entries, now, c), tx)
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn activate(&self, s: &mut S, at: Option<usize>, tx: &mut Tx) -> bool {
        if let Some(item) = at.and_then(|i| self.entries.get(i)?.enabled_item()) {
            let id = item.id.clone();
            self.pick(s, &id, tx);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        vec![
            Entry::heading("Sort by"),
            Item::new("a", "Alpha").into(),
            Entry::Separator,
            Item::new("b", "Beta").disabled(true).into(),
            Item::new("c", "Charlie").into(),
            Item::new("c2", "Cobalt").into(),
        ]
    }

    #[test]
    fn steps_skip_what_cannot_be_chosen() {
        let e = entries();
        assert_eq!(first(&e), Some(1));
        assert_eq!(last(&e), Some(5));
        assert_eq!(step(&e, Some(1), 1), Some(4));
        assert_eq!(step(&e, Some(4), -1), Some(1));
        assert_eq!(step(&e, Some(5), 1), Some(1), "wraps");
        assert_eq!(step(&e, None, -1), Some(5));
    }

    #[test]
    fn typing_jumps_to_the_next_item_with_that_letter() {
        let e = entries();
        assert_eq!(typeahead(&e, Some(1), 'c'), Some(4));
        assert_eq!(typeahead(&e, Some(4), 'C'), Some(5));
        assert_eq!(typeahead(&e, Some(5), 'c'), Some(4), "wraps");
        assert_eq!(
            typeahead(&e, Some(1), 'b'),
            None,
            "disabled items are skipped"
        );
    }

    #[test]
    fn opening_highlights_the_current_choice() {
        let e = vec![
            Item::new("x", "X").checked(false).into(),
            Item::new("y", "Y").checked(true).into(),
        ];
        let mut open = Open::default();
        open.show("m", &e);
        assert_eq!(open.highlight, Some(1));
        open.toggle("m", &e);
        assert_eq!(open, Open::default());
    }
}
