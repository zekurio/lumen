use super::{Action, Party, Room, State, Toast, change, enter, exit, open, start_player, tr};
use crate::backend::party::{Member, Message};
use crate::i18n::trf;
use crate::model::{Availability, Item, Kind, format};
use crate::theme::{Theme, tok::space};
use crate::ui::screens::detail;
use crate::ui::{
    font, icons,
    kit::{
        Button, IconButton,
        controls::{Segmented, TextField},
        overlay,
    },
};
use rune::{El, ScrollSpec, Tx, col, row, text};

fn join(s: &mut State, _: &mut Tx) {
    let code = s.screens.party.code.text.trim().to_owned();
    if !code.is_empty() {
        enter(s, Some(code), false);
    }
}
fn dismiss(s: &mut State) {
    s.screens.party.open = false;
}
fn line() -> El {
    row().w_full().items_center().gap(space::S2)
}
fn note(t: &Theme, label: &str) -> El {
    text(label.to_owned())
        .font(font::BODY)
        .color(t.fg_2)
        .w_full()
        .wrap()
}

fn group(t: &Theme, label: &str, control: El) -> El {
    line()
        .child(
            text(label.to_owned())
                .color(t.fg_2)
                .font(font::BODY)
                .grow(1.),
        )
        .child(control)
}

fn mode(t: &Theme, voting: bool, busy: bool, select: impl Fn(&mut State, bool) + 'static) -> El {
    let control = Segmented::new(
        "party-mode",
        tr("party.selection"),
        &[tr("party.host_pick"), tr("party.voting")],
        usize::from(voting),
    )
    .tight(true)
    .on_select(move |s, i, _| {
        if !busy && (i == 1) != voting {
            select(s, i == 1);
        }
    })
    .build(t);
    group(t, tr("party.selection"), control)
}

fn hub(p: &Party, t: &Theme) -> El {
    let heading = |label: &str| {
        text(label.to_owned())
            .font(font::HEAD_M)
            .color(t.fg)
            .role("heading")
    };
    col()
        .w_full()
        .gap(space::S3)
        .child(heading(tr("party.new_room")))
        .child(mode(t, p.create_with_vote, p.busy, |s, vote| {
            s.screens.party.create_with_vote = vote;
        }))
        .child(
            Button::new(tr("party.create"))
                .primary()
                .icon(&icons::USERS)
                .disabled(p.busy)
                .build(t)
                .key("party-create")
                .on_press(|s: &mut State| enter(s, None, s.screens.party.create_with_vote)),
        )
        .child(
            rune::el()
                .h(1.)
                .fill(t.line)
                .my(space::S1)
                .role("separator"),
        )
        .child(heading(tr("party.join_room")))
        .child(
            line()
                .child(
                    TextField::new("party-code", tr("party.code"), &p.code, |s| {
                        &mut s.screens.party.code
                    })
                    .placeholder(tr("party.code"))
                    .disabled(p.busy)
                    .on_submit(join)
                    .build(t),
                )
                .child(
                    Button::new(tr("party.join"))
                        .primary()
                        .disabled(p.busy || p.code.text.trim().is_empty())
                        .build(t)
                        .key("party-join")
                        .on_press(join),
                ),
        )
}

fn lobby(s: &State, t: &Theme, r: &Room) -> El {
    let p = &s.screens.party;
    let caps = p.caps.as_ref().unwrap();
    let host = r.self_can_manage_room;
    let voting = r.selection_mode == "vote";
    let playing = r.phase == "playing";
    let busy = p.busy || !p.connected;
    // Keep the button styling during a room update. change() serializes requests.
    let action = |label: &str, key: String, op: Action, primary: bool| {
        let b = Button::new(label).sm().disabled(!p.connected);
        (if primary { b.primary() } else { b })
            .build(t)
            .aria_disabled(busy)
            .key(key)
            .on_press(move |s: &mut State| change(s, op.clone()))
    };
    let invite = s.client.as_ref().and_then(|client| r.invitation(client));
    let mut body = col().w_full().gap(space::S3).child(
        line()
            .child(
                text(r.code.clone())
                    .font(font::DISPLAY_M)
                    .color(t.accent_text)
                    .grow(1.),
            )
            .child(
                Button::new(tr("party.copy"))
                    .quiet()
                    .icon(&icons::COPY)
                    .sm()
                    .build(t)
                    .key("party-copy")
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        if let Some(room) = &s.screens.party.room {
                            tx.copy(room.code.clone());
                            s.toasts.push(Toast::ok(tr("party.copied")), tx);
                        }
                    }),
            )
            .children(invite.map(|url| {
                Button::new(tr("party.invite"))
                    .sm()
                    .quiet()
                    .build(t)
                    .key("party-link")
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        tx.copy(url.clone());
                        s.toasts.push(Toast::ok(tr("detail.link_copied")), tx);
                    })
            })),
    );
    let me = r.members.iter().find(|m| m.is_self);
    if let Some(id) = &r.selected_content_id {
        let title = if playing {
            s.catalog.item(id).map(|i| i.title.as_str())
        } else {
            p.title.as_deref()
        };
        let title = title.unwrap_or(tr("common.loading"));
        body = body.child(
            text(title.to_owned())
                .help(title.to_owned())
                .font(font::HEAD_L)
                .color(t.fg)
                .truncate()
                .w_full(),
        );
        let mut controls = line();
        if playing {
            if !p.active && r.up_next.is_none() {
                controls = controls.child(
                    Button::new(tr("party.return"))
                        .primary()
                        .sm()
                        .disabled(busy)
                        .build(t)
                        .key("party-return")
                        .on_press(start_player),
                );
            }
            if host && let Some(next) = &r.up_next {
                for (play, label) in [
                    (true, tr("party.play_now")),
                    (false, tr("party.cancel_advance")),
                ] {
                    let transition = next.transition_id.clone();
                    controls = controls.child(
                        Button::new(label)
                            .sm()
                            .disabled(busy)
                            .build(t)
                            .key(if play { "party-now" } else { "party-cancel" })
                            .on_press(move |s: &mut State| {
                                if let Some(socket) = &s.screens.party.socket {
                                    socket.send(Message::Advance {
                                        transition: transition.clone(),
                                        play,
                                    });
                                }
                            }),
                    );
                }
            } else if host && caps.stop_playback {
                controls = controls.child(action(
                    tr("party.stop"),
                    "party-stop".into(),
                    Action::Stop,
                    false,
                ));
            }
        } else if !voting {
            if host {
                controls = controls.child(action(
                    tr("party.start"),
                    "party-start".into(),
                    Action::Start,
                    true,
                ));
                if caps.party_upgrades
                    && let Some(at) = r.resume_position_seconds.filter(|v| *v > 0.)
                {
                    controls = controls.child(
                        Button::new(&trf!("party.resume", time = format::timecode(at as u32)))
                            .sm()
                            .disabled(busy)
                            .build(t)
                            .key("party-resume")
                            .on_press(|s: &mut State| {
                                if let Some(socket) = &s.screens.party.socket {
                                    socket.send(Message::Resume);
                                }
                            }),
                    );
                }
            } else if caps.lobby_ready {
                let ready = me.is_some_and(|m| m.lobby_ready);
                controls = controls.child(
                    Button::new(if ready {
                        tr("party.undo_ready")
                    } else {
                        tr("party.ready_up")
                    })
                    .primary()
                    .sm()
                    .disabled(busy)
                    .build(t)
                    .key("party-ready")
                    .on_press(move |s: &mut State| {
                        if let Some(socket) = &s.screens.party.socket {
                            socket.send(Message::LobbyReady(!ready));
                        }
                    }),
                );
            }
        }
        body = body.child(controls);
    }
    if !playing && (host || voting) {
        if let Some((item, label, op)) = candidate(s, r) {
            body = body.child(
                line()
                    .child(
                        text(item.title.clone())
                            .font(font::BODY)
                            .color(t.fg)
                            .grow(1.)
                            .min_w(0.)
                            .wrap(),
                    )
                    .child(action(label, "party-choose".into(), op, true)),
            );
        } else if r.selected_content_id.is_none() || voting {
            body = body.child(note(
                t,
                if voting {
                    tr("party.suggest_help")
                } else {
                    tr("party.pick_help")
                },
            ));
        }
    } else if !playing && r.selected_content_id.is_none() {
        body = body.child(note(t, tr("party.host_picking")));
    }
    if voting && !playing {
        for entry in &p.suggestions {
            let mut choice = line().child(
                text(entry.title.clone())
                    .color(t.fg)
                    .font(font::BODY)
                    .grow(1.)
                    .min_w(0.)
                    .wrap(),
            );
            let label = if entry.voted_by_me {
                trf!("party.unvote", count = entry.vote_count)
            } else {
                trf!("party.vote", count = entry.vote_count)
            };
            choice = choice.child(action(
                &label,
                format!("vote-{}", entry.id),
                Action::Vote(entry.id.clone(), !entry.voted_by_me),
                entry.voted_by_me,
            ));
            if host {
                choice = choice.child(action(
                    tr("common.play"),
                    format!("promote-{}", entry.id),
                    Action::Promote(entry.id.clone()),
                    false,
                ));
            }
            body = body.child(choice);
        }
    }
    let mut people = col().w_full().gap(space::S2);
    // The HTTP snapshot can omit us until the socket joins the room.
    if !p.connected {
        people = people.child(note(t, tr("party.connecting")));
    }
    for m in r
        .members
        .iter()
        .filter(|m| m.connected && (p.connected || !m.is_self))
    {
        let status = status(r, m);
        people = people.child(
            line()
                .child(
                    text(m.display_name.clone())
                        .font(font::BODY)
                        .color(t.fg)
                        .grow(1.)
                        .min_w(0.)
                        .wrap(),
                )
                .child(text(status).font(font::SMALL).color(if m.lobby_ready {
                    t.accent_text
                } else {
                    t.fg_2
                })),
        );
    }
    body = body.child(people);
    if host {
        let play = r.guest_control_policy == "guest_play_pause";
        let seek = r.guests_can_seek;
        let mut options = vec![tr("party.host_only"), tr("party.play_pause")];
        if caps.party_upgrades {
            options.push(tr("party.all_controls"));
        }
        let current = if seek { 2 } else { usize::from(play) };
        let policy = Segmented::new("party-policy", tr("party.controls"), &options, current)
            .tight(true)
            .on_select(move |s, i, _| {
                if !busy && i != current {
                    change(
                        s,
                        Action::Policy {
                            play: i != 0,
                            seek: i == 2,
                        },
                    )
                }
            })
            .build(t);
        body = body.child(group(t, tr("party.controls"), policy));
        if !playing && caps.selection_mode_switch {
            body = body.child(mode(t, voting, busy, |s, vote| {
                change(s, Action::Mode(vote))
            }));
        }
    }
    body.child(if host {
        Button::new(tr("party.end"))
            .sm()
            .danger()
            .build(t)
            .aria_disabled(p.busy)
            .key("party-end")
            .on_press(|s: &mut State| change(s, Action::Close))
    } else {
        Button::new(tr("party.leave"))
            .sm()
            .quiet()
            .build(t)
            .key("party-leave")
            .on_press(exit)
    })
}

/// The title of the page under the dialog, when this viewer can bring it to the party, and what
/// doing so is called.
pub(super) fn candidate<'a>(s: &'a State, r: &Room) -> Option<(&'a Item, &'static str, Action)> {
    let voting = r.selection_mode == "vote";
    if r.phase == "playing" || !(r.self_can_manage_room || voting) {
        return None;
    }
    let p = &s.screens.party;
    let item = p
        .episode
        .as_deref()
        .and_then(|id| s.catalog.item(id))
        .or_else(|| {
            detail::target(s)
                .and_then(|target| s.catalog.play_id(target.item))
                .and_then(|id| s.catalog.item(&id))
        })
        .filter(|item| item.availability == Availability::Available)
        .filter(|item| matches!(item.kind, Kind::Movie | Kind::Episode))?;
    let file = s.online.versions.get(&item.id);
    if !voting
        && r.selected_content_id.as_ref() == Some(&item.id)
        && file.is_none_or(|v| Some(v) == r.selected_file_id.as_ref())
    {
        return None;
    }
    let (id, file) = (item.id.clone(), file.cloned());
    let (label, op) = if voting {
        (
            tr("party.suggest"),
            Action::Suggest {
                content: id,
                kind: item.kind.as_str().into(),
                title: item.title.clone(),
            },
        )
    } else if p.caps.as_ref().is_some_and(|c| c.staged_selection) {
        (tr("party.choose"), Action::Stage(id, file))
    } else {
        (tr("party.start"), Action::Select(id, file))
    };
    Some((item, label, op))
}

/// What a member of the room is doing.
pub(super) fn status(r: &Room, m: &Member) -> &'static str {
    let playing = r.phase == "playing";
    if playing && m.is_buffering {
        tr("party.buffering")
    } else if playing && m.is_syncing {
        tr("party.syncing")
    } else if m.is_host {
        tr("party.host")
    } else if m.lobby_ready || (playing && m.is_ready) {
        tr("party.ready")
    } else {
        tr("party.joined")
    }
}

pub fn dialog(s: &State, t: &Theme, h: f32) -> El {
    if t.tv {
        return super::television::panel(s, t);
    }
    let p = &s.screens.party;
    let head = line()
        .child(
            text(tr("party.title"))
                .font(font::HEAD_L)
                .color(t.fg)
                .role("heading")
                .grow(1.),
        )
        .child(
            IconButton::new(&icons::X, tr("common.close"))
                .sm()
                .build(t)
                // Its icon ends where the content below ends.
                .mr(-space::S2)
                .key("party-dismiss")
                .on_press(dismiss),
        );
    let body = match p.room.as_deref() {
        Some(room) => lobby(s, t, room),
        None => hub(p, t),
    };
    let card = col()
        .w(460.)
        .padding(space::S2)
        .gap(space::S3)
        .child(head)
        .child(
            col()
                .key("party-content")
                .w_full()
                .max_h((h - 140.).min(540.))
                .scroll(ScrollSpec::default())
                .child(body),
        );
    overlay::dialog(
        t,
        "party-dialog",
        "party-open",
        overlay::panel(t, card),
        dismiss,
    )
}

pub fn player_button(s: &State, t: &Theme) -> El {
    let p = &s.screens.party;
    let label = if !p.connected {
        tr("party.connecting")
    } else if p
        .room
        .as_ref()
        .is_some_and(|r| r.playback_state == "waiting")
    {
        tr("party.waiting")
    } else {
        tr("party.title")
    };
    let countdown = p
        .countdown
        .filter(|&seconds| seconds > 0)
        .map(|seconds| trf!("party.countdown", seconds));
    Button::new(countdown.as_deref().unwrap_or(label))
        .sm()
        .icon(&icons::USERS)
        .on_art(true)
        .build(t)
        .key("party-open")
        .on_press(open)
}
