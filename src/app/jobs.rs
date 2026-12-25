//! Background completions run on the window thread in poll. Replacing the
//! mailbox cuts off outstanding work when a server or profile is left.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;

use rune::{Tx, Waker};

use super::State;

type Completion = Box<dyn FnOnce(&mut State, &mut Tx) + Send>;
type Task = Box<dyn FnOnce() + Send>;

/// Tests run side by side in one process and share the pool, which a window has to itself. Windows
/// takes two seconds to refuse a connection, so a few of them could hold up all the others.
const POOL_WORKERS: usize = if cfg!(test) { 64 } else { 6 };

struct WorkerPool {
    queue: Mutex<VecDeque<Task>>,
    ready: Condvar,
}

impl WorkerPool {
    fn global() -> &'static Arc<Self> {
        static POOL: OnceLock<Arc<WorkerPool>> = OnceLock::new();
        POOL.get_or_init(|| {
            let pool = Arc::new(WorkerPool {
                queue: Mutex::default(),
                ready: Condvar::new(),
            });
            for _ in 0..POOL_WORKERS {
                let p = pool.clone();
                thread::spawn(move || {
                    loop {
                        let task = {
                            let mut q = p.queue.lock().unwrap();
                            loop {
                                if let Some(task) = q.pop_front() {
                                    break task;
                                }
                                q = p.ready.wait(q).unwrap();
                            }
                        };
                        task();
                    }
                });
            }
            pool
        })
    }

    fn spawn(&self, task: Task) {
        self.queue.lock().unwrap().push_back(task);
        self.ready.notify_one();
    }
}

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

    /// Whether every result has arrived.
    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.pending == 0
    }

    pub fn run<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        finish: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) {
        let sender = self.sender.clone();
        let wake = self.wake.clone();
        self.pending += 1;
        WorkerPool::global().spawn(Box::new(move || {
            let value = work();
            if sender
                .send(Box::new(move |s, tx| finish(s, value, tx)))
                .is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        }));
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
