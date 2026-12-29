//! Text fields: the plain field, the value field for a hex colour and the search field in the
//! header. Rune's `text_input` does the editing: caret, selection, clipboard, undo and the
//! input method.
//!
//! A field's text lives in app state as a `rune::TextEdit`. The field also writes
//! `TextEdit::focused`, so the frame can show its focus look.

use std::rc::Rc;

use rune::{Align, Color, El, InputMode, Tx, icon, row, text_input};

use crate::app::State;
use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{radius, size},
};
use crate::ui::tv::keyboard::{self, OnText};
use crate::ui::{font, icons, kit};

use super::{Kbd, slider::ring};

/// Finds a field's `TextEdit` in the app state. A plain `fn`, so the field can hand it to
/// several handlers.
pub type EditAccess = fn(&mut State) -> &mut rune::TextEdit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Search,
}

/// A one-line text field. `key` names its frame. The editor inside is keyed `{key}-input`.
#[must_use]
pub struct TextField<'a> {
    key: &'a str,
    edit: &'a rune::TextEdit,
    access: EditAccess,
    kind: Kind,
    label: &'a str,
    placeholder: &'a str,
    shortcut: Option<&'a str>,
    width: Option<f32>,
    height: f32,
    numeric: bool,
    secret: bool,
    input_mode: Option<InputMode>,
    on_art: bool,
    disabled: bool,
    focused: bool,
    on_change: Option<OnText>,
    on_submit: Option<OnText>,
    action: Option<&'a str>,
}

impl<'a> TextField<'a> {
    /// A field showing `edit`. `access` finds the same `TextEdit` in the state when the user
    /// types. `label` is what a screen reader calls the field.
    pub fn new(key: &'a str, label: &'a str, edit: &'a rune::TextEdit, access: EditAccess) -> Self {
        TextField {
            key,
            edit,
            access,
            kind: Kind::Plain,
            label,
            placeholder: "",
            shortcut: None,
            width: None,
            height: 32.0,
            numeric: false,
            secret: false,
            input_mode: None,
            on_art: false,
            disabled: false,
            focused: false,
            on_change: None,
            on_submit: None,
            action: None,
        }
    }

    /// Search with a magnifier in the window header.
    pub fn search(key: &'a str, edit: &'a rune::TextEdit, access: EditAccess) -> Self {
        TextField {
            kind: Kind::Search,
            placeholder: tr("common.search"),
            width: Some(264.0),
            height: size::SEARCH,
            ..TextField::new(key, tr("common.search"), edit, access)
        }
    }

    /// The keys that lead here, shown at the end of the field.
    pub fn shortcut(mut self, keys: Option<&'a str>) -> Self {
        self.shortcut = keys;
        self
    }

    /// Grey text shown while the field is empty.
    pub fn placeholder(mut self, text: &'a str) -> Self {
        self.placeholder = text;
        self
    }

    /// A fixed width. Without one the field fills its row.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Tabular figures, for a value such as `#EF4444`.
    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    /// Dots instead of the text, for a PIN or a password.
    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    pub fn input_mode(mut self, mode: InputMode) -> Self {
        self.input_mode = Some(mode);
        self
    }

    /// The field sits in the header over artwork and takes the night colours.
    pub fn on_art(mut self, on_art: bool) -> Self {
        self.on_art = on_art;
        self
    }

    /// The field shows its text but takes no typing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the focus look without focus, for the gallery.
    pub fn show_focus(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Called after the text changes.
    pub fn on_change(mut self, f: impl Fn(&mut State, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called when Return submits the field.
    pub fn on_submit(mut self, f: impl Fn(&mut State, &mut Tx) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// What submitting does, for the key of the on-screen keyboard that does it.
    pub fn action(mut self, action: &'a str) -> Self {
        self.action = Some(action);
        self
    }

    pub fn build(mut self, t: &Theme) -> El {
        if t.tv {
            self.height = self.height.max(kit::tv::LINE);
        }
        let remote = (t.tv && !self.disabled).then(|| {
            Rc::new(keyboard::Field {
                key: self.key.to_owned(),
                label: self.label.to_owned(),
                hint: self.placeholder.to_owned(),
                secret: self.secret,
                access: self.access,
                change: self.on_change.clone(),
                submit: self.on_submit.clone(),
                action: self.action.map(str::to_owned),
            })
        });
        let focused = !self.disabled && (self.focused || self.edit.focused);
        let (fill, edge, ink, hint) = if self.on_art {
            (
                Color::WHITE.alpha(0.08),
                Color::WHITE.alpha(0.16),
                t.on_ink,
                t.on_ink_2,
            )
        } else if self.disabled {
            (t.sunken, t.line, t.fg_4, t.fg_4)
        } else {
            let (fill, edge) = t.field_colors();
            (fill, edge, t.fg, t.fg_4)
        };
        let edge = if focused { t.accent_text } else { edge };
        let mut style = font::quiet(match self.height {
            _ if t.tv => font::LABEL_XL,
            36.0.. => font::LABEL_L,
            _ => font::LABEL_M,
        })
        .lh(20.0);
        if self.numeric {
            style = font::num(style);
        }
        let search = self.kind == Kind::Search;
        let access = self.access;
        let mut input = text_input(self.edit, style)
            .key(format!("{}-input", self.key))
            .single_line()
            .h(self.height)
            .align_y(Align::Center)
            .placeholder(
                if search && self.edit.focused {
                    ""
                } else {
                    self.placeholder
                },
                hint,
            )
            .caret(ink, t.accent.alpha(0.32))
            .label(self.label)
            .color(ink)
            .grow(1.0)
            .shrink()
            .disabled(self.disabled);
        if self.secret {
            input = input.secure();
        }
        if let Some(mode) = self.input_mode {
            input = input.input_mode(mode);
        }
        if !self.disabled {
            input = input.on_edit(move |s: &mut State| access(s));
            let change = self.on_change;
            if change.is_some() || t.tv {
                let tv = t.tv;
                input = input.on_input_change(move |s: &mut State, tx: &mut Tx| {
                    if tv {
                        keyboard::typed(s);
                    }
                    if let Some(f) = &change {
                        f(s, tx);
                    }
                });
            }
            if let Some(f) = self.on_submit {
                input = input.on_submit(move |s: &mut State, tx: &mut Tx| f(s, tx));
            }
        }
        if search {
            // Centre the visible cap height of Sofia Sans on the magnifier.
            input = input.pt(2.);
        }
        let mut frame = row()
            .key(self.key)
            .h(self.height)
            .px(if search || t.tv { 12.0 } else { 10.0 })
            .gap(8.0)
            .items_center()
            .radius(if search { radius::FULL } else { radius::R2 })
            .fill(fill)
            .border(1.0, edge);
        frame = match self.width {
            Some(w) => frame.w(w),
            None => frame.w_full().shrink(),
        };
        if focused {
            let glow = if t.tv {
                t.accent_text
            } else {
                t.accent.alpha(0.25)
            };
            frame = frame.box_shadow(ring(3.0, glow));
        }
        if search {
            frame = frame.child(
                icon(&icons::SEARCH, 20.0)
                    .color(if self.on_art { t.on_ink_2 } else { ink })
                    .a11y_hidden(),
            );
        }
        frame = frame.child(input);
        if let Some(keys) = self.shortcut {
            frame = frame.child(Kbd::new(keys).on_art(self.on_art).build(t).pt(2.));
        }
        if self.disabled {
            return frame;
        }
        if let Some(field) = &remote {
            frame = keyboard::attach(frame, field.clone());
        }
        frame.on_focus_within_change(move |s: &mut State, on: bool, _tx: &mut Tx| {
            access(s).focused = on;
            if let Some(field) = &remote {
                keyboard::focus(s, on, field);
            }
        })
    }
}
