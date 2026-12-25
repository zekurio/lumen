//! Own the core on one thread. All UI and server times are in source seconds.
//! Only reads and seeks at the mpv boundary use the plan's player timeline.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use super::Problem;
use super::{
    Command, Input, Media, NativeSurface, Prepared, Replan, Request, Sample, Sink, Timeline,
    Update, Work,
};
use crate::backend::ErrorMessage;
use crate::i18n::{tr, trf};
use crate::mpv::{Event, Mpv};
use lumen_media::SubtitleSource;

const HEARTBEAT: Duration = Duration::from_secs(10);
const DISPLAY: Duration = Duration::from_millis(125);
const MAX_OUTAGE: Duration = Duration::from_secs(120);

/// Backoff is part of the command loop, never a sleep on the HTTP thread.
/// Back and Stop cancel it as soon as the command arrives.
struct Outage {
    started: Instant,
    due: Option<Instant>,
    delay: Duration,
}

impl Outage {
    fn new(now: Instant) -> Self {
        Self {
            started: now,
            due: None,
            delay: Duration::from_secs(1),
        }
    }

    fn retry(&mut self, now: Instant) {
        self.due = Some(now + self.delay);
        self.delay = (self.delay * 2).min(Duration::from_secs(15));
    }
}

pub(super) struct Decoder {
    video: NativeSurface,
    ui: Sink,
    server: Sender<Work>,
    core: Option<Mpv>,
    pending: Option<Media>,
    // Reuse a direct stream only if Silo grants the very same URL, file,
    // audio track and timeline after a subtitle-only request.
    direct: Option<(url::Url, Option<String>, usize)>,
    switching_subtitle: bool,
    timeline: Option<Timeline>,
    generation: u64,
    duration: f64,
    position: f64,
    paused: bool,
    volume: f32,
    muted: bool,
    speed: f32,
    scale: f32,
    style: super::SubtitleStyle,
    subtitle_position: u8,
    audio_device: String,
    changing: bool,
    queued: Option<Command>,
    started: bool,
    seeking: Option<f64>,
    outage: Option<Outage>,
    last_drop: Option<(Instant, f64)>,
    stalled: Option<Instant>,
    progressive: bool,
    last_sample: Option<Sample>,
    reported: Instant,
    displayed: Instant,
    opened: Instant,
}

impl Decoder {
    pub fn new(video: NativeSurface, ui: Sink, server: Sender<Work>, request: &Request) -> Self {
        let now = Instant::now();
        Self {
            video,
            ui,
            server,
            core: None,
            pending: None,
            direct: None,
            switching_subtitle: false,
            timeline: None,
            generation: 0,
            duration: 0.,
            position: 0.,
            paused: request.room_position.is_some(),
            volume: request.volume,
            muted: request.muted,
            speed: request.speed,
            scale: request.prefs.subtitle_scale,
            style: request.prefs.subtitle_style.clone(),
            subtitle_position: 100,
            audio_device: request.prefs.audio_device.clone(),
            changing: true,
            queued: None,
            started: false,
            seeking: None,
            outage: None,
            last_drop: None,
            stalled: None,
            progressive: false,
            last_sample: None,
            reported: now,
            displayed: now,
            opened: now,
        }
    }

    pub fn run(mut self, rx: Receiver<Input>) {
        loop {
            let wait = if let Some(outage) = &mut self.outage
                && let Some(due) = outage.due
            {
                let now = Instant::now();
                if self.paused {
                    // A viewer may leave a disconnected player paused.
                    outage.started = now;
                    Duration::from_secs(1)
                } else if now.duration_since(outage.started) >= MAX_OUTAGE {
                    self.ui.push(Update::Problem(Problem::Connection));
                    break;
                } else if now >= due {
                    outage.due = None;
                    self.change(Replan::Reconnect, self.position);
                    continue;
                } else {
                    due - now
                }
            } else if self.core.is_some() && !self.changing {
                if self.paused && self.started && self.seeking.is_none() {
                    Duration::from_millis(250)
                } else {
                    Duration::from_millis(16)
                }
            } else {
                Duration::from_secs(1)
            };
            match rx.recv_timeout(wait) {
                Ok(Input::Control(Command::Stop)) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Input::Control(cmd)) => self.control(cmd),
                Ok(Input::Load(plan)) => self.load(*plan),
                Ok(Input::Disconnected(position)) => self.disconnected(position),
                Ok(Input::Rejected(error)) => {
                    self.switching_subtitle = false;
                    self.changing = false;
                    self.ui.push(Update::Warning(error.message()));
                    if let Some(core) = &self.core {
                        let _ = core.pause(self.paused);
                    }
                    self.publish(false);
                }
                Ok(Input::Failed(error)) => {
                    self.ui.push(Update::Problem(Problem::Server(error)));
                    break;
                }
                Ok(Input::Warning(text)) => self.ui.push(Update::Warning(text)),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if self.changing {
                continue;
            }
            if self.advance() {
                self.ui.push(Update::End);
                break;
            }
            if self.started
                && !self.changing
                && let Some(cmd) = self.queued.take()
            {
                self.control(cmd);
            }
        }
        let _ = self.server.send(Work::Stop(self.last_sample));
    }

    fn load(&mut self, plan: Prepared) {
        let Prepared { media, item, info } = plan;
        let direct = media.original.then(|| {
            (
                media.url.clone(),
                item.versions.first().map(|v| v.file_id.clone()),
                media.audio,
            )
        });
        if std::mem::take(&mut self.switching_subtitle)
            && direct.is_some()
            && self.direct == direct
            && self.timeline.is_some_and(|prev| {
                prev.timeline_offset_seconds == info.timeline.timeline_offset_seconds
            })
            && let Some(core) = &self.core
            && core.tracks(&media).is_ok()
        {
            self.timeline = Some(info.timeline);
            self.duration = info.duration;
            self.changing = false;
            self.position = info
                .timeline
                .source_position(core.number(c"time-pos").unwrap_or(media.start));
            self.ui.push(Update::Ready(item, info));
            self.publish(false);
            let _ = self.server.send(Work::FirstFrame);
            self.report();
            return;
        }
        self.direct = direct;
        self.timeline = Some(info.timeline);
        self.position = info.timeline.source_start_seconds;
        self.duration = info.duration;
        self.progressive = !media.original && !media.hls;
        self.generation += 1;
        self.started = false;
        self.seeking = None;
        self.stalled = None;
        self.changing = false;
        self.opened = Instant::now();
        // Detach the old renderer before another one can publish to its surface.
        self.core.take();
        self.ui.push(Update::Ready(item, info));
        match Mpv::open(&media, self.video.clone(), self.generation) {
            Ok(core) => {
                if !self.audio_device.is_empty() && core.select_output(&self.audio_device).is_err()
                {
                    self.ui
                        .push(Update::Warning(tr("player_error.audio_device").into()));
                }
                if core.subtitle_style(&self.style).is_err() {
                    self.ui
                        .push(Update::Warning(tr("player_error.subtitle_settings").into()));
                }
                self.core = Some(core);
                self.pending = Some(media);
            }
            Err(reason) => self.recover("decoder_failure", decoder_message(reason)),
        }
    }

    fn change(&mut self, op: Replan, at: f64) {
        self.switching_subtitle = matches!(op, Replan::Subtitle(_) | Replan::StoredSubtitle { .. })
            && self.direct.is_some()
            && self.core.is_some()
            && self.started
            && self.seeking.is_none();
        if !self.switching_subtitle {
            if let Some(core) = &self.core {
                let _ = core.pause(true);
            }
            self.ui.push(Update::Loading);
        }
        self.changing = true;
        let _ = self.server.send(Work::Replan(op, at));
    }

    fn recover(&mut self, class: &'static str, reason: String) {
        #[cfg(test)]
        eprintln!("Decoder recovery {class}, {reason}");
        self.ui
            .push(Update::Warning(trf!("player_error.rerouting", reason)));
        self.core.take();
        self.pending.take();
        self.change(Replan::Failure(class), self.position);
    }

    fn disconnected(&mut self, position: f64) {
        self.changing = true;
        self.core.take();
        self.pending.take();
        self.position = position;
        self.seeking = None;
        self.ui.push(Update::Loading);
        let now = Instant::now();
        if self.outage.is_none() {
            self.ui
                .push(Update::Warning(tr("player_error.reconnecting").into()));
        }
        self.outage
            .get_or_insert_with(|| Outage::new(now))
            .retry(now);
    }

    fn dropped_stream(&mut self) {
        let position = self.seeking.unwrap_or(self.position);
        let now = Instant::now();
        // Only a progressive remux that repeatedly stops at the same
        // point is evidence of a bad route. Original HTTP and HLS stay
        // eligible after a transport failure, even a repeated one.
        if self.progressive
            && let Some((last, at)) = self.last_drop.replace((now, position))
            && now.duration_since(last) < Duration::from_secs(30)
            && (position - at).abs() < 1.
        {
            self.recover(
                "progressive_drop_repeated",
                tr("player_error.stream_stopped").into(),
            );
        } else {
            self.disconnected(position);
        }
    }

    fn control(&mut self, cmd: Command) {
        if let Command::Seek(at) = cmd {
            self.last_drop = None;
            if self.outage.as_ref().is_some_and(|o| o.due.is_some()) {
                self.position = at;
                return;
            }
        }
        if (self.changing || !self.started) && matches!(cmd, Command::Seek(_) | Command::Plan(_)) {
            self.queued = Some(cmd);
            return;
        }
        let available = self
            .core
            .as_ref()
            .filter(|_| (!self.changing || self.switching_subtitle) && self.pending.is_none());
        let result = match cmd {
            Command::Pause(value) => {
                self.paused = value;
                // `advance` starts the clock once there is a picture.
                let result = available
                    .filter(|_| self.started)
                    .map_or(Ok(()), |p| p.pause(value));
                if result.is_ok() && self.started && self.seeking.is_none() && !self.changing {
                    self.report();
                    self.publish(false);
                }
                result
            }
            Command::Volume(level, muted) => {
                self.volume = level;
                self.muted = muted;
                available.map_or(Ok(()), |p| p.volume(level).and_then(|_| p.mute(muted)))
            }
            Command::Speed(speed) => {
                self.speed = speed;
                available.map_or(Ok(()), |p| p.speed(speed))
            }
            Command::SubtitleScale(scale) => {
                self.scale = scale;
                available.map_or(Ok(()), |p| p.subtitle_scale(scale))
            }
            Command::SubtitleStyle(style) => {
                self.style = style;
                available.map_or(Ok(()), |p| p.subtitle_style(&self.style))
            }
            Command::SubtitlePosition(position) => {
                self.subtitle_position = position;
                available.map_or(Ok(()), |p| p.subtitle_position(position))
            }
            Command::Plan(op) => {
                self.change(op, self.position);
                return;
            }
            Command::Seek(at) => {
                if let (Some(p), Some(local)) =
                    (available, self.timeline.and_then(|t| t.local_seek(at)))
                    && p.seek(local).is_ok()
                {
                    self.seeking = Some(at);
                    self.opened = Instant::now();
                    return;
                }
                self.change(Replan::Seek, at);
                return;
            }
            Command::Stop => return,
        };
        if let Err(message) = result {
            self.ui.push(Update::Warning(message));
        }
    }

    fn report(&mut self) {
        let sample = Sample {
            position: self.position,
            paused: self.paused,
        };
        self.last_sample = Some(sample);
        self.reported = Instant::now();
        let _ = self.server.send(Work::Progress(sample));
    }

    fn publish(&mut self, buffering: bool) {
        let ahead = self
            .core
            .as_ref()
            .and_then(|p| p.number(c"demuxer-cache-duration"))
            .unwrap_or(0.);
        self.ui.push(Update::Time {
            position: self.position,
            buffered: self.position + ahead.max(0.),
            paused: self.paused,
            buffering,
        });
        self.displayed = Instant::now();
    }

    /// True only at a natural end. A failed open must never mark a title as
    /// watched or advance a series.
    fn advance(&mut self) -> bool {
        let Some(core) = &self.core else { return false };
        let mut restarted = false;
        while let Some(event) = core.event() {
            match event {
                Event::Loaded => {
                    let Some(media) = self.pending.take() else {
                        continue;
                    };
                    if let Err(reason) = core.tracks(&media) {
                        let class = if matches!(media.subtitle, SubtitleSource::Embedded(_)) {
                            "subtitle_embedded_failed"
                        } else {
                            "decoder_failure"
                        };
                        self.recover(class, decoder_message(reason));
                        return false;
                    }
                    if let Err(reason) = core
                        .volume(self.volume)
                        .and_then(|_| core.mute(self.muted))
                        .and_then(|_| core.speed(self.speed))
                        .and_then(|_| core.subtitle_scale(self.scale))
                        .and_then(|_| core.subtitle_position(self.subtitle_position))
                    {
                        self.recover("decoder_failure", reason);
                        return false;
                    }
                }
                Event::Restart => restarted = true,
                Event::End => {
                    if !self.started {
                        self.recover("decoder_failure", tr("player_error.no_frames").into());
                        return false;
                    }
                    if self.duration > 0.
                        && self.seeking.unwrap_or(self.position) < self.duration - 2.
                    {
                        self.dropped_stream();
                        return false;
                    }
                    if self.duration > 0. {
                        self.last_sample = Some(Sample {
                            position: self.duration,
                            paused: false,
                        });
                    }
                    return true;
                }
                Event::Failed(reason) => {
                    if self.started {
                        self.dropped_stream();
                    } else {
                        self.recover("decoder_failure", decoder_message(reason));
                    }
                    return false;
                }
            }
        }
        if core.failed()
            || ((!self.started || self.seeking.is_some())
                && self.opened.elapsed() > Duration::from_secs(45))
        {
            self.recover("decoder_failure", tr("player_error.decoder_stopped").into());
            return false;
        }
        if self.pending.is_some()
            || !core.shown()
            || (self.seeking.is_some() && !restarted && core.flag(c"seeking"))
        {
            return false;
        }
        if !restarted
            && self.started
            && self.seeking.is_none()
            && (self.displayed.elapsed() < DISPLAY
                || self.paused && self.reported.elapsed() < HEARTBEAT)
        {
            return false;
        }
        let Some(time) = core.number(c"time-pos") else {
            return false;
        };
        let timeline = self.timeline.unwrap();
        self.position = timeline.source_position(time);
        let buffering = core.flag(c"paused-for-cache");
        if buffering && !self.paused {
            if self.stalled.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(15) {
                self.dropped_stream();
                return false;
            }
        } else {
            self.stalled = None;
        }
        let immediate = !self.started || self.seeking.is_some();
        if !self.started {
            // The first frame takes the longest. The clock waits for it, so none are late.
            if let Err(reason) = core.pause(self.paused) {
                self.recover("decoder_failure", reason);
                return false;
            }
            self.outage = None;
            let _ = self.server.send(Work::FirstFrame);
            self.started = true;
        }
        self.seeking = None;
        self.last_sample = Some(Sample {
            position: self.position,
            paused: self.paused,
        });
        if immediate || self.reported.elapsed() >= HEARTBEAT {
            self.report();
        }
        self.publish(buffering);
        false
    }
}

fn decoder_message(error: lumen_mpv::Error) -> String {
    use lumen_mpv::Error;
    match error {
        Error::Native(message) => return message,
        Error::DolbyVision => tr("player_error.dolby_vision"),
        Error::AudioMissing => tr("player_error.audio_missing"),
        Error::SubtitleMissing => tr("player_error.subtitle_missing"),
        Error::AudioDisconnected => tr("player_error.audio_disconnected"),
        Error::EngineStopped => tr("player_error.engine_stopped"),
        Error::File => tr("player_error.file"),
        Error::Renderer => tr("player_error.renderer"),
    }
    .into()
}
