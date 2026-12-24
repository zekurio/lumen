//! The watch party on a television: a panel over the page. Before there is a room it is a short
//! sheet. In a room the code and who is here stand on the left, to be read out, and everything
//! the remote can do is one list on the right.

use rune::{El, ScrollSpec, Tx, col, el, row, text};

use super::view::{candidate, status};
use super::{Action, Party, Room, State, change, enter, exit, start_player};
use crate::backend::party::{Message, Suggestion};
use crate::i18n::{later, tr, trf};
use crate::model::format;
use crate::theme::{Theme, tok::space};
use crate::ui::kit::controls::{Avatar, TextField};
use crate::ui::kit::overlay::{Entry, Item, Menu, Open};
use crate::ui::kit::tv::{self, Line};
use crate::ui::{font, icons, tv::keyboard};

const PANEL: &str = "party-dialog";
const LINES: &str = "party-lines";
const LEAVE: &str = "party-leave";
const VOTE: &str = "party-vote";
/// The first line of the sheet without a room, and the one that leads to the code.
pub(super) const CREATE: &str = "party-create";
const JOIN: &str = "party-code-open";
const FIELD: &str = "party-code";

const ROOM: f32 = 720.;
const ASIDE: f32 = 320.;
/// How many people fit under the code.
const PEOPLE: usize = 6;

fn menus(s: &mut State) -> &mut Open {
    &mut s.menus
}

/// The party changes while one of its sheets is open. A sheet whose line has gone closes with it.
pub(super) fn close_sheets(s: &mut State) {
    let Some(menu) = s.menus.menu.as_deref().filter(|m| m.starts_with("party-")) else {
        return;
    };
    let p = &s.screens.party;
    let there = p.open
        && p.room.is_some()
        && menu
            .strip_prefix(VOTE)
            .is_none_or(|id| p.suggestions.iter().any(|v| id[1..] == v.id));
    if !there {
        s.menus.close();
    }
}

/// Back leads from the code to the choices and from there to the page.
fn back(s: &mut State) {
    let p = &mut s.screens.party;
    if p.joining && p.room.is_none() {
        p.joining = false;
        p.line = JOIN;
    } else {
        p.open = false;
    }
}

fn join(s: &mut State, tx: &mut Tx) {
    let code = s.screens.party.code.text.trim().to_owned();
    if code.is_empty() {
        keyboard::arrive(s, FIELD, tx);
    } else {
        enter(s, Some(code), false);
    }
}

pub(super) fn panel(s: &State, t: &Theme) -> El {
    let p = &s.screens.party;
    let mut sheets = Vec::new();
    let (width, content) = match p.room.as_deref() {
        Some(room) => (
            ROOM,
            row()
                .key("party-room")
                .w_full()
                .h_full()
                .child(aside(p, room, t))
                .child(room_lines(s, t, room, &mut sheets)),
        ),
        None if p.joining => (tv::SHEET, code(p, t)),
        None => (tv::SHEET, start(p, t)),
    };
    let panel = tv::drawer(
        t,
        tv::Drawer {
            key: PANEL,
            title: tr("party.title"),
            width,
            // It opens from the sidebar, a card and the player. Rune knows which.
            return_to: None,
        },
        [content],
        back,
    );
    el().key("party-layer")
        .absolute(0., 0.)
        .w_full()
        .h_full()
        .child(panel)
        .children(sheets)
}

fn head(t: &Theme, title: &str, detail: Option<&str>) -> El {
    let mut head = col()
        .w_full()
        .px(space::S4)
        .pt(space::S6 + space::S2)
        .pb(space::S5)
        .gap(space::S1)
        .child(
            text(title.to_owned())
                .font(font::HEAD_L)
                .color(t.fg)
                .wrap()
                .max_lines(2)
                .role("heading"),
        );
    if let Some(detail) = detail {
        head = head.child(
            text(detail.to_owned())
                .font(font::BODY_L)
                .color(t.fg_3)
                .wrap(),
        );
    }
    head
}

fn body(key: &str, head: El, content: El) -> El {
    col()
        .key(key.to_owned())
        .grow(1.)
        .min_w(0.)
        .h_full()
        .px(tv::SHEET_PAD)
        .child(head)
        .child(
            col()
                .key(format!("{key}-scroll"))
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .scroll_margin(space::S7)
                .scroll_edge_fade(space::S5)
                .child(content.pb(space::S6)),
        )
}

/// Two ways to begin and one to join. Each is one press.
fn start(p: &Party, t: &Theme) -> El {
    let busy = p.busy;
    let host = |key: &'static str, label, detail, glyph, vote| {
        Line::new(label)
            .detail(Some(detail))
            .icon(glyph)
            .build(t)
            .key(key)
            .aria_disabled(busy)
            .on_press(move |s: &mut State| enter(s, None, vote))
    };
    let list = tv::list(LINES)
        .child(host(
            CREATE,
            tr("party.create"),
            tr("party.create_help"),
            &icons::USERS,
            false,
        ))
        .child(host(
            "party-create-vote",
            tr("party.create_vote"),
            tr("party.create_vote_help"),
            &icons::LIST,
            true,
        ))
        .child(
            Line::new(tr("party.join_code"))
                .detail(tr("party.join_code_help"))
                .icon(&icons::GRID)
                .more()
                .build(t)
                .key(JOIN)
                .on_press(|s: &mut State| s.screens.party.joining = true),
        );
    let detail = if busy {
        tr("party.connecting")
    } else {
        tr("party.intro")
    };
    body(
        "party-start",
        head(t, tr("party.title"), Some(detail)),
        list,
    )
    .on_mount(|s: &mut State, tx: &mut Tx| tx.focus(s.screens.party.line, true))
}

fn code(p: &Party, t: &Theme) -> El {
    let field = TextField::new(FIELD, tr("party.room_code"), &p.code, |s| {
        &mut s.screens.party.code
    })
    .placeholder(tr("party.room_code"))
    .height(56.)
    .action(tr("party.join"))
    .disabled(p.busy)
    .on_submit(join)
    .build(t);
    let content = col()
        .w_full()
        .gap(space::S4)
        .child(col().w_full().px(space::S4).py(space::S1).child(field))
        .child(
            tv::list(LINES).child(
                Line::new(tr(if p.busy {
                    later("party.connecting")
                } else {
                    later("party.join")
                }))
                .icon(&icons::USERS)
                .build(t)
                .key("party-join")
                .aria_disabled(p.busy)
                .on_press(join),
            ),
        );
    body(
        "party-joining",
        head(t, tr("party.join_code"), Some(tr("party.join_code_help"))),
        content,
    )
    .on_mount(|s: &mut State, tx: &mut Tx| keyboard::arrive(s, FIELD, tx))
}

/// The code large enough to read out, and who is here. None of it can be pressed.
fn aside(p: &Party, r: &Room, t: &Theme) -> El {
    let digits = if r.code.chars().count() > 8 {
        font::DISPLAY_M
    } else {
        font::DISPLAY_L
    };
    let mut aside = col()
        .key("party-aside")
        .w(ASIDE)
        .h_full()
        .pl(tv::SHEET_PAD + space::S4)
        .pr(space::S5)
        .border_sides([0., 1., 0., 0.], t.line)
        .child(head(t, tr("party.title"), None).px(0.))
        .child(text(tr("party.room_code")).font(font::BODY_L).color(t.fg_3))
        .child(
            text(r.code.clone())
                .key("party-room-code")
                .font(digits.tracking(3.))
                .color(t.accent_text)
                .single_line(),
        )
        .child(
            text(tr("party.who"))
                .font(font::STRONG)
                .color(t.fg_3)
                .pt(space::S5)
                .pb(space::S2)
                .role("heading"),
        );
    // The HTTP snapshot can omit us until the socket joins the room.
    if !p.connected {
        aside = aside.child(
            text(tr("party.connecting"))
                .font(font::BODY_L)
                .color(t.fg_2)
                .py(space::S2),
        );
    }
    let here: Vec<_> = r
        .members
        .iter()
        .filter(|m| m.connected && (p.connected || !m.is_self))
        .collect();
    let shown = if here.len() > PEOPLE {
        PEOPLE - 1
    } else {
        here.len()
    };
    for m in &here[..shown] {
        let initial: String = m.display_name.chars().take(1).collect();
        aside = aside.child(
            row()
                .w_full()
                .py(space::S1)
                .gap(space::S3)
                .items_center()
                .child(Avatar::new(&initial.to_uppercase(), &m.display_name).build(t))
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .child(
                            text(m.display_name.clone())
                                .font(font::SETTING)
                                .color(t.fg)
                                .truncate(),
                        )
                        .child(text(status(r, m)).font(font::BODY).color(if m.lobby_ready {
                            t.accent_text
                        } else {
                            t.fg_3
                        })),
                ),
        );
    }
    if here.len() > shown {
        aside = aside.child(
            text(trf!("server.and_more", count = here.len() - shown))
                .font(font::BODY_L)
                .color(t.fg_3)
                .py(space::S2),
        );
    }
    aside
}

fn room_lines(s: &State, t: &Theme, r: &Room, sheets: &mut Vec<El>) -> El {
    let p = &s.screens.party;
    let caps = p.caps.as_ref().expect("a room needs the capabilities");
    let host = r.self_can_manage_room;
    let voting = r.selection_mode == "vote";
    let playing = r.phase == "playing";
    let busy = p.busy || !p.connected;
    // The lines stay where they are while the room updates, so that focus does too. A press in
    // the meantime does nothing.
    let act = move |line: Line, key: &str, press: fn(&mut State, &mut Tx)| {
        line.build(t)
            .key(key.to_owned())
            .aria_disabled(busy)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if !busy {
                    press(s, tx);
                }
            })
    };
    let mut lines = tv::list(LINES);
    let offer = candidate(s, r);

    let title = match &r.selected_content_id {
        Some(id) => match s.catalog.item(id).filter(|_| playing) {
            Some(item) => Some(item.title.as_str()),
            None => p.title.as_deref(),
        },
        None => Some(tr("party.nothing_yet")),
    };
    let chosen = r.selected_content_id.is_some();
    let help = if playing || offer.is_some() || (chosen && !voting) {
        None
    } else if voting {
        Some(tr("party.suggest_help"))
    } else if host {
        Some(tr("party.pick_help"))
    } else {
        Some(tr("party.host_picking"))
    };
    let head = head(t, title.unwrap_or(tr("common.loading")), help);

    if playing {
        if !p.active && r.up_next.is_none() {
            lines = lines.child(act(
                Line::new(tr("party.return")).icon(&icons::PLAY),
                "party-return",
                |s, _| start_player(s),
            ));
        }
        if host && r.up_next.is_some() {
            lines = lines
                .child(act(
                    Line::new(tr("party.play_now")).icon(&icons::PLAY),
                    "party-now",
                    |s, _| advance(s, true),
                ))
                .child(act(
                    Line::new(tr("party.cancel_advance")).icon(&icons::X),
                    "party-cancel",
                    |s, _| advance(s, false),
                ));
        }
    } else if !voting && chosen {
        if host {
            lines = lines.child(act(
                Line::new(tr("party.start")).icon(&icons::PLAY),
                "party-start-all",
                |s, _| change(s, Action::Start),
            ));
            if caps.party_upgrades
                && let Some(at) = r.resume_position_seconds.filter(|v| *v > 0.)
            {
                let label = trf!("party.resume", time = format::timecode(at as u32));
                lines = lines.child(act(
                    Line::new(&label).icon(&icons::HISTORY),
                    "party-resume",
                    |s, _| send(s, Message::Resume),
                ));
            }
        } else if caps.lobby_ready {
            let ready = r.members.iter().any(|m| m.is_self && m.lobby_ready);
            lines = lines.child(
                act(
                    Line::new(tr("party.ready_up"))
                        .icon(&icons::CHECK)
                        .switch(ready),
                    "party-ready",
                    |s, _| {
                        let ready =
                            s.screens.party.room.as_ref().is_some_and(|r| {
                                r.members.iter().any(|m| m.is_self && m.lobby_ready)
                            });
                        send(s, Message::LobbyReady(!ready));
                    },
                )
                .role("switch")
                .checked(ready),
            );
        }
    }
    if let Some((item, label, op)) = offer {
        lines = lines.child(
            Line::new(label)
                .detail(item.title.as_str())
                .icon(&icons::PLUS)
                .build(t)
                .key("party-choose")
                .aria_disabled(busy)
                .on_press(move |s: &mut State| {
                    if !busy {
                        change(s, op.clone());
                    }
                }),
        );
    }
    if voting && !playing && !p.suggestions.is_empty() {
        lines = lines.child(tv::heading(t, tr("party.suggestions")));
        for entry in &p.suggestions {
            lines = lines.child(suggestion(s, t, entry, host, busy, sheets));
        }
    }
    if host {
        lines = lines.child(tv::heading(t, tr("party.rules")));
        let play = r.guest_control_policy == "guest_play_pause";
        let current = if r.guests_can_seek {
            2
        } else {
            usize::from(play)
        };
        let mut options = vec![tr("party.host_only"), tr("party.play_pause")];
        if caps.party_upgrades {
            options.push(tr("party.all_controls"));
        }
        let rule = |key, label, options: Vec<&str>, current: usize, pick: fn(usize) -> Action| {
            let options: Vec<_> = options
                .into_iter()
                .enumerate()
                .map(|(i, name)| (name.to_owned(), i == current))
                .collect();
            tv::choice(
                t,
                &s.menus,
                menus,
                tv::Choice {
                    key,
                    label,
                    help: None,
                    options: &options,
                    value_width: 150.,
                },
                move |s: &mut State, i: usize, _: &mut Tx| {
                    if !busy && i != current {
                        change(s, pick(i));
                    }
                },
            )
        };
        let (line, sheet) = rule(
            "party-policy",
            tr("party.controls"),
            options,
            current,
            |i| Action::Policy {
                play: i != 0,
                seek: i == 2,
            },
        );
        lines = lines.child(line);
        sheets.extend(sheet);
        if !playing && caps.selection_mode_switch {
            let (line, sheet) = rule(
                "party-mode",
                tr("party.selection"),
                vec![tr("party.host_pick"), tr("party.voting")],
                usize::from(voting),
                |i| Action::Mode(i == 1),
            );
            lines = lines.child(line);
            sheets.extend(sheet);
        }
        if playing && caps.stop_playback && r.up_next.is_none() {
            lines = lines.child(act(
                Line::new(tr("party.stop")).icon(&icons::X),
                "party-stop",
                |s, _| change(s, Action::Stop),
            ));
        }
    }
    let (label, question) = if host {
        (tr("party.end"), tr("party.end_question"))
    } else {
        (tr("party.leave"), tr("party.leave_question"))
    };
    let answers = vec![
        Item::new("stay", tr("party.stay")).into(),
        Item::new("leave", label)
            .icon(&icons::SIGN_OUT)
            .danger()
            .into(),
    ];
    let anchor = format!("{LEAVE}-line");
    sheets.extend(Menu::new(LEAVE, &anchor, &answers).label(question).build(
        t,
        &s.menus,
        menus,
        move |s: &mut State, id: &str, tx: &mut Tx| match id {
            "leave" if host => change(s, Action::Close),
            "leave" => exit(s, tx),
            _ => {}
        },
    ));
    lines = lines.child(
        Line::new(label)
            .icon(&icons::SIGN_OUT)
            .danger(true)
            .build(t)
            .key(anchor)
            .on_press(move |s: &mut State| s.menus.show(LEAVE, &answers)),
    );
    body("party-content", head, lines).on_mount(|_: &mut State, tx: &mut Tx| tx.focus(LINES, true))
}

fn send(s: &mut State, message: Message) {
    if let Some(socket) = &s.screens.party.socket {
        socket.send(message);
    }
}

fn advance(s: &mut State, play: bool) {
    let next = s
        .screens
        .party
        .room
        .as_ref()
        .and_then(|r| r.up_next.as_ref());
    if let Some(transition) = next.map(|n| n.transition_id.clone()) {
        send(s, Message::Advance { transition, play });
    }
}

/// One title to vote on. A guest votes with one press. The host can also start it, so there it
/// opens both choices.
fn suggestion(
    s: &State,
    t: &Theme,
    entry: &Suggestion,
    host: bool,
    busy: bool,
    sheets: &mut Vec<El>,
) -> El {
    let votes = trf!("party.votes", count = entry.vote_count);
    let line = Line::new(&entry.title)
        .value(votes.as_str())
        .checked(entry.voted_by_me);
    let key = format!("vote-{}", entry.id);
    let vote = Action::Vote(entry.id.clone(), !entry.voted_by_me);
    let line = line.build(t).key(key.clone()).aria_disabled(busy);
    if !host {
        return line.on_press(move |s: &mut State| {
            if !busy {
                change(s, vote.clone());
            }
        });
    }
    let label = if entry.voted_by_me {
        tr("party.unvote_line")
    } else {
        tr("party.vote_line")
    };
    let entries: Vec<Entry> = vec![
        Item::new("vote", label).icon(&icons::CHECK).into(),
        Item::new("play", tr("party.start"))
            .icon(&icons::PLAY)
            .into(),
    ];
    let menu = format!("{VOTE}-{}", entry.id);
    let promote = Action::Promote(entry.id.clone());
    sheets.extend(
        Menu::new(&menu, &key, &entries)
            .label(&votes)
            .subject(&entry.title)
            .build(
                t,
                &s.menus,
                menus,
                move |s: &mut State, id: &str, _: &mut Tx| {
                    if !busy {
                        let op = if id == "play" { &promote } else { &vote };
                        change(s, op.clone());
                    }
                },
            ),
    );
    line.on_press(move |s: &mut State| s.menus.show(&menu, &entries))
}
