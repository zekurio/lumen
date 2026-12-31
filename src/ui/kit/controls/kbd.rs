//! Key caps and platform-aware shortcut labels and matchers.

use rune::{Chord, ChordKey, ChordMod, Color, El, Key, KeyEvent, KeyPlatform, row, text};

use crate::i18n::tr;
use crate::theme::{
    Theme,
    tok::{radius, space},
};
use crate::ui::font;

const MACOS: bool = cfg!(target_os = "macos");

/// What closes something or goes back, for the Settings Shortcuts table.
pub const BACK_SHORTCUTS: &[Chord] = if MACOS {
    &[
        Chord::new(ChordKey::Escape),
        Chord::new(ChordKey::Char('[')).with(ChordMod::Primary),
        Chord::new(ChordKey::Left).with(ChordMod::Primary),
    ]
} else {
    &[
        Chord::new(ChordKey::Escape),
        Chord::new(ChordKey::Left).with(ChordMod::Alt),
    ]
};
/// The system's own keys for full screen, for the same table.
pub const FULLSCREEN_SHORTCUTS: &[Chord] = if MACOS {
    &[Chord::new(ChordKey::Char('f'))
        .with(ChordMod::Ctrl)
        .with(ChordMod::Primary)]
} else {
    &[
        Chord::new(ChordKey::Function(11)),
        Chord::new(ChordKey::Enter).with(ChordMod::Alt),
    ]
};
/// Context-menu shortcut description for focused media cards.
pub const CONTEXT_MENU_SHORTCUT: &str = context_menu_shortcut(MACOS);

pub const fn context_menu_shortcut(macos: bool) -> &'static str {
    if macos { "Control+Return" } else { "Shift+F10" }
}

/// One cap per physical key. Only keys held together have a plus between them.
pub fn keycaps(t: &Theme, chord: Chord, editable: bool) -> El {
    let (fill, ink, edge) = if editable {
        (t.fg, t.bg, t.fg_3)
    } else {
        (t.surface_3, t.fg, t.fg_4)
    };
    let mut keys = chord.keycaps_on(KeyPlatform::current());
    if matches!(chord.key(), ChordKey::Char(' '))
        && let Some(space) = keys.last_mut()
    {
        *space = tr("shortcuts.space").into();
    }
    let mut caps = row().gap(space::S1).items_center().label(keys.join("+"));
    for (i, key) in keys.into_iter().enumerate() {
        if i > 0 {
            caps = caps.child(text("+").font(font::STRONG).color(t.fg_2).a11y_hidden());
        }
        caps = caps.child(
            row()
                .min_w(space::S5)
                .h(space::S5)
                .px(space::S2)
                .center()
                .radius(radius::R2)
                .fill(fill)
                .shadow(2., 0., edge)
                .child(text(key).font(font::STRONG).color(ink).single_line())
                .a11y_hidden(),
        );
    }
    caps
}

/// True for browser-style back navigation shortcuts: `Alt+Left` everywhere, plus `Cmd+[` and
/// `Cmd+Left` on macOS (when not consumed by a focused text field).
pub fn is_back_shortcut(key: &KeyEvent) -> bool {
    let m = key.mods;
    let alt_left = key.key == Key::Left && m.alt && !(m.ctrl || m.cmd || m.shift || m.logo);
    let mac_cmd = m.cmd && m.logo && !(m.ctrl || m.alt || m.shift);
    let cmd_back = mac_cmd && (key.is_command('[') || key.key == Key::Left);
    alt_left || cmd_back
}

/// macOS uses Ctrl+Cmd+F. Other desktops also support F11 and Alt+Enter.
pub fn is_fullscreen_chord(key: &KeyEvent) -> bool {
    let m = key.mods;
    if !MACOS && !(m.cmd || m.ctrl || m.shift || m.logo) {
        return (key.key == Key::Function(11) && !m.alt) || (key.key == Key::Enter && m.alt);
    }
    m.ctrl
        && m.cmd
        && m.logo
        && !(m.alt || m.shift)
        && (key.is_command('f')
            || matches!(&key.key, Key::Text(text) if text.eq_ignore_ascii_case("f")))
}

/// True for keyboard context-menu triggers on focused cards: the Menu key, `Shift+F10`, and
/// macOS's `Control+Return`.
pub fn is_context_menu_shortcut(key: &KeyEvent) -> bool {
    let m = key.mods;
    if key.key == Key::ContextMenu && !(m.ctrl || m.cmd || m.alt || m.shift || m.logo) {
        return true;
    }
    if key.key == Key::Function(10) && m.shift && !(m.ctrl || m.cmd || m.alt || m.logo) {
        return true;
    }
    key.key == Key::Enter && m.ctrl && !(m.cmd || m.alt || m.shift || m.logo)
}

/// Where a key cap sits, which sets its colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KbdLook {
    /// On the window or a surface.
    Plain,
    /// Over artwork, in the night colours.
    OnArt,
    /// Inside something with its own text colour, such as a tooltip. The outline is that colour
    /// at 35%.
    Ink(Color),
}

/// A key cap such as "Ctrl K".
#[must_use]
pub struct Kbd<'a> {
    keys: &'a str,
    look: KbdLook,
}

impl<'a> Kbd<'a> {
    pub fn new(keys: &'a str) -> Self {
        Kbd {
            keys,
            look: KbdLook::Plain,
        }
    }

    pub fn on_art(mut self, on_art: bool) -> Self {
        if on_art {
            self.look = KbdLook::OnArt;
        }
        self
    }

    /// Takes `color` for its text and outline, as a key cap inside a tooltip does.
    pub fn ink(mut self, color: Color) -> Self {
        self.look = KbdLook::Ink(color);
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let (ink, edge) = match self.look {
            KbdLook::Plain => (t.fg_3, t.line_2),
            KbdLook::OnArt => (t.on_ink_2, Color::WHITE.alpha(0.22)),
            KbdLook::Ink(c) => (c, c.alpha(c.a * 0.35)),
        };
        row()
            .h(20.0)
            .px(5.0)
            .center()
            .radius(radius::R1)
            .border(1.0, edge)
            .label(self.keys)
            .child(
                text(self.keys)
                    .font(font::strong(font::LABEL_XS))
                    .color(ink)
                    .a11y_hidden(),
            )
    }
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    #[test]
    fn back_fullscreen_and_context_menu_chords_match_expected_modifiers() {
        let mac_cmd = Mods {
            cmd: true,
            logo: true,
            ..Mods::NONE
        };
        assert!(is_back_shortcut(&KeyEvent {
            key: Key::Left,
            mods: Mods::ALT,
        }));
        assert!(is_back_shortcut(&KeyEvent {
            key: Key::Command('['),
            mods: mac_cmd,
        }));
        assert!(is_back_shortcut(&KeyEvent {
            key: Key::Left,
            mods: mac_cmd,
        }));
        // Non-macOS Ctrl+[ must not match Cmd+[.
        assert!(!is_back_shortcut(&KeyEvent {
            key: Key::Command('['),
            mods: Mods {
                ctrl: true,
                cmd: true,
                ..Mods::NONE
            },
        }));

        assert!(is_fullscreen_chord(&KeyEvent {
            key: Key::Command('f'),
            mods: Mods {
                ctrl: true,
                cmd: true,
                logo: true,
                ..Mods::NONE
            },
        }));
        assert!(!is_fullscreen_chord(&KeyEvent {
            key: Key::Command('f'),
            mods: mac_cmd,
        }));

        assert!(is_context_menu_shortcut(&KeyEvent {
            key: Key::Function(10),
            mods: Mods::SHIFT,
        }));
        assert!(is_context_menu_shortcut(&KeyEvent {
            key: Key::Enter,
            mods: Mods::CTRL,
        }));
        assert!(is_context_menu_shortcut(&KeyEvent {
            key: Key::ContextMenu,
            mods: Mods::NONE,
        }));
        assert!(!is_context_menu_shortcut(&KeyEvent {
            key: Key::Enter,
            mods: Mods::NONE,
        }));
    }
}
