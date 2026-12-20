//! Device preferences apply to the next playback. The account panes reuse
//! the same session and profile gates as the window header.

use crate::app::Route;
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

/// A value in a settings row: text that wraps in the room the row leaves it.
fn fact(key: &str, words: String, color: rune::Color) -> El {
    text(words)
        .key(key.to_owned())
        .font(font::BODY)
        .color(color)
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
}

pub(super) fn about(s: &State, t: &Theme) -> El {
    let version = format!("{} {}", crate::NAME, env!("CARGO_PKG_VERSION"));
    let (engine, engine_color) = match &s.engine {
        Ok(versions) => (versions.clone(), t.fg_2),
        Err(error) => (
            format!(
                "libmpv did not start, so Lumen cannot play anything: {error}. Install mpv and \
                 start Lumen again."
            ),
            t.danger,
        ),
    };
    let server = match &s.server {
        Some(server) => format!(
            "{} · {} at {}",
            s.connection.backend.name(),
            server.name,
            server.host()
        ),
        None => "No server yet. Connect one from the start screen.".to_owned(),
    };
    let mut rows = col()
        .key("settings-about")
        .w_full()
        .child(title(t, "About"))
        .child(
            SettingRow::new("Version")
                .first()
                .build(t, fact("settings-about-version", version, t.fg_2)),
        )
        .child(
            SettingRow::new("Player engine")
                .help("libmpv decodes and plays the media.")
                .build(t, fact("settings-about-engine", engine, engine_color)),
        )
        .child(SettingRow::new("Server").build(t, fact("settings-about-server", server, t.fg_2)));
    if s.is_demo() {
        rows = rows.child(
            SettingRow::new("Sample data").build(
                t,
                fact(
                    "settings-about-demo",
                    "The libraries in this window are sample data. Nothing in them comes from \
                     a server."
                        .to_owned(),
                    t.fg_2,
                ),
            ),
        );
    }
    rows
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
                        ("sans-serif", "Sans serif"),
                        ("serif", "Serif"),
                        ("monospace", "Monospace"),
                    ],
                    Self::Color => &[
                        ("white", "White"),
                        ("yellow", "Yellow"),
                        ("cyan", "Cyan"),
                        ("green", "Green"),
                    ],
                    Self::Edge => &[
                        ("outline", "Outline"),
                        ("shadow", "Shadow"),
                        ("box", "Dark background"),
                        ("none", "None"),
                    ],
                    _ => unreachable!(),
                };
                options
                    .iter()
                    .map(|&(id, name)| (id.into(), name.into()))
                    .collect()
            }
            Self::Quality => ["auto", "2160p", "1080p", "720p", "480p"]
                .iter()
                .map(|&id| {
                    (
                        id.into(),
                        if id == "auto" {
                            "Auto".into()
                        } else {
                            id.into()
                        },
                    )
                })
                .collect(),
            Self::Output => {
                let mut out = vec![(String::new(), "System default".into())];
                if let Some(devices) = &s.screens.settings.outputs {
                    out.extend_from_slice(devices);
                }
                out
            }
            Self::Audio | Self::Subtitles => {
                let mut out = vec![(String::new(), "Use server default".into())];
                if matches!(self, Self::Subtitles) {
                    out.push(("off".into(), "Off".into()));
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
                "Video quality",
                "Your server chooses a stream for each title and connection.",
            ),
            Self::Audio => (
                "settings-audio-language",
                "Audio language",
                "Use the first match, or let the server choose.",
            ),
            Self::Subtitles => (
                "settings-sub-language",
                "Subtitle language",
                "The server can select a track or leave subtitles off.",
            ),
            Self::Font => (
                "settings-sub-font",
                "Font",
                "Applies to plain text subtitles on your next playback.",
            ),
            Self::Color => (
                "settings-sub-color",
                "Text colour",
                "Styled subtitles may specify their own colours.",
            ),
            Self::Edge => (
                "settings-sub-edge",
                "Text contrast",
                "Keep subtitles legible over bright scenes.",
            ),
            Self::Output => (
                "settings-output",
                "Output device",
                "Used the next time you play a title.",
            ),
        };
        let trigger = format!("{key}-trigger");
        let choices = self.options(s);
        let mut prefs = s.connection.playback.clone();
        let value = self.value(&mut prefs);
        let mut label_text = "Unavailable".to_owned();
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
        return body.child(line(t, "Sign in to choose a profile.".into()));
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
                text("Current profile")
                    .font(font::SMALL)
                    .color(t.accent_text),
            );
        } else {
            let mut action = Button::new("Switch");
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

fn server(s: &State, t: &Theme, mut body: El) -> El {
    let Some(server) = s.server.as_ref() else {
        return body.child(
            row().child(
                Button::new("Connect to a server")
                    .primary()
                    .build(t)
                    .key("settings-connect")
                    .on_press(|s: &mut State| s.go(Route::SignIn)),
            ),
        );
    };
    body = body.child(
        SettingRow::new(&server.name)
            .label_width(None)
            .first()
            .help(if s.is_demo() {
                "Sample data"
            } else {
                &server.url
            })
            .end(true)
            .build(
                t,
                Button::new("Change server")
                    .build(t)
                    .key("settings-change-server")
                    .on_press(|s: &mut State| {
                        s.leave_server();
                        s.go(Route::SignIn);
                    }),
            ),
    );
    if s.catalog.profile().is_some() {
        body = body.child(
            SettingRow::new("Account")
                .label_width(None)
                .end(true)
                .help("Sign out of this server on this device.")
                .build(
                    t,
                    Button::new("Sign out")
                        .icon(&icons::SIGN_OUT)
                        .build(t)
                        .key("settings-sign-out")
                        .on_press(State::sign_out),
                ),
        );
    }
    body
}

fn shortcuts(t: &Theme, mut body: El) -> El {
    use crate::ui::kit::controls::kbd;
    for (i, (action, keys)) in [
        ("Search", kbd::SEARCH_SHORTCUT),
        ("Go back", kbd::BACK_SHORTCUT),
        ("Open focused item", "Enter"),
        ("Play focused library title", "P"),
        ("Play or pause", "Space / K"),
        ("Back or forward 10 seconds", "← / →"),
        ("Volume", "↑ / ↓"),
        ("Mute", "M"),
        ("Fullscreen", kbd::FULLSCREEN_SHORTCUT),
        ("Audio tracks", "A"),
        ("Subtitles", "C"),
        ("Skip intro or credits", "S"),
        ("Previous or next episode", "Shift P / Shift N"),
        ("Change speed", "< / >"),
        ("Jump to a tenth", "0 – 9"),
        ("Close controls or go back", "Esc"),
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
        .child(title(t, name));
    let prefs = &s.connection.playback;
    match pane {
        SettingsPane::Playback => body
            .child(List::Quality.row(s, t, layers))
            .child(toggle(
                t,
                "settings-autoplay",
                "Play next episode",
                "Continue automatically at the end of an episode.",
                prefs.next_episode,
                |p| p.next_episode = !p.next_episode,
            ))
            .child(toggle(
                t,
                "settings-skip",
                "Skip intros",
                "Skip the intro when the server provides a marker.",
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
                    SettingRow::new("Text size")
                        .help("Applies to text rendered by Lumen.")
                        .label_width(None)
                        .end(true)
                        .build(
                            t,
                            Segmented::new(
                                "settings-size",
                                "Subtitle size",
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
        SettingsPane::Server => server(s, t, body),
        SettingsPane::Shortcuts => shortcuts(t, body),
        _ => unreachable!(),
    }
}
