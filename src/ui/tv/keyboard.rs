//! The on-screen keyboard: a panel across the bottom of the window that types into the text field
//! with focus. The field keeps the focus, so a real keyboard goes on working, and the panel shows
//! the text itself because it may lie over the field.
//!
//! It takes the keys in [`capture`], which Rune runs before anything else, also in a dialog.

use std::rc::Rc;

use rune::{Edge, El, Key, KeyEvent, Mods, TextEdit, Transition, Tx, col, el, row, text};

use crate::app::{Route, Session, State, keys::Act};
use crate::i18n::{self, tr};
use crate::theme::{
    Theme,
    tok::{motion, radius, space},
};
use crate::ui::font;
use crate::ui::kit::controls::EditAccess;

pub type OnText = Rc<dyn Fn(&mut State, &mut Tx)>;

/// A text field as the panel sees it.
pub struct Field {
    /// The key of the field's frame. The editor inside is `{key}-input`.
    pub key: String,
    pub label: String,
    pub hint: String,
    pub secret: bool,
    pub access: EditAccess,
    pub change: Option<OnText>,
    pub submit: Option<OnText>,
    /// What submitting does, in a word: "Connect". Without one the key only says "Done".
    pub action: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Shift {
    #[default]
    Off,
    /// For the next letter.
    Once,
    Locked,
}

/// The open panel. It holds no text of a password, only how long it is, until the viewer asks to
/// see it.
pub struct Board {
    field: Rc<Field>,
    shown: String,
    look: bool,
    signs: bool,
    shift: Shift,
    cursor: Cursor,
}

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    Char(char),
    Shift,
    Signs,
    Space,
    Delete,
    Clear,
    Look,
    Done,
}

/// A key and where it is, in columns and lines.
#[derive(Clone, Copy)]
pub struct Place {
    pub cap: Cap,
    pub column: usize,
    pub line: usize,
    pub wide: usize,
    pub tall: usize,
}

impl Place {
    pub fn new(cap: Cap, column: usize, line: usize) -> Self {
        Place {
            cap,
            column,
            line,
            wide: 1,
            tall: 1,
        }
    }

    fn on_line(&self, line: usize) -> bool {
        (self.line..self.line + self.tall).contains(&line)
    }

    fn in_column(&self, column: usize) -> bool {
        (self.column..self.column + self.wide).contains(&column)
    }
}

/// The key under the remote. It remembers the column and the line the remote moves along, so that
/// a wide or tall key gives it back to where it came from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cursor {
    pub at: usize,
    column: usize,
    line: usize,
}

impl Cursor {
    pub fn on(keys: &[Place], at: usize) -> Self {
        Cursor {
            at,
            column: keys[at].column + (keys[at].wide - 1) / 2,
            line: keys[at].line,
        }
    }

    /// Follows an arrow. False when there is no key that way.
    pub fn step(&mut self, keys: &[Place], arrow: &Key) -> bool {
        let from = &keys[self.at];
        let ahead = |i: &usize| {
            let key = &keys[*i];
            match arrow {
                Key::Left => key.on_line(self.line) && key.column < from.column,
                Key::Right => key.on_line(self.line) && key.column > from.column,
                Key::Up => key.in_column(self.column) && key.line < from.line,
                _ => key.in_column(self.column) && key.line >= from.line + from.tall,
            }
        };
        let ways = (0..keys.len()).filter(ahead);
        let next = match arrow {
            Key::Left => ways.max_by_key(|&i| keys[i].column),
            Key::Right => ways.min_by_key(|&i| keys[i].column),
            Key::Up => ways.max_by_key(|&i| keys[i].line),
            _ => ways.min_by_key(|&i| keys[i].line),
        };
        let Some(next) = next else {
            return false;
        };
        let key = &keys[next];
        self.at = next;
        match arrow {
            Key::Left | Key::Right => self.column = key.column + (key.wide - 1) / 2,
            Key::Up => self.line = key.line + key.tall - 1,
            _ => self.line = key.line,
        }
        true
    }
}

const ENGLISH: [&str; 4] = ["1234567890!", "qwertyuiop?", "asdfghjkl'#", "⇧zxcvbnm.-@"];
const GERMAN: [&str; 4] = ["1234567890ß", "qwertzuiopü", "asdfghjklöä", "⇧yxcvbnm.-@"];
const SIGNS: [&str; 4] = ["éèàáóñçåø€§", "!\"#$%&'()*+", "=?\\|~^`<>[]", "⇧{};äöüß.-@"];
const LAST: [char; 4] = ['/', ':', '_', ','];

const COLUMNS: usize = 11;
/// The first key under the remote: the middle of the letters, which is near to all of them.
const HOME: usize = 2 * COLUMNS + 4;

/// How many characters the panel shows. Of a longer text it is the end, where typing goes on.
const SHOWN: usize = 44;

/// The width of the keys, and of the text over them.
const WIDTH: f32 = 960.;
const CAP_W: f32 = 66.;
const CAP_H: f32 = 44.;
const GAP: f32 = 6.;
const SIDE_W: f32 = 162.;
const TEXT_H: f32 = 44.;
const KEYS_H: f32 = 5. * CAP_H + 4. * GAP;
pub const HEIGHT: f32 = space::S3 + TEXT_H + space::S2 + KEYS_H + space::S5;
/// The part of a field that the arrows leave from.
const EDGE: f32 = 40.;

fn places(signs: bool, secret: bool) -> Vec<Place> {
    let lines = match (signs, i18n::code()) {
        (true, _) => SIGNS,
        (false, "de") => GERMAN,
        (false, _) => ENGLISH,
    };
    let one = Place::new;
    let mut keys = Vec::with_capacity(54);
    for (line, caps) in lines.iter().enumerate() {
        for (column, c) in caps.chars().enumerate() {
            let cap = if c == '⇧' { Cap::Shift } else { Cap::Char(c) };
            keys.push(one(cap, column, line));
        }
    }
    keys.push(Place {
        wide: 2,
        ..one(Cap::Signs, 0, 4)
    });
    keys.push(Place {
        wide: 5,
        ..one(Cap::Space, 2, 4)
    });
    for (i, c) in LAST.into_iter().enumerate() {
        keys.push(one(Cap::Char(c), 7 + i, 4));
    }
    // A password has one key more, to look at it.
    let tall = if secret { 1 } else { 2 };
    keys.push(Place {
        tall,
        ..one(Cap::Delete, COLUMNS, 0)
    });
    keys.push(one(Cap::Clear, COLUMNS, tall));
    if secret {
        keys.push(one(Cap::Look, COLUMNS, 2));
    }
    keys.push(Place {
        tall: 2,
        ..one(Cap::Done, COLUMNS, 3)
    });
    keys
}

impl Board {
    fn places(&self) -> Vec<Place> {
        places(self.signs, self.field.secret)
    }

    /// A line starts again at its other end. Up and down hold, because the panel ends there.
    fn step(&mut self, arrow: &Key) {
        let keys = self.places();
        if self.cursor.step(&keys, arrow) || !matches!(arrow, Key::Left | Key::Right) {
            return;
        }
        let back = if *arrow == Key::Left {
            Key::Right
        } else {
            Key::Left
        };
        while self.cursor.step(&keys, &back) {}
    }

    fn letter(&self, c: char) -> char {
        let mut upper = c.to_uppercase();
        match (self.shift, upper.next(), upper.next()) {
            // An ß would become two letters.
            (Shift::Once | Shift::Locked, Some(one), None) => one,
            _ => c,
        }
    }
}

fn input(field: &Field) -> String {
    format!("{}-input", field.key)
}

fn edge(field: &Field) -> String {
    format!("{}-edge", field.key)
}

/// Moves focus to the field keyed `key` and opens the panel with it. For a page where typing is
/// the only thing anyone could want.
pub fn arrive(s: &mut State, key: &str, tx: &mut Tx) {
    // In a panel the field may already have the focus, as the first control there.
    if let Some(field) = s.tv.field.clone().filter(|field| field.key == key)
        && tx.focused() == Some(input(&field).as_str())
    {
        open(s, &field);
        return;
    }
    s.tv.arriving = Some(key.to_owned());
    tx.focus_when_shown(format!("{key}-input"), true);
}

fn open(s: &mut State, field: &Rc<Field>) {
    let edit = (field.access)(s);
    edit.set_caret(edit.text.len());
    s.tv.by_hand = false;
    s.tv.keyboard = Some(Board {
        field: field.clone(),
        shown: String::new(),
        look: false,
        signs: false,
        shift: Shift::Off,
        cursor: Cursor::on(&places(false, field.secret), HOME),
    });
    show(s);
}

/// Brings the text on the panel up to date.
fn show(s: &mut State) {
    let Some((field, look)) = s.tv.keyboard.as_ref().map(|b| (b.field.clone(), b.look)) else {
        return;
    };
    let typed = &(field.access)(s).text;
    let count = typed.chars().count();
    let shown = if field.secret && !look {
        "•".repeat(count.min(SHOWN))
    } else if count > SHOWN {
        let tail = typed.chars().skip(count - SHOWN + 1);
        std::iter::once('…').chain(tail).collect()
    } else {
        typed.clone()
    };
    if let Some(board) = &mut s.tv.keyboard {
        board.shown = shown;
    }
}

fn edit(s: &mut State, tx: &mut Tx, change: impl FnOnce(&mut TextEdit)) {
    let Some(field) = s.tv.keyboard.as_ref().map(|b| b.field.clone()) else {
        return;
    };
    change((field.access)(s));
    if let Some(told) = &field.change {
        told(s, tx);
    }
    show(s);
}

fn delete(s: &mut State, tx: &mut Tx) {
    edit(s, tx, |edit| {
        edit.key(&Key::Backspace.into(), None);
    });
}

fn submit(s: &mut State, field: &Field, tx: &mut Tx) {
    s.tv.keyboard = None;
    if let Some(submit) = &field.submit {
        submit(s, tx);
    }
}

fn press(s: &mut State, tx: &mut Tx) {
    let Some(board) = &mut s.tv.keyboard else {
        return;
    };
    let cap = board.places()[board.cursor.at].cap;
    // Holding the button down must not fill a field, but it may empty one.
    if tx.key_repeat() && cap != Cap::Delete {
        return;
    }
    match cap {
        Cap::Char(c) => {
            let c = board.letter(c);
            if board.shift == Shift::Once {
                board.shift = Shift::Off;
            }
            edit(s, tx, |edit| {
                edit.insert(c.encode_utf8(&mut [0; 4]));
            });
        }
        Cap::Space => edit(s, tx, |edit| {
            edit.insert(" ");
        }),
        Cap::Delete => delete(s, tx),
        Cap::Clear => edit(s, tx, |edit| {
            edit.clear();
        }),
        Cap::Shift => {
            board.shift = match board.shift {
                Shift::Off => Shift::Once,
                Shift::Once => Shift::Locked,
                Shift::Locked => Shift::Off,
            };
        }
        Cap::Signs => board.signs = !board.signs,
        Cap::Look => {
            board.look = !board.look;
            show(s);
        }
        Cap::Done => {
            let field = board.field.clone();
            submit(s, &field, tx);
        }
    }
}

fn plain(mods: Mods) -> bool {
    !(mods.ctrl || mods.cmd || mods.alt || mods.logo || mods.shift)
}

/// The keys that belong to the panel while it is open. Anything typed goes on to the field.
pub fn capture(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(board) = &mut s.tv.keyboard else {
        return false;
    };
    if tx.focused() != Some(input(&board.field).as_str()) || ev.key == Key::Tab {
        s.tv.keyboard = None;
        return false;
    }
    if ev.key == Key::Enter && (ev.mods.ctrl || ev.mods.cmd) {
        let field = board.field.clone();
        submit(s, &field, tx);
        return true;
    }
    if s.connection.pressed(Act::Keyboard, ev, tx) {
        s.tv.keyboard = None;
        return true;
    }
    if !plain(ev.mods) {
        return false;
    }
    match ev.key {
        Key::Left | Key::Right | Key::Up | Key::Down => board.step(&ev.key),
        Key::Enter => press(s, tx),
        Key::Backspace | Key::ContextMenu => delete(s, tx),
        Key::Escape | Key::BrowserBack => s.tv.keyboard = None,
        _ => return false,
    }
    true
}

/// Makes a field's frame work with a remote: Enter opens the panel and the arrows leave the field.
pub fn attach(frame: El, field: Rc<Field>) -> El {
    // Rune's arrows belong to the caret while an editor has focus. A spot at the start of the
    // field takes the focus for the one key that leaves, and from there it goes to whatever lies
    // in that direction. The middle of a wide field would lead to the last of the buttons below.
    let from = field.clone();
    let spot = el()
        .key(edge(&field))
        .absolute(0., 0.)
        .w(EDGE)
        .h_full()
        .focusable(true)
        .tab_index(-1)
        .no_focus_ring()
        .a11y_hidden()
        .on_focus_change(move |s: &mut State, on: bool, tx: &mut Tx| {
            if !on {
                s.tv.leaving = None;
                return;
            }
            match &s.tv.leaving {
                Some((left, arrow)) if left.key == from.key => {
                    tx.send_key(arrow.clone().into());
                    // Rune gives the focus back to an editor that still claims it.
                    (from.access)(s).focused = false;
                }
                _ => tx.focus(input(&from), true),
            }
        });
    frame
        .child(spot)
        .on_key_preview(move |s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if !tx.text_focused() {
                return false;
            }
            if ev.key == Key::Enter && (ev.mods.ctrl || ev.mods.cmd) {
                submit(s, &field, tx);
                return true;
            }
            let opens = s.connection.pressed(Act::Keyboard, ev, tx);
            if !opens && !plain(ev.mods) {
                return false;
            }
            match ev.key {
                // Whoever typed on a real keyboard sends the text with it too.
                Key::Enter if s.tv.by_hand => return false,
                _ if opens || ev.key == Key::Enter => {
                    if !tx.key_repeat() {
                        open(s, &field);
                    }
                }
                Key::Left | Key::Right if s.tv.by_hand => return false,
                Key::Up | Key::Down | Key::Left | Key::Right => {
                    s.tv.leaving = Some((field.clone(), ev.key.clone()));
                    tx.focus(edge(&field), true);
                }
                _ => return false,
            }
            true
        })
}

/// Gives an arrow that led nowhere back to the field it came from.
pub fn stay(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !matches!(ev.key, Key::Up | Key::Down | Key::Left | Key::Right) {
        return false;
    }
    let Some((field, _)) = s.tv.leaving.take() else {
        return false;
    };
    // Left goes on to the sidebar.
    let sidebar = ev.key == Key::Left
        && s.session == Session::SignedIn
        && !matches!(s.route, Route::Player(_))
        && !s.screens.party.open
        && tx.focus_within("page-content");
    let stays = !sidebar && tx.focused() == Some(edge(&field).as_str());
    if stays {
        (field.access)(s).focused = true;
        tx.focus(input(&field), true);
    }
    stays
}

/// Called when a field gains or loses the focus.
pub fn focus(s: &mut State, on: bool, field: &Rc<Field>) {
    s.tv.by_hand = false;
    s.tv.field = on.then(|| field.clone());
    if on && s.tv.arriving.take().is_some_and(|key| key == field.key) {
        open(s, field);
    }
}

/// Called when a real keyboard changed a field's text. The panel would only be in the way.
pub fn typed(s: &mut State) {
    s.tv.keyboard = None;
    s.tv.by_hand = true;
}

/// Closes the panel when its field is gone or has lost the focus.
pub fn poll(s: &mut State, tx: &Tx) -> bool {
    let lost =
        s.tv.keyboard
            .as_ref()
            .is_some_and(|b| !tx.text_focused() || tx.focused() != Some(input(&b.field).as_str()));
    if lost {
        s.tv.keyboard = None;
    }
    lost
}

fn draw(t: &Theme, board: &Board, key: &Place, lit: bool) -> El {
    let word = |word: &str| (word.to_owned(), font::SETTING);
    let (label, style) = match key.cap {
        Cap::Char(c) => (board.letter(c).to_string(), font::HEAD_L),
        Cap::Shift => word(tr("keyboard.shift")),
        Cap::Signs => (
            if board.signs { "abc" } else { "&?!" }.to_owned(),
            font::SETTING,
        ),
        Cap::Space => word(tr("keyboard.space")),
        Cap::Delete => word(tr("keyboard.delete")),
        Cap::Clear => word(tr("keyboard.clear")),
        Cap::Look if board.look => word(tr("keyboard.hide")),
        Cap::Look => word(tr("keyboard.show")),
        Cap::Done => match &board.field.action {
            Some(action) => word(action),
            None => word(tr("keyboard.done")),
        },
    };
    let held = key.cap == Cap::Shift && board.shift != Shift::Off;
    let (fill, ink) = if lit {
        (t.fg, t.bg)
    } else if key.cap == Cap::Done || held && board.shift == Shift::Locked {
        (t.accent, t.on_accent)
    } else if held {
        (t.surface_3, t.accent_text)
    } else if matches!(key.cap, Cap::Char(_) | Cap::Space) {
        (t.surface_3, t.fg)
    } else {
        (t.surface_2, t.fg_2)
    };
    let span = |n: usize, size: f32| n as f32 * (size + GAP) - GAP;
    let (x, w) = if key.column == COLUMNS {
        (WIDTH - SIDE_W, SIDE_W)
    } else {
        (key.column as f32 * (CAP_W + GAP), span(key.wide, CAP_W))
    };
    row()
        .absolute(x, key.line as f32 * (CAP_H + GAP))
        .size(w, span(key.tall, CAP_H))
        .center()
        .radius(radius::R2)
        .fill(fill)
        .child(text(label).font(style).color(ink))
}

/// The panel, when it is open.
pub fn panel(s: &State, t: &Theme, height: f32) -> Option<El> {
    let board = s.tv.keyboard.as_ref()?;
    let empty = board.shown.is_empty();
    let typed = if empty {
        text(board.field.hint.clone()).color(t.fg_4)
    } else {
        text(board.shown.clone()).color(t.fg)
    };
    let caret = el().size(2., 28.).fill(t.accent);
    let line = row()
        .key("tv-keyboard-text")
        .w(WIDTH)
        .h(TEXT_H)
        .items_center()
        .child(
            text(board.field.label.clone())
                .font(font::SETTING)
                .color(t.fg_3)
                .pr(space::S5),
        )
        .children(empty.then(|| caret.clone().mr(space::S1)))
        .child(typed.font(font::HEAD_L))
        .children((!empty).then(|| caret.ml(2.)));
    let keys = board.places();
    let caps = keys
        .iter()
        .enumerate()
        .map(|(i, key)| draw(t, board, key, i == board.cursor.at));
    Some(
        col()
            .key("tv-keyboard")
            .absolute(0., height - HEIGHT)
            .w_full()
            .h(HEIGHT)
            .pt(space::S3)
            .gap(space::S2)
            .fill(t.surface_1)
            .border_sides([1., 0., 0., 0.], t.line_2)
            .child(line.instant_changes())
            .items_center()
            .child(el().size(WIDTH, KEYS_H).instant_changes().children(caps))
            .inert()
            .animated_changes()
            .transition(Transition::move_edge(Edge::Bottom).fade_last(0.01))
            .transition_motion(motion::SETTLE, motion::SNAP),
    )
}

/// The shortest way over the open panel to a key.
#[cfg(test)]
pub fn way(s: &State, cap: Cap) -> Vec<Key> {
    let board = s.tv.keyboard.as_ref().expect("the keyboard is open");
    let keys = board.places();
    let mut ways = std::collections::VecDeque::from([(board.cursor, Vec::new())]);
    let mut seen = std::collections::HashSet::new();
    while let Some((cursor, way)) = ways.pop_front() {
        if keys[cursor.at].cap == cap {
            return way;
        }
        for arrow in [Key::Left, Key::Right, Key::Up, Key::Down] {
            let mut next = cursor;
            if next.step(&keys, &arrow) && seen.insert((next.at, next.column, next.line)) {
                let mut way = way.clone();
                way.push(arrow);
                ways.push_back((next, way));
            }
        }
    }
    panic!("no way to {cap:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kit::{Button, controls::TextField};
    use crate::ui::tv::testing::Remote;
    use rune::Cx;
    use std::collections::HashSet;

    fn typed(remote: &Remote) -> &str {
        &remote.rt.state.screens.signin.address.text
    }

    /// A page with a dialog over it. Keys never reach the page or the window from there.
    fn dialog(s: &State, cx: &mut Cx<State>) -> El {
        super::super::configure(s, cx);
        let mut t = s.theme(false);
        t.tv = true;
        cx.press_on_return();
        let form = col()
            .w(400.)
            .directional_focus()
            .modal(true, |_: &mut State| {})
            .child(
                TextField::new("name", "Name", &s.screens.signin.address, |s| {
                    &mut s.screens.signin.address
                })
                .on_submit(|s, _| s.fullscreen.set(true))
                .action("Join")
                .build(&t),
            )
            .child(
                Button::new("Join")
                    .build(&t)
                    .key("join")
                    .on_press(|_: &mut State| {}),
            );
        col()
            .w_full()
            .h_full()
            .child(form)
            .children(panel(s, &t, cx.window_height()))
            .on_key_preview(super::super::preview)
    }

    #[test]
    fn a_field_in_a_dialog() {
        let mut remote = Remote::showing(State::default(), dialog);
        assert_eq!(remote.focus(), "name-input");
        assert!(!remote.rt.state.tv.typing());
        remote.press(Key::Enter);
        assert!(remote.words().contains("Join"));
        remote.tap(Cap::Char('h'));
        remote.tap(Cap::Char('i'));
        assert_eq!(typed(&remote), "hi");
        remote.press(Key::Escape);
        assert!(!remote.rt.state.tv.typing());
        // The arrows leave the field once the keyboard is gone, and nothing lies above it.
        remote.press(Key::Up);
        assert_eq!(remote.focus(), "name-input");
        remote.press(Key::Down);
        assert_eq!(remote.focus(), "join");
        remote.press(Key::Up);
        assert_eq!(remote.focus(), "name-input");
        remote.press(Key::Enter);
        remote.tap(Cap::Done);
        assert!(remote.rt.state.fullscreen.get());
        assert!(!remote.rt.state.tv.typing());
        assert_eq!(remote.focus(), "name-input");
    }

    #[test]
    fn umlauts_and_shift() {
        i18n::set("de");
        let mut remote = Remote::new(State::default());
        assert!(remote.words().contains("Verbinden"));
        remote.tap(Cap::Shift);
        remote.tap(Cap::Char('ü'));
        for c in ['b', 'e', 'r'] {
            remote.tap(Cap::Char(c));
        }
        remote.tap(Cap::Space);
        remote.tap(Cap::Shift);
        remote.tap(Cap::Shift);
        for c in ['z', 'y', 'ß'] {
            remote.tap(Cap::Char(c));
        }
        remote.tap(Cap::Shift);
        remote.tap(Cap::Char('ö'));
        remote.tap(Cap::Signs);
        remote.tap(Cap::Char('€'));
        assert_eq!(typed(&remote), "Über ZYßö€");
        remote.tap(Cap::Delete);
        remote.press(Key::ContextMenu);
        assert_eq!(typed(&remote), "Über ZYß");
        remote.tap(Cap::Clear);
        assert_eq!(typed(&remote), "");
    }

    #[test]
    fn a_real_keyboard_needs_no_panel() {
        let mut remote = Remote::new(State::default());
        assert!(remote.rt.state.tv.typing());
        remote.press(Key::Text("file:///x".into()));
        assert_eq!(typed(&remote), "file:///x");
        assert!(!remote.rt.state.tv.typing());
        // The arrows are the caret's again.
        remote.press(Key::Left);
        remote.press(Key::Text("y".into()));
        assert_eq!(typed(&remote), "file:///yx");
        remote.press(Key::Enter);
        assert!(!remote.rt.state.tv.typing());
        assert!(
            remote.rt.state.screens.signin.busy || remote.rt.state.screens.signin.problem.is_some()
        );
    }

    #[test]
    fn a_password_shows_only_on_request() {
        fn view(s: &State, cx: &mut Cx<State>) -> El {
            super::super::configure(s, cx);
            let mut t = s.theme(false);
            t.tv = true;
            let field = TextField::new("word", "Password", &s.screens.signin.password, |s| {
                &mut s.screens.signin.password
            });
            col()
                .w_full()
                .h_full()
                .child(field.secret(true).build(&t))
                .children(panel(s, &t, cx.window_height()))
                .on_mount(|s: &mut State, tx: &mut Tx| arrive(s, "word", tx))
        }
        let mut remote = Remote::showing(State::default(), view);
        for c in ['a', 'b', 'c'] {
            remote.tap(Cap::Char(c));
        }
        assert_eq!(remote.rt.state.screens.signin.password.text, "abc");
        let shown = |remote: &Remote| remote.rt.state.tv.keyboard.as_ref().unwrap().shown.clone();
        assert_eq!(shown(&remote), "•••");
        remote.tap(Cap::Look);
        assert!(remote.words().contains("abc"));
        remote.tap(Cap::Look);
        assert_eq!(shown(&remote), "•••");
        assert!(!remote.words().contains("abc"));
    }

    #[test]
    fn every_key_is_within_reach() {
        for language in ["en", "de"] {
            i18n::set(language);
            let mut typable = HashSet::new();
            for signs in [false, true] {
                for secret in [false, true] {
                    let keys = places(signs, secret);
                    for line in 0..5 {
                        let filled: usize = keys
                            .iter()
                            .filter(|k| k.on_line(line))
                            .map(|k| k.wide)
                            .sum();
                        assert_eq!(filled, COLUMNS + 1, "{language} {signs} {line}");
                    }
                    let mut found = HashSet::from([HOME]);
                    let mut open = vec![Cursor::on(&keys, HOME)];
                    while let Some(cursor) = open.pop() {
                        for arrow in [Key::Left, Key::Right, Key::Up, Key::Down] {
                            let mut next = cursor;
                            if next.step(&keys, &arrow) && found.insert(next.at) {
                                open.push(next);
                            }
                        }
                    }
                    assert_eq!(found.len(), keys.len());
                    typable.extend(keys.iter().filter_map(|k| match k.cap {
                        Cap::Char(c) => Some(c),
                        _ => None,
                    }));
                }
            }
            for c in ('!'..='~')
                .filter(|c| !c.is_uppercase())
                .chain("äöüß".chars())
            {
                assert!(typable.contains(&c), "{language} has no {c}");
            }
        }
    }
}
