//! Background completions run on the window thread in poll. Replacing the
//! mailbox cuts off outstanding work when a server or profile is left.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use rune::{Tx, Waker};

use super::State;

type Completion = Box<dyn FnOnce(&mut State, &mut Tx) + Send>;

pub struct Jobs {
    inbox: Receiver<Completion>,
    sender: Sender<Completion>,
    pub wake: Option<Waker>,
    pending: usize,
}

impl Default for Jobs {
    fn default() -> Self {
        let (sender, inbox) = mpsc::channel();
        Self {
            sender,
            inbox,
            wake: None,
            pending: 0,
        }
    }
}

impl Jobs {
    pub fn reset(&mut self) {
        *self = Self {
            wake: self.wake.clone(),
            ..Self::default()
        };
    }

    pub fn run<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        finish: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) {
        let sender = self.sender.clone();
        let wake = self.wake.clone();
        self.pending += 1;
        thread::spawn(move || {
            let value = work();
            if sender
                .send(Box::new(move |s, tx| finish(s, value, tx)))
                .is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }
}

pub fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(finish) = s.jobs.inbox.try_recv() {
        s.jobs.pending -= 1;
        finish(s, tx);
        changed = true;
    }
    if s.jobs.pending > 0 && s.jobs.wake.is_none() {
        tx.wake_after(std::time::Duration::from_millis(32));
    }
    changed
}
