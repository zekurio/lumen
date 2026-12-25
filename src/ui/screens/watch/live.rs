//! Bridge the existing Rune controls to one active decoder. The UI owns no
//! session URLs. A title change always creates a fresh command mailbox.

use crate::backend::ErrorMessage;
use crate::model::PlayMethodText;
use rune::{Cx, El, SurfaceFit, Tx, col, el, row, text};
use std::time::Duration;

use super::{Action, Playback, corner, drag_band, finish, leave, player, remote, routed};
use crate::app::{State, online};
use crate::backend::{Error, playback::Replan};
use crate::i18n::{tr, trf};
use crate::player::{Command, Player, Problem, Request, Update};
use crate::theme::{Theme, tok::space};
use crate::ui::{
    font, icons,
    kit::{self, Button, overlay::Toast},
};

impl Problem {
    fn message(&self) -> String {
        match self {
            Self::Server(error) => return error.message(),
            Self::WorkerStopped => tr("player_error.worker_stopped"),
            Self::Stopped => tr("player_error.stopped"),
            Self::Connection => tr("player_error.connection"),
        }
        .into()
    }
}

pub(in crate::ui::screens) fn retire(s: &mut State) {
    s.screens.subtitles.reset();
    if let Some(old) = s.player.take() {
        old.send(Command::Stop);
        s.stopping.push(old);
    }
    s.screens.watch.id = None;
}

fn stopped(s: &mut State, generation: u64, result: Result<(), Problem>, tx: &mut Tx) -> bool {
    if generation != s.profile_generation || s.session != crate::app::Session::SignedIn {
        return false;
    }
    if let Err(reason) = result {
        s.toasts.push(
            Toast::error(trf!("watch.stop_unconfirmed", reason = reason.message(),)),
            tx,
        );
    }
    s.online.refresh();
    true
}

/// Also run off the player route. A stop may be acknowledged after Back,
/// and the next Home or detail response must include that last sample.
pub(crate) fn retire_finished(s: &mut State, tx: &mut Tx) -> bool {
    if s.player.as_ref().is_some_and(|p| {
        p.profile_generation != s.profile_generation || Some(p.id.as_str()) != routed(s)
    }) {
        retire(s);
        if routed(s).is_none() && !s.tv_mode() && s.screens.watch.take_fullscreen() {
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
        let player = s.stopping.swap_remove(i);
        changed |= stopped(s, player.profile_generation, player.join(), tx);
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
        let Some(client) = s.client.clone() else {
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
        let room = s.screens.party.playing();
        let request = Request {
            library: room
                .and_then(|r| r.selected_library_id.clone())
                .unwrap_or(library),
            file: room.map_or_else(
                || s.online.versions.get(&id).cloned(),
                |r| r.selected_file_id.clone(),
            ),
            room_position: room.map(|r| r.anchor_position_seconds),
            preparation: room.and_then(|r| r.preparation()),
            restart: s.online.restart.take().as_ref() == Some(&id),
            prefs: s.connection.playback.clone(),
            volume: w.volume,
            muted: w.muted,
            speed: if room.is_some() { 1. } else { w.speed },
            id: id.clone(),
            disposable: false,
        };
        s.screens.watch.id = None;
        s.player = Some(Player::spawn(
            client,
            request,
            s.jobs.wake.clone(),
            s.profile_generation,
        ));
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
                    p.error = Some(tr("watch.wrong_title").into());
                    break;
                }
                let old_file = s.catalog.item(&id).and_then(|i| i.versions.first());
                if old_file.map(|v| &v.file_id) != item.versions.first().map(|v| &v.file_id) {
                    s.screens.subtitles.reset();
                }
                let w = &mut s.screens.watch;
                if w.id.as_deref() != Some(&id) {
                    *w = w.for_item(&item);
                    // On a television the picture starts alone.
                    w.chrome.visible = !(s.tv.launch || s.connection.tv_mode);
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
                if !s.screens.party.active
                    && s.connection.playback.skip_intro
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
                s.screens.subtitles.reset();
                if matches!(
                    reason,
                    Problem::Server(Error::PausedTimeout | Error::Status(410, _))
                ) {
                    leave(s, tx);
                    s.toasts.push(Toast::new(reason.message()), tx);
                    return true;
                }
                if let Problem::Server(error @ (Error::Expired | Error::Locked)) = reason {
                    online::error(s, error, tx);
                    return true;
                }
                p.error = Some(reason.message());
                p.loading = false;
                break;
            }
            Update::End => {
                if !s.screens.party.active
                    && s.connection.playback.next_episode
                    && !s.screens.watch.remote.stays()
                {
                    finish(s, &id, tx);
                } else {
                    leave(s, tx);
                }
                return true;
            }
        }
    }
    if s.screens.watch.chrome.open == Some(super::Panel::Subtitles)
        || s.screens.watch.remote.leads_to_search()
    {
        super::subtitles::check_providers(s);
    }
    if s.jobs.wake.is_none() && s.player.as_ref().is_some_and(|p| p.error.is_none()) {
        tx.wake_after(Duration::from_millis(32));
    }
    changed
}

pub(super) fn plan(s: &State) -> Option<player::Plan> {
    let info = s.player.as_ref()?.info.as_ref()?;
    let mut qualities = vec![tr("common.auto").to_owned()];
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
        subtitle_search: s.screens.subtitles.available(),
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
    if t.tv {
        return Some(remote::pending(s, t, cx, error, w, h));
    }
    let insets = cx.chrome_insets();
    let mut arrow = None;
    if let Some(reason) = error {
        let back = Button::new(tr("common.go_back"))
            .icon(&icons::ARROW_LEFT)
            .on_art(true)
            .build(t)
            .key("watch-leave")
            .on_press(leave);
        body = body
            .key("watch-error")
            .role("alert")
            .child(text(tr("watch.stopped")).font(font::HEAD_M).color(t.on_ink))
            .child(
                text(reason.to_owned())
                    .wrap()
                    .align(rune::Align::Center)
                    .max_w(520.)
                    .font(font::BODY)
                    .color(t.on_ink_2),
            )
            .child(
                row().gap(space::S3).child(back).child(
                    Button::new(tr("common.try_again"))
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
            .label(tr("watch.opening"))
            .child(kit::brand::loader(t, cx, 32.));
        // The loader and the arrow stay where they are once the player takes over.
        let on = player::on_action(|s, _, tx| leave(s, tx));
        arrow = Some(player::back_alone(t, insets, &on));
    }
    Some(
        el().size(w, h)
            .fill(crate::theme::VIDEO_BLACK)
            .child(body)
            .child(drag_band(w, insets.top))
            .children(arrow)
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
                .child(kit::brand::loader(t, cx, if t.tv { 56. } else { 32. })),
        );
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use rune::{Env, Runtime};

    #[test]
    fn an_opening_video_shows_only_the_loader_and_the_way_back() {
        let mut s = State {
            session: Session::SignedIn,
            route: crate::app::Route::Player("film".into()),
            ..State::default()
        };
        s.client = Some(crate::backend::client("http://127.0.0.1:9", "test".into()).unwrap());
        let mut rt = Runtime::new(s, crate::ui::view, (640., 360.), Env::default());
        rt.frame(0.);
        assert!(rt.find("watch-loading").is_some());
        let words: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(words.is_empty(), "{words:?}");
        rt.click("back");
        rt.frame(0.1);
        assert_eq!(rt.state.route, crate::app::Route::Home);
    }

    #[test]
    fn a_delayed_stop_only_refreshes_its_own_profile() {
        let mut rt = Runtime::new(
            State::default(),
            crate::ui::view,
            (640., 360.),
            Env::default(),
        );
        rt.update(|s, tx| {
            s.session = Session::SignedIn;
            let old = s.profile_generation;
            s.clear_profile();
            s.session = Session::SignedIn;
            assert!(!stopped(s, old, Err(Problem::Server(Error::Timeout)), tx));
            assert!(s.toasts.current().is_none());
            let current = s.profile_generation;
            assert!(stopped(s, current, Ok(()), tx));
            assert!(stopped(
                s,
                current,
                Err(Problem::Server(Error::Timeout)),
                tx
            ));
            assert!(s.toasts.current().is_some());
        });
    }
}
