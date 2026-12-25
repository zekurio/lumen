//! The keyboard shortcuts a viewer can change: what each one does, where it works and its key. The
//! settings page, the pages that listen and the menu bar all read them here.
//!
//! What moves the focus, scrolls, types or belongs to the system stays as it is. [`refused`] keeps
//! those keys free.

use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Tx};

use super::connection::Connection;
use crate::i18n::{later, tr};

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    PlayPause,
    SkipBack,
    SkipForward,
    VolumeUp,
    VolumeDown,
    Mute,
    Fullscreen,
    AudioTracks,
    Subtitles,
    SkipSegment,
    PreviousEpisode,
    NextEpisode,
    Slower,
    Faster,
    Search,
    PlayTitle,
    TvMode,
    Sidebar,
    Keyboard,
}

/// Where a shortcut works. Two that never work at the same time can share a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Watching,
    Browsing,
    Everywhere,
}

pub struct Shortcut {
    pub act: Act,
    pub place: Place,
    /// Its name in `connection.toml`. The letters are from when only those eight could change.
    pub id: &'static str,
    name: &'static str,
    /// Empty when it has none.
    default: &'static str,
}

impl Shortcut {
    pub fn name(&self) -> &'static str {
        tr(self.name)
    }
}

const fn shortcut(
    act: Act,
    place: Place,
    id: &'static str,
    name: &'static str,
    default: &'static str,
) -> Shortcut {
    Shortcut {
        act,
        place,
        id,
        name,
        default,
    }
}

/// Every shortcut, in the order of the settings page.
pub const SHORTCUTS: [Shortcut; 19] = {
    use Act::*;
    use Place::*;
    [
        shortcut(PlayPause, Watching, "k", later("shortcuts.play_pause"), "k"),
        shortcut(SkipBack, Watching, "j", later("shortcuts.skip_back"), "j"),
        shortcut(
            SkipForward,
            Watching,
            "l",
            later("shortcuts.skip_forward"),
            "l",
        ),
        shortcut(
            VolumeUp,
            Watching,
            "volume_up",
            later("shortcuts.volume_up"),
            "",
        ),
        shortcut(
            VolumeDown,
            Watching,
            "volume_down",
            later("shortcuts.volume_down"),
            "",
        ),
        shortcut(Mute, Watching, "m", later("common.mute"), "m"),
        shortcut(Fullscreen, Watching, "f", later("common.fullscreen"), "f"),
        shortcut(
            AudioTracks,
            Watching,
            "a",
            later("shortcuts.audio_tracks"),
            "a",
        ),
        shortcut(Subtitles, Watching, "c", later("common.subtitles"), "c"),
        shortcut(
            SkipSegment,
            Watching,
            "s",
            later("shortcuts.skip_segment"),
            "s",
        ),
        shortcut(
            PreviousEpisode,
            Watching,
            "previous_episode",
            later("shortcuts.previous_episode"),
            "shift+p",
        ),
        shortcut(
            NextEpisode,
            Watching,
            "next_episode",
            later("shortcuts.next_episode"),
            "shift+n",
        ),
        shortcut(Slower, Watching, "slower", later("shortcuts.slower"), "<"),
        shortcut(Faster, Watching, "faster", later("shortcuts.faster"), ">"),
        shortcut(
            Search,
            Everywhere,
            "search",
            later("common.search"),
            "mod+k",
        ),
        shortcut(
            PlayTitle,
            Browsing,
            "play_title",
            later("shortcuts.play_title"),
            "p",
        ),
        shortcut(TvMode, Everywhere, "tv_mode", later("shortcuts.tv"), "f9"),
        shortcut(
            Sidebar,
            Everywhere,
            "sidebar",
            later("header.sidebar"),
            "f2",
        ),
        shortcut(
            Keyboard,
            Everywhere,
            "keyboard",
            later("shortcuts.keyboard"),
            "f8",
        ),
    ]
};

/// What a controller's buttons send. No keyboard has these keys, so changing a shortcut cannot
/// take a button away.
pub const PAD_SEARCH: Key = Key::Function(21);
pub const PAD_SIDEBAR: Key = Key::Function(22);
pub const PAD_KEYBOARD: Key = Key::Function(23);
pub const PAD_SUBTITLES: Key = Key::Function(24);

fn pad(act: Act) -> Option<Key> {
    match act {
        Act::Search => Some(PAD_SEARCH),
        Act::Sidebar => Some(PAD_SIDEBAR),
        Act::Keyboard => Some(PAD_KEYBOARD),
        Act::Subtitles => Some(PAD_SUBTITLES),
        _ => None,
    }
}

fn of(act: Act) -> &'static Shortcut {
    // Every act has one, see the tests.
    SHORTCUTS
        .iter()
        .find(|s| s.act == act)
        .unwrap_or(&SHORTCUTS[0])
}

fn same(a: Chord, b: Chord) -> bool {
    a.same_keys(&b, KeyPlatform::current())
}

/// Whether both can hear the same key.
fn overlap(a: &Shortcut, b: &Shortcut) -> bool {
    a.act != b.act
        && (a.place == b.place || a.place == Place::Everywhere || b.place == Place::Everywhere)
}

/// The keys `ev` stands for, or `None` for one that no shortcut can have.
pub fn chord(ev: &KeyEvent, tx: &Tx) -> Option<Chord> {
    let mods = ev.mods;
    let held = mods.cmd || mods.ctrl || mods.alt || mods.logo;
    let typed = match &ev.key {
        Key::Command(c) => Some(*c),
        Key::Text(text) => {
            let mut chars = text.chars();
            Some(chars.next().filter(|_| chars.next().is_none())?)
        }
        _ => None,
    };
    // A sign is itself on every keyboard, wherever Shift has to be held for it.
    if let Some(c) = typed
        && !held
        && !c.is_alphanumeric()
    {
        return Some(Chord::new(ChordKey::Char(c)));
    }
    let key = match (&ev.key, typed) {
        (_, Some(c)) => ChordKey::Char(tx.key_base().unwrap_or(c)),
        (Key::Function(n), _) => ChordKey::Function(*n),
        (Key::Enter, _) => ChordKey::Enter,
        (Key::Tab, _) => ChordKey::Tab,
        (Key::Left, _) => ChordKey::Left,
        (Key::Right, _) => ChordKey::Right,
        (Key::Up, _) => ChordKey::Up,
        (Key::Down, _) => ChordKey::Down,
        (Key::Home, _) => ChordKey::Home,
        (Key::End, _) => ChordKey::End,
        (Key::PageUp, _) => ChordKey::PageUp,
        (Key::PageDown, _) => ChordKey::PageDown,
        (Key::Insert, _) => ChordKey::Insert,
        _ => return None,
    };
    let mac = cfg!(target_os = "macos");
    let mut chord = Chord::new(key);
    for (on, name) in [
        (mods.cmd, ChordMod::Primary),
        // Elsewhere this is the primary one already.
        (mods.ctrl && mac, ChordMod::Ctrl),
        (mods.alt, ChordMod::Alt),
        (mods.shift, ChordMod::Shift),
        (mods.logo && !mac, ChordMod::Super),
    ] {
        if on {
            chord = chord.with(name);
        }
    }
    Some(chord)
}

/// What the window, a text field or the system does with a modifier held.
const TAKEN: &[&str] = &[
    "f11",
    "shift+f10",
    "mod+a",
    "mod+c",
    "mod+v",
    "mod+x",
    "mod+y",
    "mod+z",
    "mod+shift+z",
    "mod+q",
    "mod+w",
    "mod+h",
    "mod+alt+h",
    "mod+m",
    "mod+comma",
    "mod+[",
    "alt+f4",
    #[cfg(target_os = "macos")]
    "ctrl+mod+f",
];

/// Whether `act` cannot have these keys.
pub fn refused(act: Act, chord: Chord) -> bool {
    let has = |m| chord.has(m);
    let held = has(ChordMod::Primary) || has(ChordMod::Ctrl) || has(ChordMod::Super);
    let plain = match chord.key() {
        ChordKey::Function(n) => n > 20,
        ChordKey::Insert => false,
        ChordKey::Char(' ') => true,
        // They jump to a tenth, and to a page from the menu bar.
        ChordKey::Char(c) if c.is_ascii_digit() => !has(ChordMod::Alt),
        // It has to work in a text field, where these are typed.
        ChordKey::Char(_) => act == Act::Keyboard && !held,
        _ => true,
    };
    plain
        || TAKEN
            .iter()
            .filter_map(|keys| Chord::parse(keys).ok())
            .any(|taken| same(taken, chord))
}

impl Connection {
    /// The keys for `act`, or `None` when it has none.
    pub fn keys(&self, act: Act) -> Option<Chord> {
        let shortcut = of(act);
        let default = || Chord::parse(shortcut.default).ok();
        match self.shortcuts.get(shortcut.id) {
            Some(keys) if keys.is_empty() => None,
            Some(keys) => Chord::parse(keys).ok().or_else(default),
            None => default(),
        }
    }

    /// How the keys for `act` read, such as `⇧P`.
    pub fn keys_label(&self, act: Act) -> Option<String> {
        self.keys(act).map(|keys| keys.label())
    }

    /// Whether `ev` asks for `act`, from the keyboard or a controller.
    pub fn pressed(&self, act: Act, ev: &KeyEvent, tx: &Tx) -> bool {
        self.keys(act).is_some_and(|keys| keys.matches_tx(ev, tx))
            || pad(act).is_some_and(|key| ev.key == key)
    }

    /// What `ev` does in the player.
    pub fn watching(&self, ev: &KeyEvent, tx: &Tx) -> Option<Act> {
        let mut acts = SHORTCUTS.iter().filter(|s| s.place == Place::Watching);
        acts.find(|s| self.pressed(s.act, ev, tx)).map(|s| s.act)
    }

    /// Gives `act` these keys, or none. Whatever had them gets the old ones, where it can.
    pub fn bind(&mut self, act: Act, keys: Option<Chord>) {
        let old = self.keys(act);
        self.put(act, keys);
        let Some(keys) = keys else { return };
        let holds =
            |c: &Connection, s: &Shortcut, keys| c.keys(s.act).is_some_and(|k| same(k, keys));
        for other in SHORTCUTS.iter().filter(|s| overlap(of(act), s)) {
            if !holds(self, other, keys) {
                continue;
            }
            let free = old.filter(|&old| {
                !same(old, keys)
                    && !refused(other.act, old)
                    && !SHORTCUTS
                        .iter()
                        .any(|s| overlap(other, s) && holds(self, s, old))
            });
            self.put(other.act, free);
        }
    }

    fn put(&mut self, act: Act, keys: Option<Chord>) {
        let shortcut = of(act);
        let keys = keys.map(|keys| keys.to_string()).unwrap_or_default();
        if keys == shortcut.default {
            self.shortcuts.remove(shortcut.id);
        } else {
            self.shortcuts.insert(shortcut.id.to_owned(), keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(c: &Connection, acts: &[Act]) -> Vec<String> {
        let keys = acts.iter().map(|act| c.keys(*act));
        keys.map(|k| k.map_or_else(String::new, |k| k.to_string()))
            .collect()
    }

    fn parse(keys: &str) -> Option<Chord> {
        Some(Chord::parse(keys).unwrap())
    }

    #[test]
    fn every_default_is_allowed_and_nobody_shares_one() {
        let c = Connection::default();
        for a in &SHORTCUTS {
            assert_eq!(of(a.act).id, a.id);
            assert_eq!(labels(&c, &[a.act]), [a.default]);
            let Some(keys) = c.keys(a.act) else { continue };
            assert!(!refused(a.act, keys), "{}", a.id);
            for b in SHORTCUTS.iter().filter(|b| overlap(a, b)) {
                assert!(c.keys(b.act).is_none_or(|k| !same(k, keys)), "{}", b.id);
            }
        }
    }

    /// Files from when a shortcut was one of eight letters.
    #[test]
    fn older_choices_still_count() {
        let mut c = Connection::default();
        c.shortcuts.insert("k".into(), "m".into());
        c.shortcuts.insert("m".into(), "k".into());
        let acts = [Act::PlayPause, Act::Mute, Act::SkipBack];
        assert_eq!(labels(&c, &acts), ["m", "k", "j"]);
    }

    #[test]
    fn a_taken_key_swaps_places() {
        use Act::*;
        let mut c = Connection::default();
        c.bind(Mute, parse("shift+p"));
        assert_eq!(labels(&c, &[Mute, PreviousEpisode]), ["shift+p", "m"]);
        c.bind(Mute, parse("m"));
        assert!(c.shortcuts.is_empty(), "{:?}", c.shortcuts);
        // The player and the pages never listen at the same time.
        c.bind(Mute, parse("p"));
        assert_eq!(labels(&c, &[Mute, PlayTitle]), ["p", "p"]);
        // Search listens in both, and only one of them can have its old keys.
        c.bind(Search, parse("p"));
        assert_eq!(
            labels(&c, &[Search, Mute, PlayTitle]),
            ["p", "mod+k", "mod+k"]
        );
        c.bind(VolumeUp, parse("f8"));
        assert_eq!(labels(&c, &[VolumeUp, Keyboard]), ["f8", ""]);
        c.bind(Mute, None);
        assert_eq!(labels(&c, &[Mute]), [""]);
    }

    #[test]
    fn keys_that_lumen_needs_stay_free() {
        for keys in [
            "enter", "space", "left", "alt+left", "tab", "escape", "7", "mod+3", "f11", "mod+c",
            "mod+,", "pageup", "f22",
        ] {
            assert!(refused(Act::Mute, Chord::parse(keys).unwrap()), "{keys}");
        }
        for keys in ["ö", "?", "mod+j", "alt+k", "f5", "shift+m"] {
            assert!(!refused(Act::Mute, Chord::parse(keys).unwrap()), "{keys}");
        }
        assert!(refused(Act::Keyboard, Chord::parse("b").unwrap()));
        assert!(!refused(Act::Keyboard, Chord::parse("mod+b").unwrap()));
    }
}
