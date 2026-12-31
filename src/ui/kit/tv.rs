//! What a television shows in place of menus, popovers and small buttons. A sheet comes in from
//! the right over the dimmed page and holds one list of tall lines, and a line turns to the
//! page's opposite while the remote is on it, so nobody has to look for a thin ring.

use rune::{
    Anim, Color, Current, Edge, El, FocusGroupAxis, Icon, Key, KeyEvent, ScrollSpec, Transition,
    Tx, col, el, icon, row, text,
};

use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::kit::overlay::{Lens, menu};
use crate::ui::{font, icons, kit};

/// How wide a sheet is.
pub const SHEET: f32 = 420.;
/// How wide a sheet of text is.
const READER: f32 = 640.;
/// How tall a line is, and one with a second row of words.
pub const LINE: f32 = 52.;
pub const LINE_TALL: f32 = 68.;
/// Keep the icon and the label's line box the same height at fractional zoom.
const LINE_ICON: f32 = 22.;

/// Every page starts this far below the top edge, with its name in a row [`HEAD`] tall and its
/// content [`BELOW`] that. The sidebar's first row is level with the name.
pub const TOP: f32 = space::S6;
pub const HEAD: f32 = 48.;
pub const BELOW: f32 = space::S5;
/// Between buttons beside each other. The ring of one must not reach the next.
pub const BUTTONS: f32 = 20.;
/// From the edge of a sheet to its lines, which hold their words another [`space::S4`] in.
pub const SHEET_PAD: f32 = space::S5;
/// Between two lines, so that the lit one stands by itself.
pub const LINES: f32 = space::S1;

/// The name of a page.
pub fn page_title(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::PANE)
        .color(t.fg)
        .role("heading")
}

/// Turns a pressable row to the opposite colours while the remote or the pointer is on it. Give
/// its words and icons their colour with [`ink`].
pub fn lit(el: El, t: &Theme) -> El {
    el.radius(radius::R3)
        .focusable(true)
        .hover_group()
        .hover_fill(t.fg)
        .focus_fill(t.fg)
        .press_fill(t.fg_2)
        .no_focus_ring()
        // The highlight and its ink must leave one row as soon as they reach the next.
        .hover_motion(Anim::INSTANT, Anim::INSTANT)
}

/// The colour of something inside a [`lit`] row, at rest and while the row is lit.
pub fn ink(el: El, t: &Theme, rest: Color) -> El {
    el.color(rest).group_color(t.bg)
}

/// What a line says at its end.
#[derive(Clone, Copy, Default, PartialEq)]
enum End {
    #[default]
    None,
    /// The current one of several choices.
    Check,
    /// The line opens more.
    More,
    /// The line switches something.
    Switch(bool),
}

/// One line of a sheet or of a settings page: an icon, what it is, and its value or mark.
#[must_use]
pub struct Line<'a> {
    label: &'a str,
    detail: Option<&'a str>,
    value: Option<&'a str>,
    value_width: f32,
    icon: Option<&'static Icon>,
    picture: Option<El>,
    /// Keep the icon's column free so that the labels of a list line up.
    slot: bool,
    end: End,
    current: bool,
    danger: bool,
    disabled: bool,
}

impl<'a> Line<'a> {
    pub fn new(label: &'a str) -> Self {
        Line {
            label,
            detail: None,
            value: None,
            value_width: 180.,
            icon: None,
            picture: None,
            slot: false,
            end: End::None,
            current: false,
            danger: false,
            disabled: false,
        }
    }

    pub fn icon(mut self, glyph: impl Into<Option<&'static Icon>>) -> Self {
        self.icon = glyph.into();
        self
    }

    /// Something small in place of the icon, such as a portrait. It keeps its own colours while
    /// the line is lit.
    pub fn picture(mut self, picture: El) -> Self {
        self.picture = Some(picture);
        self
    }

    pub fn slot(mut self, slot: bool) -> Self {
        self.slot = slot;
        self
    }

    /// A second, quieter row under the label.
    pub fn detail(mut self, detail: impl Into<Option<&'a str>>) -> Self {
        self.detail = detail.into();
        self
    }

    /// The current value, at the end of the line.
    pub fn value(mut self, value: impl Into<Option<&'a str>>) -> Self {
        self.value = value.into();
        self
    }

    /// How much room the value may take. A line across a page has more than one in a sheet.
    pub fn value_width(mut self, width: f32) -> Self {
        self.value_width = width;
        self
    }

    /// The line leads to the page that is open, and says so while the remote is elsewhere.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// The current one of several choices has a check.
    pub fn checked(mut self, on: bool) -> Self {
        self.end = if on { End::Check } else { End::None };
        self
    }

    pub fn more(mut self) -> Self {
        self.end = End::More;
        self
    }

    pub fn switch(mut self, on: bool) -> Self {
        self.end = End::Switch(on);
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The line. The caller adds its key and `.on_press(..)`.
    pub fn build(self, t: &Theme) -> El {
        let (words, glyph) = if self.disabled {
            (t.fg_4, t.fg_4)
        } else if self.danger {
            (t.danger, t.danger)
        } else if self.current {
            (t.fg, t.accent_text)
        } else {
            (t.fg, t.fg_2)
        };
        let mut spoken = self.label.to_owned();
        for part in [self.value, self.detail].into_iter().flatten() {
            spoken = format!("{spoken}, {part}");
        }
        let mut line = row()
            .w_full()
            .min_h(if self.detail.is_some() {
                LINE_TALL
            } else {
                LINE
            })
            .px(space::S4)
            .py(space::S2)
            .gap(space::S4)
            .items_center()
            .label(spoken)
            .disabled(self.disabled);
        if let Some(picture) = self.picture {
            line = line.child(picture.a11y_hidden());
        } else if let Some(i) = self.icon {
            line = line.child(ink(icon(i, LINE_ICON), t, glyph).a11y_hidden());
        } else if self.slot {
            line = line.child(el().size(LINE_ICON, 1.).a11y_hidden());
        }
        let mut label = col().grow(1.).shrink().min_w(0.).child(
            ink(text(self.label.to_owned()), t, words)
                .font(font::SETTING.lh(LINE_ICON))
                .wrap()
                .max_lines(2),
        );
        if let Some(detail) = self.detail {
            label = label.child(
                ink(text(detail.to_owned()), t, t.fg_3)
                    .font(font::BODY)
                    .wrap()
                    .max_lines(2),
            );
        }
        line = line.child(label.a11y_hidden());
        if let Some(value) = self.value {
            line = line.child(
                ink(text(value.to_owned()), t, t.fg_3)
                    .font(font::BODY_L)
                    .truncate()
                    .max_w(self.value_width)
                    .a11y_hidden(),
            );
        }
        line = match self.end {
            End::None => line,
            End::Check => {
                line.child(ink(icon(&icons::CHECK, LINE_ICON), t, t.accent_text).a11y_hidden())
            }
            End::More => line.child(ink(icon(&icons::CHEVRON_RIGHT, 20.), t, t.fg_3).a11y_hidden()),
            End::Switch(on) => line.child(switch(t, on)),
        };
        if self.current {
            line = line.fill(t.accent_tint).current(Current::Page);
        }
        if self.disabled { line } else { lit(line, t) }
    }
}

/// The state of a line that switches something. The whole line is the control, so this only
/// shows it.
fn switch(t: &Theme, on: bool) -> El {
    let track = if on { t.accent } else { t.surface_3 };
    let knob = if on { t.on_accent } else { t.fg_2 };
    row()
        .size(44., 26.)
        .px(4.)
        .items_center()
        .radius(radius::FULL)
        .fill(track)
        .border(1., t.line_2)
        .child(el().w(if on { 18. } else { 0. }).h(1.))
        .child(el().size(18., 18.).radius(radius::FULL).fill(knob))
        .a11y_hidden()
}

/// A heading over a group of lines.
pub fn heading(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::STRONG)
        .color(t.fg_3)
        .px(space::S4)
        .pt(space::S4)
        .pb(space::S2)
        .role("heading")
}

/// A list of lines: up and down walk it, and its ends hold.
pub fn list(key: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .gap(LINES)
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Vertical)
        .focus_group_wrap(false)
}

/// A setting that one of several options decides.
pub struct Choice<'a> {
    /// The key of its sheet. The line is keyed `{key}-trigger`.
    pub key: &'a str,
    pub label: &'a str,
    pub help: Option<&'a str>,
    /// What each option is called, and whether it is the current one.
    pub options: &'a [(String, bool)],
    pub value_width: f32,
}

/// The line of a [`Choice`] and, while it is open, the sheet with its options. The sheet goes
/// into the overlay layer. `pick` gets the index of the chosen option, and focus returns to the
/// line.
pub fn choice<S: 'static>(
    t: &Theme,
    open: &menu::Open,
    lens: Lens<S, menu::Open>,
    choice: Choice,
    pick: impl Fn(&mut S, usize, &mut Tx) + 'static,
) -> (El, Option<El>) {
    let Choice { key, label, .. } = choice;
    let anchor = format!("{key}-trigger");
    let current = choice.options.iter().find(|(_, on)| *on);
    let line = Line::new(label)
        .detail(choice.help)
        .value(current.map_or(tr("common.unavailable"), |(name, _)| name))
        .value_width(choice.value_width)
        .more()
        .build(t);
    let entries: Vec<menu::Entry> = choice
        .options
        .iter()
        .enumerate()
        .map(|(i, (name, on))| {
            menu::Item::new(i.to_string(), name.clone())
                .checked(*on)
                .into()
        })
        .collect();
    let sheet = menu::Menu::new(key, &anchor, &entries).label(label).build(
        t,
        open,
        lens,
        move |s: &mut S, id: &str, tx: &mut Tx| {
            if let Ok(i) = id.parse() {
                pick(s, i, tx);
            }
        },
    );
    let menu = key.to_owned();
    let line = menu::trigger(line, key, open.is(key))
        .key(anchor)
        .on_press(move |s: &mut S| lens(s).show(&menu, &entries));
    (line, sheet)
}

/// What a sheet is called and where the remote goes when it closes.
pub struct Sheet<'a> {
    pub key: &'a str,
    pub title: &'a str,
    /// A line under the title, such as what the title does.
    pub detail: Option<&'a str>,
    /// The element that takes focus back.
    pub return_to: &'a str,
}

/// A sheet over the page, with `content` below its title. Back, Left and a press beside it call
/// `close`. Mark the line that is current with `.autofocus()`.
pub fn sheet<S: 'static>(
    t: &Theme,
    sheet: Sheet,
    content: El,
    close: impl Fn(&mut S) + Clone + 'static,
) -> El {
    panel(t, sheet, SHEET, content, false, close)
}

/// A wider sheet with something to read, such as a whole synopsis. It has nothing to press, so
/// the text itself has the focus and Up and Down move it.
pub fn reader<S: 'static>(
    t: &Theme,
    sheet: Sheet,
    content: El,
    close: impl Fn(&mut S) + Clone + 'static,
) -> El {
    let content = col().w_full().px(space::S4).child(content);
    panel(t, sheet, READER, content, true, close)
}

/// What a [`reader`] is set in.
pub fn prose(t: &Theme, words: &str) -> El {
    text(words.to_owned())
        .font(font::quiet(font::SETTING).lh(27.))
        .color(t.fg_2)
        .w_full()
        .wrap()
}

fn panel<S: 'static>(
    t: &Theme,
    sheet: Sheet,
    width: f32,
    content: El,
    reads: bool,
    close: impl Fn(&mut S) + Clone + 'static,
) -> El {
    let mut head = col()
        .w_full()
        .px(SHEET_PAD + space::S4)
        .pt(space::S6 + space::S2)
        .pb(space::S4)
        .gap(space::S1)
        .child(
            text(sheet.title.to_owned())
                .font(font::HEAD_L)
                .color(t.fg)
                .wrap()
                .max_lines(2)
                .role("heading"),
        );
    if let Some(detail) = sheet.detail {
        head = head.child(
            text(detail.to_owned())
                .font(font::BODY_L)
                .color(t.fg_3)
                .wrap()
                .max_lines(2),
        );
    }
    let mut body = col()
        .key(format!("{}-scroll", sheet.key))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .scroll_margin(space::S7)
        .scroll_edge_fade(space::S5)
        .child(
            col()
                .key(format!("{}-text", sheet.key))
                .w_full()
                .px(SHEET_PAD)
                .pb(space::S7)
                .child(content),
        );
    if reads {
        body = body.focusable(true).no_focus_ring().autofocus();
    }
    drawer(
        t,
        Drawer {
            key: sheet.key,
            title: sheet.title,
            width,
            return_to: Some(sheet.return_to),
        },
        [head, body],
        close,
    )
}

/// The panel a sheet is drawn on, for one that is wider or arranges its content itself.
pub struct Drawer<'a> {
    pub key: &'a str,
    /// What assistive technology calls it.
    pub title: &'a str,
    pub width: f32,
    /// The element that takes focus back. Without one it goes to whatever had it before.
    pub return_to: Option<&'a str>,
}

/// A panel along the right edge over the dimmed page. Back, Left and a press beside it call
/// `close`.
pub fn drawer<S: 'static>(
    t: &Theme,
    drawer: Drawer,
    content: impl IntoIterator<Item = El>,
    close: impl Fn(&mut S) + Clone + 'static,
) -> El {
    let (back, leave) = (close.clone(), close.clone());
    let mut panel = kit::overlay::surface::pop(
        col()
            .key(drawer.key.to_owned())
            .role("dialog")
            .label(drawer.title.to_owned())
            .w(drawer.width)
            .h_full()
            .fill(t.surface_1)
            .border_sides([0., 0., 0., 1.], t.line_2)
            .children(content.into_iter().map(El::instant_changes))
            .directional_focus()
            .modal(true, close)
            .on_key(move |s: &mut S, ev: &KeyEvent, _: &mut Tx| {
                let leaves = matches!(ev.key, Key::Left | Key::BrowserBack);
                if leaves {
                    back(s);
                }
                leaves
            })
            // A text field takes every key but Escape for itself.
            .on_key_preview(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                let leaves = ev.key == Key::BrowserBack && tx.text_focused();
                if leaves {
                    leave(s);
                }
                leaves
            })
            // Rune shows focus once a key has moved it. A panel can open before that, and
            // nobody would see where the remote is.
            .on_mount(|_: &mut S, tx: &mut Tx| {
                if let Some(line) = tx.focused().map(str::to_owned) {
                    tx.scroll_into_view(line.clone());
                    tx.focus(line, true);
                }
            })
            .animated_changes()
            .transition(Transition::move_edge(Edge::Trailing))
            .transition_motion(motion::SETTLE, motion::SNAP),
        t,
    );
    if let Some(key) = drawer.return_to {
        panel = panel.focus_return(key.to_owned());
    }
    row()
        .key(format!("{}-scrim", drawer.key))
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .justify_end()
        .fill(t.scrim.alpha(0.6))
        .child(panel)
}
