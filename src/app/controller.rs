//! Gamepads share Rune's normal key routing, including editor and modal behaviour.
//! Device discovery and blocking reads stay off the window thread.
use gilrs::{Axis, Button, EventType, Gilrs};
use rune::{Key, KeyEvent, MediaKey, Mods, Tx};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

use super::{Route, State, keys};

pub struct Controller {
    input: mpsc::Receiver<Button>,
    running: Arc<AtomicBool>,
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Controller {
    #[cfg(test)]
    pub fn simulated() -> (mpsc::SyncSender<Button>, Self) {
        let (send, input) = mpsc::sync_channel(16);
        (
            send,
            Self {
                input,
                running: Arc::new(AtomicBool::new(true)),
            },
        )
    }

    fn start(wake: rune::Waker) -> Self {
        let (send, input) = mpsc::sync_channel(16);
        let running = Arc::new(AtomicBool::new(true));
        let active = running.clone();
        std::thread::spawn(move || {
            let Ok(mut pads) = Gilrs::new() else {
                eprintln!("lumen: could not initialize gamepad support");
                return;
            };
            let emit = |button| {
                if send.try_send(button).is_ok() {
                    wake();
                }
            };
            let mut held = None;
            while active.load(Ordering::Relaxed) {
                let timeout = held
                    .as_ref()
                    .map_or(Duration::from_millis(500), |h: &Hold| {
                        h.next.saturating_duration_since(Instant::now())
                    });
                if let Some(event) = pads.next_event_blocking(Some(timeout)) {
                    let id = event.id;
                    match event.event {
                        EventType::ButtonPressed(button, _) if !direction(button) => emit(button),
                        EventType::Disconnected => {
                            if held.as_ref().is_some_and(|h| h.id == id) {
                                held = None;
                            }
                        }
                        EventType::ButtonPressed(..)
                        | EventType::ButtonReleased(..)
                        | EventType::AxisChanged(Axis::LeftStickX | Axis::LeftStickY, ..) => {
                            let pad = pads.gamepad(id);
                            let dir = [
                                Button::DPadLeft,
                                Button::DPadRight,
                                Button::DPadUp,
                                Button::DPadDown,
                            ]
                            .into_iter()
                            .find(|&b| pad.is_pressed(b))
                            .or_else(|| {
                                stick(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY))
                            });
                            if let Some(button) = dir {
                                if !held
                                    .as_ref()
                                    .is_some_and(|h| h.id == id && h.button == button)
                                {
                                    emit(button);
                                    held = Some(Hold {
                                        id,
                                        button,
                                        next: Instant::now() + Duration::from_millis(380),
                                    });
                                }
                            } else if held.as_ref().is_some_and(|h| h.id == id) {
                                held = None;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(h) = &mut held
                    && Instant::now() >= h.next
                {
                    emit(h.button);
                    h.next = Instant::now() + Duration::from_millis(105);
                }
            }
        });
        Self { input, running }
    }
}

struct Hold {
    id: gilrs::GamepadId,
    button: Button,
    next: Instant,
}

fn direction(b: Button) -> bool {
    matches!(
        b,
        Button::DPadLeft | Button::DPadRight | Button::DPadUp | Button::DPadDown
    )
}

fn stick(x: f32, y: f32) -> Option<Button> {
    if x.abs().max(y.abs()) < 0.55 {
        None
    } else if x.abs() >= y.abs() {
        Some(if x > 0. {
            Button::DPadRight
        } else {
            Button::DPadLeft
        })
    } else {
        Some(if y > 0. {
            Button::DPadUp
        } else {
            Button::DPadDown
        })
    }
}

/// Drop queued input as soon as the OS deactivates the window. An element's
/// focus callback can run after the next poll, even with a key already queued.
pub fn on_focus(s: &mut State, focused: bool, tx: &mut Tx) {
    s.tv.focused.set(focused);
    if focused {
        super::requests::window_focused(s, tx.clock());
    } else {
        s.tv.controller = None;
    }
}

pub fn poll(s: &mut State, tx: &mut Tx) {
    if !s.tv_mode() || !s.tv.focused.get() || rune::is_headless() {
        s.tv.controller = None;
        return;
    }
    if s.tv.controller.is_none()
        && let Some(wake) = &s.jobs.wake
    {
        s.tv.controller = Some(Controller::start(wake.clone()));
    }
    let typing = s.tv.typing();
    let Some(pad) = &s.tv.controller else { return };
    for button in pad.input.try_iter() {
        if let Some(event) = key(
            button,
            typing,
            matches!(s.route, Route::Player(_)),
            tx.text_focused(),
        ) {
            tx.send_key(event);
        }
    }
}

pub(crate) fn key(button: Button, typing: bool, playing: bool, editing: bool) -> Option<KeyEvent> {
    use Button::*;
    let mut mods = Mods::default();
    let key = match button {
        DPadUp => Key::Up,
        DPadDown => Key::Down,
        DPadLeft => Key::Left,
        DPadRight => Key::Right,
        South if editing && !typing => keys::PAD_KEYBOARD,
        South => Key::Enter,
        East => Key::Escape,
        West if editing => Key::Backspace,
        West if playing => Key::Media(MediaKey::PlayPause),
        West => Key::ContextMenu,
        North if typing => keys::PAD_KEYBOARD,
        // Enter would press the key under the remote.
        North | Start if editing => {
            mods.ctrl = true;
            mods.cmd = true;
            Key::Enter
        }
        North if playing => keys::PAD_SUBTITLES,
        North => keys::PAD_SEARCH,
        Start if playing => Key::Media(MediaKey::PlayPause),
        Start => keys::PAD_SIDEBAR,
        Select => Key::Function(11),
        LeftTrigger | RightTrigger if playing && !editing => Key::Media(if button == LeftTrigger {
            MediaKey::Rewind
        } else {
            MediaKey::FastForward
        }),
        LeftTrigger | RightTrigger => {
            mods.shift = button == LeftTrigger;
            Key::Tab
        }
        _ => return None,
    };
    Some(KeyEvent { key, mods })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_events_reach_the_editor_and_are_dropped_on_window_blur() {
        let (send, pad) = Controller::simulated();
        let mut s = State::default();
        s.connection.tv_mode = true;
        let mut rt = rune::Runtime::new(s, crate::ui::view, crate::SIZE, rune::Env::default());
        rt.configure(rune::runtime::api::RuntimeConfig {
            on_focus: Some(on_focus),
            on_key_capture: Some(super::super::on_key_capture),
            ..Default::default()
        });
        rt.on_key = Some(super::super::on_key);
        rt.poll = Some(super::super::poll);
        rt.frame(0.);
        rt.window_focus(true);
        rt.frame(0.1);
        rt.update(|s, _| s.tv.controller = Some(pad));
        // The page opens its keyboard by itself.
        assert!(rt.state.tv.typing());
        for b in [
            Button::DPadUp,
            Button::South,
            Button::South,
            Button::DPadRight,
            Button::South,
            Button::West,
            Button::West,
            Button::East,
        ] {
            send.send(b).unwrap();
            rt.frame(0.1);
        }
        assert_eq!(rt.state.screens.signin.address.text, "t");
        assert!(!rt.state.tv.typing());
        send.send(Button::South).unwrap();
        rt.frame(0.1);
        assert!(rt.state.tv.typing());
        send.send(Button::North).unwrap();
        rt.frame(0.1);
        assert!(!rt.state.tv.typing());
        send.send(Button::West).unwrap();
        rt.window_focus(false);
        rt.frame(0.1);
        assert!(rt.state.tv.controller.is_none());
        assert_eq!(rt.state.screens.signin.address.text, "t");
    }

    /// Start sends what is typed, whether the keyboard is open or not.
    #[test]
    fn start_submits_a_field() {
        for close in [false, true] {
            let mut remote = crate::ui::tv::testing::Remote::new(State::default());
            let (send, pad) = Controller::simulated();
            remote.rt.window_focus(true);
            remote.settle();
            remote.rt.update(|s, _| s.tv.controller = Some(pad));
            if close {
                send.send(Button::East).unwrap();
                remote.settle();
            }
            assert_eq!(remote.rt.state.tv.typing(), !close);
            send.send(Button::Start).unwrap();
            remote.settle();
            assert!(remote.rt.state.screens.signin.missing.address);
            assert!(!remote.rt.state.tv.typing());
            assert_eq!(remote.focus(), "signin-address-input");
        }
    }

    #[test]
    fn stick_ignores_drift_and_selects_one_direction() {
        assert_eq!(stick(-0.2, 0.3), None);
        assert_eq!(stick(-0.8, 0.7), Some(Button::DPadLeft));
        assert_eq!(stick(0.1, 1.), Some(Button::DPadUp));
        assert_eq!(stick(0., -1.), Some(Button::DPadDown));
    }
}
