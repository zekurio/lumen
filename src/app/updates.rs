//! Application-wide update checks. A profile change resets Silo jobs, not an
//! in-flight download. Changing channels drops this mailbox instead.
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use lumen_updater::{
    Channel, Check, Preferences, Release,
    install::{self, Platform},
};
use rune::{Tx, Waker};

use super::{Route, SettingsPane, State};
use crate::i18n::{tr, trf};
use crate::ui::kit::overlay::Toast;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const INTERVAL: f64 = 6. * 3600.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Unpublished,
    Current,
    Available,
    Downloading(u8),
    Ready,
    Installing,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(Channel),
    JoinRc,
    LeaveRc,
    ToggleAutomatic,
    Check,
    Notes,
    Download,
    Install,
}

enum Event {
    Checked(Check),
    Progress(u8),
    Downloaded(PathBuf),
    Quit,
    Failed,
}

struct Offer {
    version: String,
    release: Release,
    downloaded: Option<PathBuf>,
}

pub struct Updates {
    prefs: Preferences,
    path: Option<PathBuf>,
    platform: Option<Platform>,
    status: Status,
    offer: Option<Offer>,
    candidate: Option<String>,
    last: Option<Instant>,
    displayed_minutes: Option<u64>,
    next: Option<f64>,
    inbox: Option<Receiver<Event>>,
    notify: bool,
    quit: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            prefs: Preferences::for_install(VERSION, None),
            path: None,
            platform: None,
            status: Status::Idle,
            offer: None,
            candidate: None,
            last: None,
            displayed_minutes: None,
            next: None,
            inbox: None,
            notify: false,
            quit: false,
        }
    }
}

impl Updates {
    pub(super) fn load() -> Self {
        if cfg!(any(test, debug_assertions)) || option_env!("LUMEN_OFFICIAL_BUILD") != Some("1") {
            return Self::default();
        }
        let Some(dir) = crate::config::app_dir() else {
            return Self::default();
        };
        let path = dir.join("updates.toml");
        let previous = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok());
        let updates = Self {
            prefs: Preferences::for_install(VERSION, previous),
            path: Some(path),
            platform: Some(install::platform()),
            ..Self::default()
        };
        updates.save();
        updates
    }

    #[cfg(test)]
    pub fn enable_for_test(&mut self) {
        self.platform = Some(Platform::AppImage);
        self.prefs.select(Channel::Stable);
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        if let Err(e) = toml::to_string(&self.prefs)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                std::fs::create_dir_all(path.parent().unwrap())?;
                std::fs::write(&temp, text)?;
                std::fs::rename(&temp, path)
            })
        {
            let _ = std::fs::remove_file(temp);
            eprintln!("lumen: could not save update preferences: {e}");
        }
    }

    pub fn channel(&self) -> Channel {
        self.prefs.channel
    }
    pub fn rc_target(&self) -> Option<&str> {
        self.prefs.rc_target.as_deref()
    }
    pub fn candidate(&self) -> Option<&str> {
        self.candidate.as_deref()
    }
    pub fn automatic(&self) -> bool {
        self.prefs.automatic
    }
    pub fn enabled(&self) -> bool {
        self.platform.is_some()
    }
    pub fn managed(&self) -> bool {
        self.platform == Some(Platform::External)
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn version(&self) -> Option<&str> {
        self.offer.as_ref().map(|o| o.version.as_str())
    }
    pub fn downgrade(&self) -> bool {
        self.offer.as_ref().is_some_and(|o| o.release.downgrade())
    }
    pub fn last_check(&self) -> Option<u64> {
        self.last.map(|t| t.elapsed().as_secs() / 60)
    }

    fn work(
        &mut self,
        wake: Option<Waker>,
        run: impl FnOnce(&dyn Fn(Event) -> bool) -> std::io::Result<Event> + Send + 'static,
    ) {
        let (sender, inbox) = mpsc::channel();
        self.inbox = Some(inbox);
        std::thread::spawn(move || {
            let send = |event| {
                if sender.send(event).is_err() {
                    return false;
                }
                if let Some(wake) = &wake {
                    wake();
                }
                true
            };
            send(run(&send).unwrap_or(Event::Failed));
        });
    }

    fn check(&mut self, wake: Option<Waker>) {
        self.inbox = None;
        self.offer = None;
        self.candidate = None;
        self.notify = false;
        self.next = None;
        let Some(platform) = self.platform else {
            return;
        };
        // Headless settings tests must never contact GitHub.
        if self.path.is_none() {
            return;
        }
        self.status = Status::Checking;
        let prefs = self.prefs.clone();
        self.work(wake, move |_| prefs.check(platform).map(Event::Checked));
    }

    fn download(&mut self, wake: Option<Waker>) {
        if self.status != Status::Available || self.managed() {
            return;
        }
        let Some(offer) = &self.offer else { return };
        let release = offer.release.clone();
        self.status = Status::Downloading(0);
        self.notify = false;
        self.work(wake, move |send| {
            let dir = crate::artwork::cache_root()
                .filter(|d| d.is_absolute())
                .ok_or_else(|| std::io::Error::other("no cache directory"))?;
            release
                .download(&dir.join("updates"), |p| send(Event::Progress(p)))
                .map(Event::Downloaded)
        });
    }

    fn finish(&mut self, event: Event, now: f64, wake: Option<Waker>) {
        if !matches!(event, Event::Progress(_)) {
            self.inbox = None;
            self.next = Some(now + INTERVAL);
        }
        match event {
            Event::Checked(check) => {
                self.last = Some(Instant::now());
                self.prefs.record(&check);
                self.save();
                self.candidate = check.candidate;
                if let Some(release) = check.offer {
                    self.offer = Some(Offer {
                        version: release.version(),
                        release,
                        downloaded: None,
                    });
                    self.status = Status::Available;
                    self.notify = true;
                    if self.automatic() && !self.downgrade() {
                        self.download(wake);
                    }
                } else {
                    self.status = if check.published {
                        Status::Current
                    } else {
                        Status::Unpublished
                    };
                }
            }
            Event::Downloaded(path) => {
                if let Some(offer) = &mut self.offer {
                    offer.downloaded = Some(path);
                    self.status = Status::Ready;
                    self.notify = true;
                }
            }
            Event::Quit => self.quit = true,
            Event::Failed => {
                self.status = Status::Failed;
                self.next = Some(now + 1800.);
            }
            Event::Progress(p) => self.status = Status::Downloading(p),
        }
    }
}

fn playing(s: &State) -> bool {
    matches!(s.route, Route::Player(_)) || s.player.is_some() || !s.stopping.is_empty()
}

pub fn act(s: &mut State, tx: &mut Tx, action: Action) {
    let playing = playing(s);
    let u = &mut s.updates;
    if !u.enabled() || u.status == Status::Installing {
        return;
    }
    let wake = s.jobs.wake.clone();
    match action {
        Action::Select(channel) => u.prefs.select(channel),
        Action::LeaveRc => u.prefs.select(Channel::Stable),
        Action::JoinRc => {
            if !u.candidate.as_deref().is_some_and(|v| u.prefs.join(v)) {
                return;
            }
        }
        Action::ToggleAutomatic => {
            u.prefs.automatic = !u.prefs.automatic;
            u.save();
            if u.automatic() && !u.downgrade() {
                u.download(wake);
            }
            return;
        }
        Action::Check => {
            if u.inbox.is_none() {
                u.check(wake);
            }
            return;
        }
        Action::Notes => {
            if let Some(offer) = &u.offer
                && tx.open_url(&offer.release.notes()).is_err()
            {
                s.toasts.push(Toast::error(tr("about.browser_failed")), tx);
            }
            return;
        }
        Action::Download => return u.download(wake),
        Action::Install => {
            if playing {
                s.toasts.push(Toast::new(tr("updates.playing")), tx);
                return;
            }
            if u.status == Status::Ready
                && !u.managed()
                && let Some(offer) = &u.offer
                && let Some(path) = offer.downloaded.clone()
            {
                let release = offer.release.clone();
                u.status = Status::Installing;
                u.work(wake, move |_| release.launch(&path).map(|()| Event::Quit));
            }
            return;
        }
    }
    u.last = None;
    u.save();
    u.check(wake);
}

pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let playing = playing(s);
    let u = &mut s.updates;
    if u.path.is_none() {
        return false;
    }
    let mut changed = false;
    while let Some(inbox) = &u.inbox {
        let event = match inbox.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Disconnected) => Event::Failed,
            Err(TryRecvError::Empty) => break,
        };
        u.finish(event, now, s.jobs.wake.clone());
        changed = true;
    }
    if u.quit && !playing {
        tx.quit();
        return true;
    }
    if u.inbox.is_none() && !u.quit {
        let due = *u.next.get_or_insert(now + 15.);
        if now >= due {
            u.check(s.jobs.wake.clone());
            changed = true;
        } else {
            tx.wake_at(due);
        }
    }
    if matches!(s.route, Route::Settings(SettingsPane::About))
        && let Some(last) = u.last
    {
        let elapsed = last.elapsed().as_secs();
        let minutes = elapsed / 60;
        changed |= u.displayed_minutes.replace(minutes) != Some(minutes);
        tx.wake_at(now + (60 - elapsed % 60) as f64);
    }
    if u.notify && !playing {
        u.notify = false;
        if !matches!(s.route, Route::Settings(SettingsPane::About))
            && let Some(version) = u.version()
        {
            let message = if u.status == Status::Ready {
                trf!("updates.ready", version)
            } else {
                trf!("updates.available", version)
            };
            s.toasts.push(
                Toast::new(message).action(tr("updates.title"), "updates"),
                tx,
            );
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::tests::TempDir, ui};
    use rune::{Env, Runtime};

    #[test]
    fn switching_channels_discards_downloads_but_switching_profiles_does_not() {
        let mut rt = Runtime::new(State::default(), ui::view, crate::SIZE, Env::default());
        let (sender, inbox) = mpsc::channel();
        rt.update(move |s, _| {
            s.updates.enable_for_test();
            s.updates.inbox = Some(inbox);
            s.clear_profile();
        });
        sender.send(Event::Progress(30)).unwrap();
        rt.update(|s, tx| act(s, tx, Action::Select(Channel::Nightly)));
        assert!(sender.send(Event::Downloaded("stale".into())).is_err());
        assert!(rt.state.updates.inbox.is_none());
        assert_eq!(rt.state.updates.channel(), Channel::Nightly);
    }

    #[test]
    fn playback_blocks_restart() {
        let mut rt = Runtime::new(State::default(), ui::view, crate::SIZE, Env::default());
        rt.update(|s, tx| {
            s.updates.enable_for_test();
            s.route = Route::Player("film".into());
            act(s, tx, Action::Install);
            assert_eq!(s.toasts.current().unwrap().message, tr("updates.playing"));
            assert!(!s.updates.quit);
        });
    }

    #[test]
    fn update_settings_round_trip_outside_the_server_preferences() {
        let dir = TempDir::new("updates");
        let path = dir.0.join("updates.toml");
        let mut updates = Updates {
            path: Some(path.clone()),
            ..Default::default()
        };
        updates.prefs.select(Channel::Nightly);
        updates.prefs.automatic = false;
        updates.save();
        let prefs: Preferences = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(prefs, updates.prefs);
        assert!(!dir.0.join("connection.toml").exists());
    }
}
