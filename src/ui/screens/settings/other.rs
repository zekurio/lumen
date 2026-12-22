//! Device preferences apply to the next playback. The account panes reuse
//! the same session and profile gates as the window header.

use crate::i18n::tr;
use crate::player::Preferences;
use crate::ui::{
    icons,
    kit::{
        Button,
        controls::{Avatar, Kbd, Segmented, Switch},
        overlay::{Entry, Item, Menu, menu},
    },
};
use rune::{Align, El, Side, Tx, col, row, text};

use crate::app::{SettingsPane, State};
use crate::theme::{Theme, tok::space};
use crate::ui::font;
use crate::ui::kit::controls::SettingRow;

fn title(t: &Theme, title: &str) -> El {
    text(title.to_owned())
        .font(font::HEAD_M)
        .color(t.fg)
        .role("heading")
        .mb(14.0)
}

fn line(t: &Theme, words: String) -> El {
    text(words).font(font::BODY).color(t.fg_2).wrap().w_full()
}

const LANGUAGES: &[&str] = &[
    "en", "de", "fr", "es", "it", "nl", "sv", "da", "no", "fi", "pl", "ja", "ko", "zh", "pt", "ru",
    "tr", "ar",
];

#[derive(Clone, Copy)]
enum List {
    Quality,
    Audio,
    Subtitles,
    Font,
    Color,
    Edge,
    Output,
}

impl List {
    fn options(self, s: &State) -> Vec<(String, String)> {
        match self {
            Self::Font | Self::Color | Self::Edge => {
                let options: &[(&str, &str)] = match self {
                    Self::Font => &[
                        ("sans-serif", tr("Sans serif")),
                        ("serif", tr("Serif")),
                        ("monospace", tr("Monospace")),
                    ],
                    Self::Color => &[
                        ("white", tr("White")),
                        ("yellow", tr("Yellow")),
                        ("cyan", tr("Cyan")),
                        ("green", tr("Green")),
                    ],
                    Self::Edge => &[
                        ("outline", tr("Outline")),
                        ("shadow", tr("Shadow")),
                        ("box", tr("Dark background")),
                        ("none", tr("None")),
                    ],
                    _ => unreachable!(),
                };
                options
                    .iter()
                    .map(|&(id, name)| (id.into(), name.into()))
                    .collect()
            }
            Self::Quality => [
                "auto",
                "2160p",
                "1080p",
                "720p",
                "480p",
                "2160p-high",
                "2160p-medium",
                "2160p-low",
                "1080p-high",
                "1080p-medium",
                "1080p-low",
                "720p-high",
                "720p-medium",
                "720p-low",
                "480p-low",
            ]
            .into_iter()
            .map(|id| {
                (
                    id.into(),
                    if id == "auto" {
                        tr("Auto").into()
                    } else {
                        id.replace('-', " · ")
                    },
                )
            })
            .collect(),
            Self::Output => {
                let mut out = vec![(String::new(), tr("System default").into())];
                if let Some(devices) = &s.screens.settings.outputs {
                    out.extend_from_slice(devices);
                }
                out
            }
            Self::Audio | Self::Subtitles => {
                let mut out = vec![(String::new(), tr("Use server default").into())];
                if matches!(self, Self::Subtitles) {
                    out.push(("off".into(), tr("Off").into()));
                }
                out.extend(LANGUAGES.iter().map(|code| {
                    (
                        code.to_string(),
                        crate::model::format::language(code).to_owned(),
                    )
                }));
                out
            }
        }
    }

    fn value(self, p: &mut Preferences) -> &mut String {
        match self {
            Self::Quality => &mut p.quality,
            Self::Audio => &mut p.audio_language,
            Self::Subtitles => &mut p.subtitle_language,
            Self::Font => &mut p.subtitle_style.font,
            Self::Color => &mut p.subtitle_style.color,
            Self::Edge => &mut p.subtitle_style.edge,
            Self::Output => &mut p.audio_device,
        }
    }

    fn row(self, s: &State, t: &Theme, layers: &mut Vec<El>) -> El {
        let (key, label, hint) = match self {
            Self::Quality => (
                "settings-quality",
                tr("Video quality"),
                tr(
                    "Choose Auto, a resolution, or a specific bitrate tier. Silo selects the stream.",
                ),
            ),
            Self::Audio => (
                "settings-audio-language",
                tr("Audio language"),
                tr("Use the first match, or let the server choose."),
            ),
            Self::Subtitles => (
                "settings-sub-language",
                tr("Subtitle language"),
                tr("The server can select a track or leave subtitles off."),
            ),
            Self::Font => (
                "settings-sub-font",
                tr("Font"),
                tr("Applies to plain text subtitles on your next playback."),
            ),
            Self::Color => (
                "settings-sub-color",
                tr("Text colour"),
                tr("Styled subtitles may specify their own colours."),
            ),
            Self::Edge => (
                "settings-sub-edge",
                tr("Text contrast"),
                tr("Keep subtitles legible over bright scenes."),
            ),
            Self::Output => (
                "settings-output",
                tr("Output device"),
                tr("Used the next time you play a title."),
            ),
        };
        let trigger = format!("{key}-trigger");
        let choices = self.options(s);
        let mut prefs = s.connection.playback.clone();
        let value = self.value(&mut prefs);
        let mut label_text = tr("Unavailable").to_owned();
        let entries: Vec<Entry> = choices
            .iter()
            .enumerate()
            .map(|(index, (id, name))| {
                if id == value {
                    label_text = name.clone();
                }
                Item::new(index.to_string(), name.clone())
                    .checked(id == value)
                    .into()
            })
            .collect();
        layers.extend(
            Menu::new(key, &trigger, &entries)
                .label(label)
                .width(260.)
                .place(Side::Bottom, Align::End)
                .build(
                    t,
                    &s.menus,
                    super::menus,
                    move |s: &mut State, id: &str, _: &mut Tx| {
                        if let Some((id, _)) = id.parse::<usize>().ok().and_then(|i| choices.get(i))
                        {
                            self.value(&mut s.connection.playback).clone_from(id);
                            s.connection.save();
                        }
                    },
                ),
        );
        let button = menu::trigger(
            Button::new(&label_text)
                .trailing(&icons::CHEVRON_DOWN)
                .build(t)
                .max_w(240.),
            key,
            s.menus.is(key),
        )
        .key(trigger)
        .on_press(move |s: &mut State| s.menus.toggle(key, &entries));
        let setting = SettingRow::new(label)
            .label_width(None)
            .help(hint)
            .end(true);
        let setting = if matches!(self, Self::Output | Self::Font | Self::Color | Self::Edge) {
            setting
        } else {
            setting.first()
        };
        setting.build(t, button)
    }
}

fn toggle(
    t: &Theme,
    key: &str,
    label: &str,
    hint: &str,
    active: bool,
    change: fn(&mut Preferences),
) -> El {
    SettingRow::new(label)
        .label_width(None)
        .end(true)
        .help(hint)
        .build(
            t,
            Switch::new(active, label)
                .build(t)
                .key(key)
                .on_press(move |s: &mut State| {
                    change(&mut s.connection.playback);
                    s.connection.save();
                }),
        )
}

fn profiles(s: &State, t: &Theme, mut body: El) -> El {
    if s.catalog.profiles().is_empty() {
        return body.child(line(t, tr("Sign in to choose a profile.").into()));
    }
    for profile in s.catalog.profiles() {
        let id = profile.id.clone();
        let current = s.catalog.profile().is_some_and(|p| p.id == id);
        let mut entry = row()
            .w_full()
            .py(space::S3)
            .gap(space::S3)
            .items_center()
            .child(Avatar::profile(profile, s.artwork.as_ref()).build(t))
            .child(
                text(profile.name.clone())
                    .font(font::STRONG)
                    .color(t.fg)
                    .grow(1.)
                    .shrink(),
            );
        if current {
            entry = entry.child(
                text(tr("Current profile"))
                    .font(font::SMALL)
                    .color(t.accent_text),
            );
        } else {
            let mut action = Button::new(tr("Switch"));
            if profile.has_pin {
                action = action.icon(&icons::LOCK);
            }
            entry = entry.child(
                action
                    .build(t)
                    .key(format!("settings-profile-{id}"))
                    .on_press(move |s: &mut State| {
                        if s.is_demo() {
                            s.catalog.set_profile(&id);
                        } else {
                            crate::ui::screens::signin::select(s, &id);
                        }
                    }),
            );
        }
        body = body.child(entry);
    }
    body
}

fn skip_row(s: &State, t: &Theme, forward: bool) -> El {
    const STEPS: [u8; 5] = [5, 10, 15, 30, 60];
    let (label, key, seconds) = if forward {
        (
            tr("Skip forward"),
            "settings-forward",
            s.connection.playback.skip_forward,
        )
    } else {
        (
            tr("Skip back"),
            "settings-back",
            s.connection.playback.skip_back,
        )
    };
    let selected = STEPS.iter().position(|v| *v == seconds).unwrap_or(1);
    SettingRow::new(label).label_width(None).end(true).build(
        t,
        Segmented::new(key, label, &["5s", "10s", "15s", "30s", "60s"], selected)
            .on_select(move |s: &mut State, i, _: &mut Tx| {
                let prefs = &mut s.connection.playback;
                if forward {
                    prefs.skip_forward = STEPS[i];
                } else {
                    prefs.skip_back = STEPS[i];
                }
                s.connection.save();
            })
            .build(t),
    )
}

fn shortcuts(s: &State, t: &Theme, mut body: El) -> El {
    use crate::ui::kit::controls::kbd;
    body = body.child(line(
        t,
        tr("Choose a playback shortcut, then press a letter. Assigned letters swap places. Esc cancels.").into(),
    ).mb(space::S3));
    for &(action, default) in crate::app::connection::SHORTCUTS {
        let label = if s.screens.settings.binding == Some(default) {
            tr("Press a letter").into()
        } else {
            s.connection.binding(default).to_uppercase()
        };
        body = body.child(
            SettingRow::new(tr(action))
                .label_width(None)
                .end(true)
                .build(
                    t,
                    Button::new(&label)
                        .sm()
                        .build(t)
                        .key(format!("shortcut-{default}"))
                        .on_press(move |s: &mut State| s.screens.settings.binding = Some(default)),
                ),
        );
    }
    body = body
        .child(
            row().child(
                Button::new(tr("Restore defaults"))
                    .quiet()
                    .build(t)
                    .key("shortcuts-reset")
                    .on_press(|s: &mut State| {
                        s.screens.settings.binding = None;
                        s.connection.shortcuts.clear();
                        s.connection.save();
                    }),
            ),
        )
        .child(title(t, tr("Other controls")).mt(space::S5));
    for (i, (action, keys)) in [
        (tr("Search"), kbd::SEARCH_SHORTCUT),
        (tr("Go back"), kbd::BACK_SHORTCUT),
        (tr("Open focused item"), "Enter"),
        (tr("Play focused library title"), "P"),
        (tr("Play or pause"), "Space"),
        (tr("Skip back or forward"), "← / →"),
        (tr("Volume"), "↑ / ↓"),
        (
            tr("Fullscreen"),
            kbd::FULLSCREEN_SHORTCUT.trim_start_matches("F / "),
        ),
        (tr("Previous or next episode"), "Shift P / Shift N"),
        (tr("Change speed"), "< / >"),
        (tr("Jump to a tenth"), "0 – 9"),
        (tr("Close controls or go back"), "Esc"),
    ]
    .into_iter()
    .enumerate()
    {
        let setting = SettingRow::new(action).label_width(None).end(true);
        let setting = if i == 0 { setting.first() } else { setting };
        body = body.child(setting.build(t, Kbd::new(keys).build(t)));
    }
    body
}

pub(super) fn pane(s: &State, t: &Theme, pane: SettingsPane, layers: &mut Vec<El>) -> El {
    let name = super::NAV[super::index_of(pane)].1;
    let body = col()
        .key(format!("settings-pane-{}", name.to_lowercase()))
        .w_full()
        .child(title(t, tr(name)));
    let prefs = &s.connection.playback;
    match pane {
        SettingsPane::Playback => body
            .child(List::Quality.row(s, t, layers))
            .child(skip_row(s, t, false))
            .child(skip_row(s, t, true))
            .child(toggle(
                t,
                "settings-autoplay",
                tr("Play next episode"),
                tr("Continue automatically at the end of an episode."),
                prefs.next_episode,
                |p| p.next_episode = !p.next_episode,
            ))
            .child(toggle(
                t,
                "settings-skip",
                tr("Skip intros"),
                tr("Skip the intro when the server provides a marker."),
                prefs.skip_intro,
                |p| p.skip_intro = !p.skip_intro,
            )),
        SettingsPane::Audio => body
            .child(List::Audio.row(s, t, layers))
            .child(List::Output.row(s, t, layers)),
        SettingsPane::Subtitles => {
            let sizes = [0.75, 1., 1.25, 1.5, 2.];
            let selected = sizes
                .iter()
                .position(|v| *v == prefs.subtitle_scale)
                .unwrap_or(1);
            body.child(List::Subtitles.row(s, t, layers))
                .child(
                    SettingRow::new(tr("Text size"))
                        .help(tr("Applies to text rendered by Lumen."))
                        .label_width(None)
                        .end(true)
                        .build(
                            t,
                            Segmented::new(
                                "settings-size",
                                tr("Subtitle size"),
                                &["75%", "100%", "125%", "150%", "200%"],
                                selected,
                            )
                            .tight(true)
                            .on_select(move |s, i, _| {
                                s.connection.playback.subtitle_scale = sizes[i];
                                s.connection.save();
                            })
                            .build(t),
                        ),
                )
                .child(List::Font.row(s, t, layers))
                .child(List::Color.row(s, t, layers))
                .child(List::Edge.row(s, t, layers))
        }
        SettingsPane::Profiles => profiles(s, t, body),
        SettingsPane::Shortcuts => shortcuts(s, t, body),
        _ => unreachable!(),
    }
}
