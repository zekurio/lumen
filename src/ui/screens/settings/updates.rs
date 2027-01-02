//! The installed version and the updates offered for it share the About pane.

use lumen_updater::Channel;
use rune::{El, Tx, col, row, text};

use crate::app::{
    State,
    updates::{Action, Status, act},
};
use crate::i18n::{tr, trf};
use crate::theme::{Theme, tok::space};
use crate::ui::{
    font, icons,
    kit::{
        Button,
        controls::{Segmented, SettingRow, Switch},
        progress,
    },
};

pub(super) const CHANNELS: [Channel; 2] = [Channel::Stable, Channel::Nightly];

pub(super) fn names() -> [&'static str; 2] {
    [tr("updates.stable"), tr("updates.nightly")]
}

pub(super) fn select(s: &mut State, i: usize, tx: &mut Tx) {
    if CHANNELS[i] != s.updates.channel() {
        act(s, tx, Action::Select(CHANNELS[i]));
    }
}

pub(super) struct Toggle {
    pub key: &'static str,
    pub label: String,
    pub help: &'static str,
    pub on: bool,
    pub action: Action,
}

pub(super) fn toggles(s: &State) -> impl Iterator<Item = Toggle> {
    let u = &s.updates;
    let rc = u
        .rc_target()
        .or_else(|| u.candidate())
        .filter(|_| u.channel() == Channel::Stable)
        .map(|version| {
            let on = u.rc_target().is_some();
            // The offer names a particular RC, the subscription names its final release.
            let version = version.split('-').next().unwrap_or(version);
            Toggle {
                key: "settings-updates-rc",
                label: trf!("updates.rc", version),
                help: tr("updates.rc_help"),
                on,
                action: if on { Action::LeaveRc } else { Action::JoinRc },
            }
        });
    let automatic = (!u.managed()).then(|| Toggle {
        key: "settings-updates-automatic",
        label: tr("updates.automatic").into(),
        help: tr("updates.automatic_help"),
        on: u.automatic(),
        action: Action::ToggleAutomatic,
    });
    rc.into_iter().chain(automatic)
}

pub(super) struct Summary {
    pub message: String,
    pub checked: Option<String>,
    pub can_check: bool,
    pub progress: Option<u8>,
    pub failed: bool,
}

pub(super) fn summary(s: &State) -> Summary {
    let u = &s.updates;
    let version = u.version().unwrap_or_default();
    let status = u.status();
    let mut checked = u.last_check().map(|minutes| {
        let time = match minutes {
            0 => tr("time.just_now").into(),
            1..60 => trf!("time.minutes_ago", minutes),
            _ => trf!("time.hours_ago", hours = minutes / 60),
        };
        trf!("updates.last_check", time)
    });
    let message = match status {
        Status::Idle => checked.take().unwrap_or_else(|| tr("updates.idle").into()),
        Status::Checking => tr("updates.checking").into(),
        Status::Current => tr("updates.current").into(),
        Status::Available => trf!("updates.available", version),
        Status::Downloading(percent) => trf!("updates.downloading", version, percent),
        Status::Ready => trf!("updates.ready", version),
        Status::Installing => trf!("updates.installing", version),
        Status::Failed => tr("updates.failed").into(),
        Status::Unpublished => tr("updates.unpublished").into(),
    };
    Summary {
        message,
        checked,
        can_check: !matches!(
            status,
            Status::Checking | Status::Downloading(_) | Status::Installing
        ),
        progress: match status {
            Status::Downloading(percent) => Some(percent),
            _ => None,
        },
        failed: matches!(status, Status::Failed),
    }
}

/// The channel picker never confirms a downgrade. Name the older version on both
/// the download and the restart button, including when a download is already staged.
fn install_action(
    status: Status,
    version: &str,
    downgrade: bool,
    managed: bool,
) -> Option<(String, Action)> {
    if managed {
        return None;
    }
    match (status, downgrade) {
        (Status::Available, false) => Some((tr("updates.download").into(), Action::Download)),
        (Status::Available, true) => Some((
            trf!("updates.download_downgrade", version),
            Action::Download,
        )),
        (Status::Ready, false) => Some((tr("updates.install").into(), Action::Install)),
        (Status::Ready, true) => {
            Some((trf!("updates.install_downgrade", version), Action::Install))
        }
        _ => None,
    }
}

pub(super) fn actions(s: &State) -> impl Iterator<Item = (&'static str, String, Action)> {
    let u = &s.updates;
    let install = u.version().and_then(|version| {
        let (label, action) = install_action(u.status(), version, u.downgrade(), u.managed())?;
        let key = if matches!(action, Action::Download) {
            "settings-updates-download"
        } else {
            "settings-updates-install"
        };
        Some((key, label, action))
    });
    let notes = u.version().map(|_| {
        let label = if u.managed() {
            tr("updates.release")
        } else {
            tr("about.release_notes")
        };
        ("settings-updates-notes", label.to_owned(), Action::Notes)
    });
    install.into_iter().chain(notes)
}

pub(super) fn desktop(s: &State, t: &Theme) -> El {
    let mut header = row().w_full().items_center().justify_between().child(
        text(tr("updates.title"))
            .font(font::HEAD_L)
            .color(t.fg)
            .role("heading"),
    );
    let mut body = col().w_full().mt(space::S5).gap(space::S2);
    let detail = |words: &str| text(words).font(font::BODY_L).color(t.fg_2).wrap();
    if !s.updates.enabled() {
        return body.child(header).child(detail(tr("updates.disabled")));
    }
    let summary = summary(s);
    header = header.child(
        Button::new(tr("updates.check"))
            .icon(&icons::REFRESH)
            .disabled(!summary.can_check)
            .build(t)
            .key("settings-updates-check")
            .on_press(|s: &mut State, tx: &mut Tx| act(s, tx, Action::Check)),
    );
    body = body.child(header).child(
        text(summary.message)
            .key("settings-updates-status")
            .font(font::SETTING)
            .color(if summary.failed { t.danger } else { t.fg })
            .wrap(),
    );
    if let Some(percent) = summary.progress {
        body = body.child(progress::timeline(t, f32::from(percent) / 100.));
    }
    if let Some(checked) = summary.checked {
        body = body.child(detail(&checked));
    }
    if s.updates.managed() {
        body = body.child(detail(tr("updates.managed")));
    }
    if s.updates.version().is_some() {
        let buttons = actions(s).map(|(key, label, action)| {
            let button = Button::new(&label);
            let button = match action {
                Action::Notes => button,
                _ if s.updates.downgrade() => button.danger(),
                _ => button.primary(),
            };
            button
                .build(t)
                .key(key)
                .on_press(move |s: &mut State, tx: &mut Tx| act(s, tx, action))
        });
        body = body.child(row().w_full().flex_wrap().gap(space::S2).children(buttons));
    }
    let channel = tr("updates.channel");
    let selected = usize::from(s.updates.channel() == Channel::Nightly);
    let mut controls = col().w_full().child(
        SettingRow::new(channel)
            .label_width(None)
            .first()
            .help(tr("updates.channel_help"))
            .build(
                t,
                Segmented::new("settings-updates-channel", channel, &names(), selected)
                    .large()
                    .on_select(select)
                    .build(t),
            ),
    );
    for toggle in toggles(s) {
        controls = controls.child(
            SettingRow::new(&toggle.label)
                .label_width(None)
                .help(toggle.help)
                .build(
                    t,
                    Switch::new(toggle.on, &toggle.label)
                        .build(t)
                        .key(toggle.key)
                        .on_press(move |s: &mut State, tx: &mut Tx| act(s, tx, toggle.action)),
                ),
        );
    }
    body.child(controls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Route, SettingsPane};
    use crate::ui::tv::testing::Remote;
    use rune::Key;

    #[test]
    fn the_remote_opens_the_channel_sheet_and_returns_to_the_same_line() {
        let mut s = State {
            route: Route::Settings(SettingsPane::About),
            ..State::default()
        };
        s.updates.enable_for_test();
        let mut remote = Remote::new(s);
        remote.walk([Key::Right, Key::Down]);
        assert_eq!(remote.focus(), "settings-updates-status");
        remote.walk([Key::Down, Key::Enter]);
        assert_eq!(remote.focus(), "settings-updates-channel-item-0");
        remote.press(Key::Down);
        assert_eq!(remote.focus(), "settings-updates-channel-item-1");
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "settings-updates-channel-trigger");
        assert_eq!(remote.rt.state.updates.channel(), Channel::Nightly);
        remote.press(Key::Enter);
        assert_eq!(remote.focus(), "settings-updates-channel-item-1");
        remote.walk([Key::Escape, Key::Down]);
        assert_eq!(remote.focus(), "settings-updates-automatic");
        let before = remote.rt.state.updates.automatic();
        remote.press(Key::Enter);
        assert_ne!(remote.rt.state.updates.automatic(), before);
    }

    #[test]
    fn both_downgrade_actions_name_the_target_and_managed_builds_offer_neither() {
        let version = "1.2.3";
        let download = install_action(Status::Available, version, true, false).unwrap();
        assert!(matches!(download.1, Action::Download));
        assert_eq!(download.0, trf!("updates.download_downgrade", version));
        let restart = install_action(Status::Ready, version, true, false).unwrap();
        assert!(matches!(restart.1, Action::Install));
        assert_eq!(restart.0, trf!("updates.install_downgrade", version));
        for status in [Status::Available, Status::Ready] {
            assert!(install_action(status, version, false, true).is_none());
        }
    }
}
