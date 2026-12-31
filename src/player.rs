//! One live playback per window. The UI never waits for a media open, a
//! progress request or the decoder. Replaced players finish their stop in the
//! background. Closing the window joins those workers before process exit.

mod decoder;
mod transport;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use rune::{NativeSurface, Waker};
use serde::{Deserialize, Serialize};

use crate::backend::playback::{Quality, Replan, Sample};
use crate::backend::{Client, Error};

use crate::model::{Id, Item, PlayMethod, SubtitleTrack};
use lumen_media::{Media, SubtitleStyle, Timeline};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub quality: String,
    pub skip_back: u8,
    pub skip_forward: u8,
    pub next_episode: bool,
    pub skip_intro: bool,
    pub audio_language: String,
    pub audio_device: String,
    pub subtitle_language: String,
    pub subtitle_scale: f32,
    pub subtitle_style: SubtitleStyle,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            quality: "auto".into(),
            skip_back: 10,
            skip_forward: 10,
            next_episode: true,
            skip_intro: false,
            audio_language: String::new(),
            audio_device: String::new(),
            subtitle_language: String::new(),
            subtitle_scale: 1.,
            subtitle_style: SubtitleStyle::default(),
        }
    }
}

pub struct Request {
    pub id: Id,
    pub library: Id,
    pub file: Option<Id>,
    pub restart: bool,
    pub room_position: Option<f64>,
    pub preparation: Option<crate::backend::party::Preparation>,
    pub prefs: Preferences,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub disposable: bool,
}

pub enum Command {
    Pause(bool),
    Volume(f32, bool),
    Speed(f32),
    SubtitleScale(f32),
    SubtitleStyle(SubtitleStyle),
    SubtitlePosition(u8),
    Seek(f64),
    Plan(Replan),
    Stop,
}

pub struct Info {
    pub session_id: String,
    pub prepared_episode: bool,
    pub method: PlayMethod,
    pub quality: String,
    pub active: Option<String>,
    pub qualities: Vec<Quality>,
    pub audio: usize,
    /// Ordered by the active plan. A route may expose a different set of
    /// subtitles from those listed on the file in the catalogue.
    pub subtitle_tracks: Vec<SubtitleTrack>,
    pub subtitle: Option<usize>,
    pub duration: f64,
    pub timeline: Timeline,
}

/// Session failures and local worker failures have different recovery paths.
#[derive(Debug)]
pub enum Problem {
    Server(Error),
    WorkerStopped,
    Stopped,
    Connection,
}

pub enum Update {
    Ready(Box<Item>, Info),
    Loading,
    Time {
        position: f64,
        buffered: f64,
        paused: bool,
        buffering: bool,
    },
    Problem(Problem),
    Warning(String),
    End,
}

struct Prepared {
    media: Media,
    item: Box<Item>,
    info: Info,
}

enum Input {
    Control(Command),
    Load(Box<Prepared>),
    Failed(Error),
    Rejected(Error),
    Disconnected(f64),
    Warning(String),
}

enum Work {
    Progress(Sample),
    FirstFrame,
    Replan(Replan, f64),
    Stop(Option<Sample>),
}

struct Sink {
    updates: Sender<Update>,
    wake: Option<Waker>,
}

impl Sink {
    fn push(&self, update: Update) {
        if self.updates.send(update).is_ok()
            && let Some(wake) = &self.wake
        {
            wake();
        }
    }
}

pub struct Player {
    pub profile_generation: u64,
    pub id: Id,
    pub surface: NativeSurface,
    commands: Sender<Input>,
    updates: Receiver<Update>,
    pub info: Option<Info>,
    pub error: Option<String>,
    pub loading: bool,
    /// Stays true across later stalls and track changes for this title.
    pub started: bool,
    pub buffered: f64,
    subtitle_position: u8,
    worker: Option<JoinHandle<Result<(), Problem>>>,
}

impl Player {
    pub fn spawn(
        client: Client,

        request: Request,
        wake: Option<Waker>,
        profile_generation: u64,
    ) -> Self {
        let surface = NativeSurface::new();
        if let Some(wake) = &wake {
            surface.set_waker(wake.clone());
        }
        let video = surface.clone();
        let id = request.id.clone();
        let (send, updates) = mpsc::channel();
        let (commands, rx) = mpsc::channel::<Input>();
        let feedback = commands.clone();
        let worker = thread::spawn(move || {
            let (work, network) = mpsc::channel();
            let decoder = decoder::Decoder::new(
                video,
                Sink {
                    updates: send,
                    wake: wake.clone(),
                },
                work,
                &request,
            );
            let session = thread::spawn(move || transport::run(client, request, network, feedback));
            decoder.run(rx);
            let result = session
                .join()
                .map_err(|_| Problem::WorkerStopped)
                .and_then(|result| result.map_err(Problem::Server));
            if let Some(wake) = wake {
                wake();
            }
            result
        });
        Self {
            profile_generation,
            id,
            surface,
            commands,
            updates,
            info: None,
            error: None,
            loading: true,
            started: false,
            buffered: 0.,
            subtitle_position: 100,
            worker: Some(worker),
        }
    }
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(Input::Control(command));
    }
    pub fn subtitle_position(&mut self, position: u8) {
        if self.subtitle_position != position {
            self.subtitle_position = position;
            self.send(Command::SubtitlePosition(position));
        }
    }
    pub fn take_update(&self) -> Option<Update> {
        match self.updates.try_recv() {
            Ok(msg) => Some(msg),
            Err(mpsc::TryRecvError::Disconnected) if self.error.is_none() => {
                Some(Update::Problem(Problem::Stopped))
            }
            _ => None,
        }
    }
    pub fn finished(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }
    pub fn join(mut self) -> Result<(), Problem> {
        self.send(Command::Stop);
        match self.worker.take().unwrap().join() {
            Ok(result) => result,
            Err(_) => Err(Problem::WorkerStopped),
        }
    }
}

/// The far end of a player without a decoder: what it was sent, and what it hears back.
#[cfg(test)]
pub struct Bench {
    commands: Receiver<Input>,
    pub updates: Sender<Update>,
}

#[cfg(test)]
impl Bench {
    pub fn sent(&self) -> Vec<Command> {
        self.commands
            .try_iter()
            .filter_map(|input| match input {
                Input::Control(command) => Some(command),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
impl Player {
    pub fn bench(id: &str, info: Info) -> (Self, Bench) {
        let (commands, received) = mpsc::channel();
        let (send, updates) = mpsc::channel();
        let player = Self {
            profile_generation: 0,
            id: id.into(),
            surface: NativeSurface::new(),
            commands,
            updates,
            info: Some(info),
            error: None,
            loading: false,
            started: true,
            buffered: 0.,
            subtitle_position: 100,
            worker: Some(thread::spawn(|| Ok(()))),
        };
        let bench = Bench {
            commands: received,
            updates: send,
        };
        (player, bench)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.send(Command::Stop);
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests;
