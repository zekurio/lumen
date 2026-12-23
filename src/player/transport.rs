//! Serializes Silo operations. HTTP latency cannot delay local controls,
//! frame delivery or libmpv event handling.

use super::{Client, Error, Info, Input, Item, Prepared, Request, Work};
use crate::backend::Result;
use crate::backend::playback::{Replan, Session, Start};
use crate::i18n::tr;
use lumen_media::{Capabilities, language_code};
use std::sync::mpsc::{Receiver, Sender};

struct Transport {
    client: Client,

    request: Request,
    item: Item,
    session: Session,
}

impl Transport {
    fn open(client: Client, request: Request) -> Result<Self> {
        let item = client.watch(&request.id, &request.library, request.file.as_deref())?;
        let version = &item.versions[0];
        let prefs = &request.prefs;
        let audio = if prefs.audio_language.is_empty() {
            None
        } else {
            version
                .audio_tracks
                .iter()
                .position(|a| language_code(&a.language) == language_code(&prefs.audio_language))
        };
        let mut session = Session::start(
            &client,
            &version.file_id,
            Start {
                capabilities: Capabilities {
                    keeps_hdr: crate::mpv::keeps_hdr(),
                },
                quality: prefs.quality.clone(),
                fixed_file: request.file.is_some(),
                preparation: request.preparation.clone(),
                position: request.room_position.or(request.restart.then_some(0.)),
                audio,
                disposable: request.disposable,
            },
        )?;
        // Only the plan's inventory uses the selection API's ordinal space.
        if prefs.subtitle_language == "off" && session.plan.subtitle_index().is_some() {
            session.replan(
                &Replan::Subtitle(None),
                session.plan.timeline.source_start_seconds,
            )?;
        } else if !prefs.subtitle_language.is_empty()
            && let Some(index) = session.plan.subtitle.inventory.iter().position(|s| {
                !s.unplayable
                    && language_code(&s.language) == language_code(&prefs.subtitle_language)
            })
            && session.plan.subtitle_index() != Some(index)
        {
            session.replan(
                &Replan::Subtitle(Some(index)),
                session.plan.timeline.source_start_seconds,
            )?;
        }
        Ok(Self {
            client,

            request,
            item,
            session,
        })
    }

    fn prepare(&mut self) -> Result<Box<Prepared>> {
        let plan = &self.session.plan;
        let effective = &plan.effective_media_file_id;
        if let Some(i) = self
            .item
            .versions
            .iter()
            .position(|v| v.file_id == *effective)
        {
            self.item.versions.swap(0, i);
        } else {
            self.item =
                self.client
                    .watch(&self.request.id, &self.request.library, Some(effective))?;
        }
        let mut item = self.item.clone();
        let duration = plan
            .source
            .duration_seconds
            .filter(|d| *d > 0.)
            .unwrap_or_else(|| f64::from(item.duration_seconds().unwrap_or(0)));
        if duration > 0. {
            item.versions[0].duration_seconds = (duration.round() as u32).max(1);
        }
        let info = Info {
            session_id: plan.session_id.clone(),
            prepared_episode: self.request.preparation.is_some(),
            method: plan.method()?,
            quality: self.session.quality.clone(),
            active: plan.active_quality.clone(),
            qualities: plan.available_qualities.clone(),
            audio: plan.audio(),
            subtitle_tracks: plan.subtitle.inventory.iter().map(|s| s.track()).collect(),
            subtitle: plan.subtitle_index(),
            duration,
            timeline: plan.timeline,
        };
        let media = self.session.media()?;
        Ok(Box::new(Prepared {
            media,
            item: Box::new(item),
            info,
        }))
    }

    fn replace_session(&mut self, position: f64) -> Result<()> {
        // A missing session can be replaced at the last confirmed source
        // position. An explicit 410 is never restarted automatically.
        let previous = &self.session;
        let subtitle = previous.plan.subtitle_index();
        let mut session = Session::start(
            &self.client,
            &previous.plan.effective_media_file_id,
            Start {
                capabilities: Capabilities {
                    keeps_hdr: crate::mpv::keeps_hdr(),
                },
                position: Some(position),
                audio: previous
                    .plan
                    .selected_tracks
                    .audio
                    .as_ref()
                    .map(|t| t.index),
                quality: previous.quality.clone(),
                fixed_file: self.request.file.is_some(),
                preparation: None,
                disposable: self.request.disposable,
            },
        )?;
        let selection =
            subtitle
                .and_then(|i| previous.plan.subtitle.inventory.get(i))
                .and_then(|old| {
                    session.plan.subtitle.inventory.iter().position(|t| {
                        match old.stored_subtitle_id {
                            Some(id) => t.stored_subtitle_id == Some(id),
                            None => t.track_id == old.track_id && t.stored_subtitle_id.is_none(),
                        }
                    })
                });
        if selection != session.plan.subtitle_index() {
            session.replan(&Replan::Subtitle(selection), position)?;
        }
        self.request.preparation = None;
        self.session = session;
        Ok(())
    }
}

fn transient(reason: &Error) -> bool {
    matches!(
        reason,
        Error::Timeout | Error::Connection | Error::Status(408 | 429 | 500.., _)
    )
}

pub(super) fn run(
    client: Client,

    request: Request,
    rx: Receiver<Work>,
    tx: Sender<Input>,
) -> Result<()> {
    let mut transport = match Transport::open(client, request) {
        Ok(value) => value,
        Err(reason) => {
            let _ = tx.send(Input::Failed(reason));
            return Ok(());
        }
    };
    let mut misses = 0;
    let mut prepare = true;
    let mut replacements = 0;
    loop {
        if prepare {
            match transport.prepare() {
                Ok(plan) => {
                    if tx.send(Input::Load(plan)).is_err() {
                        break;
                    }
                    let _ = transport.session.event("plan_selected");
                }
                Err(reason) => {
                    let _ = tx.send(Input::Failed(reason));
                    break;
                }
            }
            prepare = false;
        }
        let Ok(work) = rx.recv() else {
            break;
        };
        let (result, position) = match work {
            Work::Stop(sample) => return transport.session.stop(sample),
            Work::FirstFrame => {
                let _ = transport.session.event("first_frame");
                continue;
            }
            Work::Progress(sample) => {
                let result = transport.session.progress(sample);
                if result.as_ref().is_err_and(transient) {
                    misses += 1;
                    if misses == 1 {
                        let _ = tx.send(Input::Warning(tr("player_error.progress").into()));
                    }
                    // A control-plane outage alone need not interrupt a
                    // healthy buffered stream. Continue sampling its clock.
                    continue;
                } else {
                    misses = 0;
                }
                (result, sample.position)
            }
            Work::Replan(op, position) => {
                if matches!(op, Replan::Failure(_)) {
                    let _ = transport.session.event("plan_failed");
                }
                let session = &mut transport.session;
                let result = session.replan(&op, position);
                if matches!(
                    op,
                    Replan::Subtitle(_)
                        | Replan::StoredSubtitle { .. }
                        | Replan::Audio(_)
                        | Replan::Quality(_)
                ) && matches!(result, Err(Error::Rejected(_) | Error::Status(422, _)))
                {
                    let _ = tx.send(Input::Rejected(result.unwrap_err()));
                    continue;
                }
                prepare = result.is_ok();
                if prepare
                    && let Replan::StoredSubtitle { file, id } = op
                    && (session.plan.effective_media_file_id != file
                        || session
                            .plan
                            .stored_index(&id)
                            .is_none_or(|i| Some(i) != session.plan.subtitle_index()))
                {
                    let _ = tx.send(Input::Warning(tr("player_error.subtitle_version").into()));
                }
                (result, position)
            }
        };
        if let Err(mut reason) = result {
            if matches!(reason, Error::Status(410, _) | Error::PausedTimeout) {
                transport.session.ended();
            } else if matches!(reason, Error::Status(404, _) | Error::InstallationChanged)
                && replacements < 2
            {
                transport.session.ended();
                match transport.replace_session(position) {
                    Ok(()) => {
                        replacements += 1;
                        prepare = true;
                        continue;
                    }
                    Err(error) => reason = error,
                }
            }
            if transient(&reason)
                || matches!(reason, Error::InstallationChanged) && replacements < 2
            {
                if tx.send(Input::Disconnected(position)).is_err() {
                    break;
                }
                continue;
            }
            let _ = tx.send(Input::Failed(reason));
            break;
        }
    }
    transport.session.stop(None)
}
