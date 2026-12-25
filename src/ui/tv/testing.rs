//! A television without a screen, for the tests of the pages: press a key and ask where the
//! remote is.

use std::time::{Duration, Instant};

use rune::{Cx, El, Env, Key, Runtime};

use super::keyboard::{self, Cap};
use crate::app::{self, State};
use crate::ui;

pub struct Remote {
    pub rt: Runtime<State>,
}

impl Remote {
    /// The window at 1080p, showing the page of the state's route.
    pub fn new(s: State) -> Self {
        Self::showing(s, ui::view)
    }

    pub fn showing(mut s: State, view: fn(&State, &mut Cx<State>) -> El) -> Self {
        s.connection.tv_mode = true;
        let mut rt = Runtime::new(s, view, (1920., 1080.), Env::default());
        rt.configure(rune::runtime::api::RuntimeConfig {
            on_focus: Some(app::controller::on_focus),
            on_key_capture: Some(app::on_key_capture),
            ..Default::default()
        });
        rt.on_key = Some(app::on_key);
        rt.poll = Some(app::poll);
        for &face in ui::font::FILES {
            rt.add_font(face);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        let mut remote = Remote { rt };
        remote.settle();
        remote
    }

    pub fn settle(&mut self) {
        for _ in 0..4 {
            self.rt.frame(0.1);
        }
    }

    pub fn press(&mut self, key: Key) {
        self.rt.key(key.into());
        self.settle();
    }

    pub fn walk(&mut self, keys: impl IntoIterator<Item = Key>) {
        for key in keys {
            self.press(key);
        }
    }

    /// Walks over the open keyboard to a key and presses it.
    pub fn tap(&mut self, cap: Cap) {
        for arrow in keyboard::way(&self.rt.state, cap) {
            self.rt.key(arrow.into());
            self.rt.frame(0.1);
        }
        self.press(Key::Enter);
    }

    /// The key of the element with focus, or an empty text.
    pub fn focus(&self) -> String {
        self.rt
            .elements()
            .into_iter()
            .find(|e| e.focused && !e.exiting)
            .and_then(|e| e.key)
            .unwrap_or_default()
    }

    pub fn shows(&self, key: &str) -> bool {
        self.rt
            .elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    /// All the words on screen.
    pub fn words(&self) -> String {
        let texts = self.rt.elements().into_iter().filter(|e| !e.exiting);
        texts.filter_map(|e| e.text).collect::<Vec<_>>().join("\n")
    }

    /// Runs until a job has brought what the test waits for.
    pub fn wait(&mut self, done: impl Fn(&State) -> bool) {
        let start = Instant::now();
        while !done(&self.rt.state) {
            assert!(start.elapsed() < Duration::from_secs(8), "{}", self.words());
            std::thread::sleep(Duration::from_millis(5));
            self.rt.frame(0.05);
        }
        self.settle();
    }
}
