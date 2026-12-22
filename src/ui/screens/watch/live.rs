//! Bridge the existing Rune controls to one active decoder. The UI owns no
//! session URLs. A title change always creates a fresh command mailbox.

use rune::{Cx, El, SurfaceFit, Tx, col, el, row, text};
use std::time::Duration;

use super::{Action, Playback, corner, drag_band, finish, leave, player, routed};
use crate::app::{State, online};
use crate::backend::{Error, playback::Replan};
use crate::i18n::{tr, trf};
use crate::player::{Command, Player, Request, Update};
use crate::theme::{Theme, tok::space};
use crate::ui::{
    font, icons,
    kit::{self, Button, overlay::Toast},
};

fn retire(s: &mut State) {
    s.online.subtitles.reset();
    if let Some(old) = s.player.take() {
        old.send(Command::Stop);
        s.stopping.push(old);
    }
    s.screens.watch.id = None;
}

/// Also run off the player route. A stop may be acknowledged after Back,
/// and the next Home or detail response must include that last sample.
pub(crate) fn retire_finished(s: &mut State, tx: &mut Tx) -> bool {
    if s.player
        .as_ref()
        .is_some_and(|p| Some(p.id.as_str()) != routed(s) || s.is_demo())
    {
        retire(s);
        if routed(s).is_none() && s.screens.watch.take_fullscreen() {
            tx.set_full_screen(false);
        }
    }
    let mut changed = false;
    let mut i = 0;
    while i < s.stopping.len() {
        if !s.stopping[i].finished() {
            i += 1;
            continue;
        }
        let result = s.stopping.swap_remove(i).join();
        if !s.is_demo() && s.session == crate::app::Session::SignedIn {
            if let Err(reason) = result {
                s.toasts.push(
                    Toast::error(trf!(
                        "Could not confirm playback stopped. {reason}",
                        reason = reason.message(),
                    )),
                    tx,
                );
            }
            s.online.refresh();
            changed = true;
        }
    }
    if !s.stopping.is_empty() {
        tx.wake_after(Duration::from_millis(100));
    }
    changed
}

pub(super) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let Some(id) = routed(s).map(str::to_owned) else {
        return false;
    };
    let mut changed = false;
    if s.player.is_none() {
        // A server can allow only one concurrent stream. Do not spend the
        // next episode's start request until the previous stop has finished.
        if !s.stopping.is_empty() {
            return false;
        }
        let (Some(client), Some(art)) = (s.client.clone(), s.artwork.clone()) else {
            return false;
        };
        let w = &s.screens.watch;
        let library = s
            .catalog
            .item(&id)
            .map(|i| i.library_id.clone())
            .filter(|id| {
                !matches!(
                    id.as_str(),
                    crate::backend::WATCHLIST | crate::backend::FAVOURITES
                )
            })
            .unwrap_or_default();
        let request = Request {
            library,
            file: s.online.versions.get(&id).cloned(),
            restart: s.online.restart.take().as_ref() == Some(&id),
            prefs: s.connection.playback.clone(),
            volume: w.volume,
            muted: w.muted,
            speed: w.speed,
            id: id.clone(),
            #[cfg(test)]
            disposable: false,
        };
        s.screens.watch.id = None;
        s.player = Some(Player::spawn(client, art, request, s.jobs.wake.clone()));
        changed = true;
    }
    while let Some(update) = s.player.as_ref().and_then(Player::take_update) {
        let p = s.player.as_mut().unwrap();
        changed = true;
        match update {
            Update::Loading => p.loading = true,
            Update::Ready(item, info) => {
                if item.id != id {
                    p.send(Command::Stop);
                    p.error = Some(tr("The server returned a different title.").into());
                    break;
                }
                let old_file = s.catalog.item(&id).and_then(|i| i.versions.first());
                if old_file.map(|v| &v.file_id) != item.versions.first().map(|v| &v.file_id) {
                    s.online.subtitles.reset();
                }
                let w = &mut s.screens.watch;
                if w.id.as_deref() != Some(&id) {
                    *w = w.for_item(&item);
                    w.last_activity = now;
                }
                w.audio = info.audio;
                w.subtitle = info.subtitle;
                w.position = info.timeline.source_start_seconds;
                p.buffered = w.position;
                p.loading = true;
                p.info = Some(info);
                s.catalog.merge_watch(*item);
            }
            Update::Time {
                position,
                buffered,
                paused,
                buffering,
            } => {
                let w = &mut s.screens.watch;
                if p.loading && !buffering {
                    w.last_activity = now;
                }
                w.position = position;
                w.paused = paused;
                p.buffered = buffered;
                p.loading = buffering;
                if s.connection.playback.skip_intro
                    && !w.skipped_intro
                    && !paused
                    && let Some(marker) = s
                        .catalog
                        .item(&id)
                        .and_then(|i| i.versions.first())
                        .and_then(|v| v.intro)
                    && position >= f64::from(marker.start)
                    && position < f64::from(marker.end)
                {
                    w.skipped_intro = true;
                    p.send(Command::Seek(f64::from(marker.end)));
                }
            }
            Update::Warning(message) => s.toasts.push(Toast::new(message), tx),
            Update::Problem(reason) => {
                s.online.subtitles.reset();
                if matches!(reason, Error::PausedTimeout | Error::Status(410, _)) {
                    leave(s, tx);
                    s.toasts.push(Toast::new(reason.message()), tx);
                    return true;
                }
                if matches!(reason, Error::Expired | Error::Locked) {
                    online::error(s, reason, tx);
                    return true;
                }
                p.error = Some(reason.message());
                p.loading = false;
                break;
            }
            Update::End => {
                if s.connection.playback.next_episode {
                    finish(s, &id, tx);
                } else {
                    leave(s, tx);
                }
                return true;
            }
        }
    }
    if s.screens.watch.chrome.open == Some(super::Panel::Subtitles) {
        super::subtitles::check_providers(s);
    }
    if s.jobs.wake.is_none() && s.player.as_ref().is_some_and(|p| p.error.is_none()) {
        tx.wake_after(Duration::from_millis(32));
    }
    changed
}

pub(super) fn plan(s: &State) -> Option<player::Plan> {
    let info = s.player.as_ref()?.info.as_ref()?;
    let mut qualities = vec![tr("Auto").to_owned()];
    let mut selected = 0;
    for quality in &info.qualities {
        if info.quality != "auto"
            && info.active.as_deref().unwrap_or(&info.quality) == quality.label
        {
            selected = qualities.len();
        }
        qualities.push(if quality.display_name.is_empty() {
            quality.label.clone()
        } else {
            quality.display_name.clone()
        });
    }
    Some(player::Plan {
        summary: match info.active.as_deref() {
            Some(active) if active != "original" => format!("{} · {active}", info.method.label()),
            _ => info.method.label().into(),
        },
        qualities,
        selected,
        subtitle_scale: s.connection.playback.subtitle_scale,
        subtitle_search: s.online.subtitles.available(),
    })
}

pub(super) fn send(s: &mut State, action: &Action, p: &Playback) {
    let Some(player) = s.player.as_ref() else {
        return;
    };
    let command = match *action {
        Action::TogglePlay => Command::Pause(p.paused),
        Action::SetVolume(_) | Action::ToggleMute => Command::Volume(p.volume, p.muted),
        Action::SetSpeed(_) => Command::Speed(p.speed),
        Action::SetSubtitleScale(scale) => {
            s.connection.playback.subtitle_scale = scale;
            s.connection.save();
            Command::SubtitleScale(scale)
        }
        Action::SeekTo(_) | Action::SeekBy(_) | Action::PickChapter(_) | Action::SkipMarker(_) => {
            Command::Seek(p.position)
        }
        Action::PickAudio(index) => Command::Plan(Replan::Audio(index)),
        Action::PickSubtitle(index) => {
            let stored = index.and_then(|i| {
                let version = s.catalog.item(&player.id)?.versions.first()?;
                let id = player
                    .info
                    .as_ref()?
                    .subtitle_tracks
                    .get(i)?
                    .stored_id
                    .clone()?;
                Some(Replan::StoredSubtitle {
                    file: version.file_id.clone(),
                    id,
                })
            });
            Command::Plan(stored.unwrap_or(Replan::Subtitle(index)))
        }
        Action::PickQuality(index) => {
            let Some(info) = &player.info else {
                return;
            };
            let quality = if index == 0 {
                "auto".into()
            } else if let Some(choice) = info.qualities.get(index - 1) {
                choice.label.clone()
            } else {
                return;
            };
            if info.quality == quality {
                return;
            }
            Command::Plan(Replan::Quality(quality))
        }
        _ => return,
    };
    player.send(command);
}

pub(super) fn pending(s: &State, t: &Theme, cx: &mut Cx<State>, w: f32, h: f32) -> Option<El> {
    let current = s.player.as_ref().filter(|p| routed(s) == Some(&p.id));
    if current.is_some_and(|p| p.info.is_some() && p.error.is_none()) {
        return None;
    }
    let mut body = col().size(w, h).center().gap(space::S4).px(space::S5);
    let error = current.and_then(|p| p.error.as_deref());
    let back = Button::new(tr("Go back"))
        .icon(&icons::ARROW_LEFT)
        .on_art(true)
        .build(t)
        .key("watch-leave")
        .on_press(leave);
    if let Some(reason) = error {
        body = body
            .key("watch-error")
            .role("alert")
            .child(
                text(tr("Playback stopped"))
                    .font(font::HEAD_M)
                    .color(t.on_ink),
            )
            .child(
                text(reason.to_owned())
                    .wrap()
                    .align(rune::Align::Center)
                    .max_w(440.)
                    .font(font::BODY)
                    .color(t.on_ink_2),
            )
            .child(
                row().gap(space::S3).child(back).child(
                    Button::new(tr("Try again"))
                        .primary()
                        .build(t)
                        .key("watch-retry")
                        .on_press(retire),
                ),
            );
    } else {
        body = body
            .key("watch-loading")
            .role("status")
            .label(tr("Opening video"))
            .child(kit::brand::loader(t, cx, 32.))
            .child(
                text(tr("Opening video…"))
                    .font(font::BODY)
                    .color(t.on_ink_2),
            )
            .child(back);
    }
    let top_inset = cx.chrome_insets().top;
    Some(
        el().size(w, h)
            .fill(crate::theme::VIDEO_BLACK)
            .child(body)
            .child(drag_band(w, top_inset))
            .child(corner(t, cx, &[], w)),
    )
}

pub(super) fn picture(p: &Player, t: &Theme, cx: &mut Cx<State>, w: f32, h: f32) -> El {
    let mut picture = el()
        .key("watch-picture")
        .size(w, h)
        .absolute(0., 0.)
        .a11y_hidden()
        .native_surface(&p.surface, SurfaceFit::Fit);
    if p.loading {
        picture = picture.child(
            col()
                .key("watch-buffering")
                .size(w, h)
                .center()
                .child(kit::brand::loader(t, cx, 32.)),
        );
    }
    picture
}
