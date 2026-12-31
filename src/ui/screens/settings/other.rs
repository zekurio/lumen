//! Device preferences apply to the next playback. The account panes reuse
//! the same session and profile gates as the window header.

use crate::i18n::{tr, trf};
use crate::player::Preferences;
use crate::ui::{
    icons,
    kit::{
        Button,
        controls::{Segmented, Switch, kbd},
        focus_ring,
        overlay::{Entry, Item, Menu, menu},
    },
};
use rune::{Align, Chord, ChordKey, El, Side, Tx, col, row, text};

use crate::app::{
    SettingsPane, State,
    keys::{Act, Place, SHORTCUTS, Shortcut},
};
use crate::theme::{
    Theme,
    tok::{radius, size, space},
};
use crate::ui::font;
use crate::ui::kit::controls::SettingRow;

fn title(t: &Theme, title: &str) -> El {
    text(title.to_owned())
        .font(font::HEAD_L)
        .color(t.fg)
        .role("heading")
        .mb(14.0)
}

fn line(t: &Theme, words: String) -> El {
    text(words).font(font::BODY_L).color(t.fg_2).wrap().w_full()
}

const LANGUAGES: &[&str] = &[
    "en", "de", "fr", "es", "it", "nl", "sv", "da", "no", "fi", "pl", "ja", "ko", "zh", "pt", "ru",
    "tr", "ar",
];

#[derive(Clone, Copy)]
pub(super) enum List {
    Quality,
    Audio,
    Subtitles,
    Font,
    Color,
    Edge,
    Output,
}

impl List {
    pub(super) fn options(self, s: &State) -> Vec<(String, String)> {
        match self {
            Self::Font | Self::Color | Self::Edge => {
                let options: &[(&str, &str)] = match self {
                    Self::Font => &[
                        ("sans-serif", tr("subtitle_style.sans")),
                        ("serif", tr("subtitle_style.serif")),
                        ("monospace", tr("subtitle_style.mono")),
                    ],
                    Self::Color => &[
                        ("white", tr("subtitle_style.white")),
                        ("yellow", tr("subtitle_style.yellow")),
                        ("cyan", tr("subtitle_style.cyan")),
                        ("green", tr("subtitle_style.green")),
                    ],
                    Self::Edge => &[
                        ("outline", tr("subtitle_style.outline")),
                        ("shadow", tr("subtitle_style.shadow")),
                        ("box", tr("subtitle_style.background")),
                        ("none", tr("common.none")),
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
                        tr("common.auto").into()
                    } else {
                        id.replace('-', " · ")
                    },
                )
            })
            .collect(),
            Self::Output => {
                let mut out = vec![(String::new(), tr("settings.system_default").into())];
                if let Some(devices) = &s.screens.settings.outputs {
                    out.extend_from_slice(devices);
                }
                out
            }
            Self::Audio | Self::Subtitles => {
                let mut out = vec![(String::new(), tr("settings.server_default").into())];
                if matches!(self, Self::Subtitles) {
                    out.push(("off".into(), tr("common.off").into()));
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

    pub(super) fn value(self, p: &mut Preferences) -> &mut String {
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

    /// The key of its menu, its name, and what the name leaves open.
    pub(super) fn words(self) -> (&'static str, &'static str, Option<&'static str>) {
        match self {
            Self::Quality => ("settings-quality", tr("common.video_quality"), None),
            Self::Audio => (
                "settings-audio-language",
                tr("settings.audio_language"),
                None,
            ),
            Self::Subtitles => (
                "settings-sub-language",
                tr("settings.subtitle_language"),
                None,
            ),
            Self::Font => (
                "settings-sub-font",
                tr("settings.font"),
                Some(tr("settings.font_help")),
            ),
            Self::Color => (
                "settings-sub-color",
                tr("settings.text_colour"),
                Some(tr("settings.text_colour_help")),
            ),
            Self::Edge => ("settings-sub-edge", tr("settings.text_contrast"), None),
            Self::Output => (
                "settings-output",
                tr("settings.output"),
                Some(tr("settings.output_help")),
            ),
        }
    }

    fn row(self, s: &State, t: &Theme, layers: &mut Vec<El>) -> El {
        let (key, label, hint) = self.words();
        let trigger = format!("{key}-trigger");
        let choices = self.options(s);
        let mut prefs = s.connection.playback.clone();
        let value = self.value(&mut prefs);
        let mut label_text = tr("common.unavailable").to_owned();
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
                .width(320.)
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
                .lg()
                .trailing(&icons::CHEVRON_DOWN)
                .build(t)
                .max_w(320.),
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
    hint: Option<&str>,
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
        return body.child(line(t, tr("settings.profiles_signed_out").into()));
    }
    for profile in s.catalog.profiles() {
        let id = profile.id.clone();
        let current = s.catalog.profile().is_some_and(|p| p.id == id);
        let mut entry = row()
            .w_full()
            .py(space::S4)
            .gap(space::S3)
            .items_center()
            .child(s.avatar(profile).build(t))
            .child(
                text(profile.name.clone())
                    .font(font::SETTING)
                    .color(t.fg)
                    .grow(1.)
                    .shrink(),
            );
        if current {
            entry = entry.child(
                text(tr("settings.current_profile"))
                    .font(font::BODY)
                    .color(t.accent_text),
            );
        } else {
            let mut action = Button::new(tr("settings.switch"));
            if profile.has_pin {
                action = action.icon(&icons::LOCK);
            }
            entry = entry.child(
                action
                    .build(t)
                    .key(format!("settings-profile-{id}"))
                    .on_press(move |s: &mut State| {
                        crate::ui::screens::signin::select(s, &id);
                    }),
            );
        }
        body = body.child(entry);
    }
    body
}

/// How far a skip goes, in seconds.
pub(super) const STEPS: [u8; 5] = [5, 10, 15, 30, 60];
pub(super) const SCALES: [f32; 5] = [0.75, 1., 1.25, 1.5, 2.];

fn skip_row(s: &State, t: &Theme, forward: bool) -> El {
    let (label, key, seconds) = if forward {
        (
            tr("shortcuts.skip_forward"),
            "settings-forward",
            s.connection.playback.skip_forward,
        )
    } else {
        (
            tr("shortcuts.skip_back"),
            "settings-back",
            s.connection.playback.skip_back,
        )
    };
    let selected = STEPS.iter().position(|v| *v == seconds).unwrap_or(1);
    SettingRow::new(label).label_width(None).end(true).build(
        t,
        Segmented::new(key, label, &["5s", "10s", "15s", "30s", "60s"], selected)
            .large()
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

/// What `act` answers to that cannot be changed.
fn always(act: Act) -> &'static [Chord] {
    match act {
        Act::PlayPause => const { &[Chord::new(ChordKey::Char(' '))] },
        Act::SkipBack => const { &[Chord::new(ChordKey::Left)] },
        Act::SkipForward => const { &[Chord::new(ChordKey::Right)] },
        Act::VolumeUp => const { &[Chord::new(ChordKey::Up)] },
        Act::VolumeDown => const { &[Chord::new(ChordKey::Down)] },
        Act::Fullscreen => kbd::FULLSCREEN_SHORTCUTS,
        _ => &[],
    }
}

/// The element key of the button that changes a shortcut.
fn shortcut_key(shortcut: &Shortcut) -> String {
    format!("shortcut-{}", shortcut.id)
}

/// A shortcut with the key it has. Press that for another one.
fn shortcut_row(s: &State, t: &Theme, shortcut: &'static Shortcut) -> El {
    let act = shortcut.act;
    let page = &s.screens.settings;
    let recording = page.recording == Some(act);
    let (label, button) = if !recording && let Some(keys) = s.connection.keys(act) {
        let target = row()
            .role("button")
            .focusable(true)
            .center()
            .h(size::CONTROL)
            .px(space::S2)
            .radius(radius::R2)
            .fill(t.surface_2)
            .hover_fill(t.surface_3)
            .press_fill(t.surface_3)
            .child(kbd::keycaps(t, keys, true).a11y_hidden());
        (keys.label(), focus_ring(target, t))
    } else {
        let label = if recording {
            tr("shortcuts.press")
        } else {
            tr("shortcuts.set")
        };
        (label.to_owned(), Button::new(label).build(t))
    };
    let button = button
        .key(shortcut_key(shortcut))
        .min_w(KEY)
        .label(trf!(
            "shortcuts.change",
            name = shortcut.name(),
            keys = label
        ))
        .on_press(move |s: &mut State| {
            let page = &mut s.screens.settings;
            page.recording = (page.recording != Some(act)).then_some(act);
            page.refused = false;
        })
        .on_focus_change(move |s: &mut State, on: bool, _: &mut Tx| {
            let page = &mut s.screens.settings;
            if !on && page.recording == Some(act) {
                page.recording = None;
            }
        });
    let beside = if recording {
        let (words, ink) = if page.refused {
            (tr("shortcuts.refused"), t.danger)
        } else {
            (tr("shortcuts.recording"), t.fg_2)
        };
        row().child(
            text(words)
                .font(font::BODY)
                .color(ink)
                .wrap()
                .align(Align::End)
                .role("status"),
        )
    } else {
        caps(t, always(act))
    };
    key_row(
        t,
        shortcut.name(),
        beside.shrink().min_w(0.).child(button.shrink_by(0.)),
    )
}

/// How wide a button with a key is at least, so that they stand in a column.
const KEY: f32 = 88.;

fn caps(t: &Theme, keys: &[Chord]) -> El {
    row()
        .gap(space::S2)
        .items_center()
        .children(keys.iter().map(|&keys| kbd::keycaps(t, keys, false)))
}

fn key_row(t: &Theme, name: &str, keys: El) -> El {
    SettingRow::new(name)
        .label_width(None)
        .end(true)
        .compact()
        .build(t, keys.gap(space::S3).items_center())
}

fn shortcuts(s: &State, t: &Theme, body: El) -> El {
    let rows = |of: &[Act]| -> Vec<El> {
        let rows = SHORTCUTS.iter().filter(|k| of.contains(&k.act));
        rows.map(|k| shortcut_row(s, t, k)).collect()
    };
    let watching: Vec<Act> = SHORTCUTS
        .iter()
        .filter(|k| k.place == Place::Watching)
        .map(|k| k.act)
        .collect();
    let restore = Button::new(tr("shortcuts.restore"))
        .build(t)
        .key("shortcuts-reset")
        .on_press(|s: &mut State| {
            s.screens.settings.recording = None;
            s.connection.shortcuts.clear();
            s.connection.save();
        });
    body.child(title(t, tr("shortcuts.watching")))
        .children(rows(&watching))
        .child(key_row(
            t,
            tr("shortcuts.tenth"),
            row()
                .child(kbd::keycaps(t, Chord::new(ChordKey::Char('0')), false))
                .child(text("–").font(font::STRONG).color(t.fg_2))
                .child(kbd::keycaps(t, Chord::new(ChordKey::Char('9')), false)),
        ))
        .child(title(t, tr("shortcuts.everywhere")).mt(space::S6))
        .children(rows(&[Act::Search, Act::PlayTitle]))
        .child(key_row(
            t,
            tr("shortcuts.open_item"),
            caps(t, &[Chord::new(ChordKey::Enter)]),
        ))
        .child(key_row(
            t,
            tr("shortcuts.close"),
            caps(t, kbd::BACK_SHORTCUTS),
        ))
        .child(title(t, tr("settings.tv")).mt(space::S6))
        .children(rows(&[Act::TvMode, Act::Sidebar, Act::Keyboard]))
        .child(row().mt(space::S6).child(restore))
}

pub(super) fn pane(s: &State, t: &Theme, pane: SettingsPane, layers: &mut Vec<El>) -> El {
    let body = col()
        .key(format!("settings-pane-{pane:?}").to_lowercase())
        .w_full();
    let prefs = &s.connection.playback;
    match pane {
        SettingsPane::Playback => body
            .child(List::Quality.row(s, t, layers))
            .child(skip_row(s, t, false))
            .child(skip_row(s, t, true))
            .child(toggle(
                t,
                "settings-autoplay",
                tr("settings.autoplay"),
                None,
                prefs.next_episode,
                |p| p.next_episode = !p.next_episode,
            ))
            .child(toggle(
                t,
                "settings-skip",
                tr("settings.skip_intros"),
                Some(tr("settings.skip_intros_help")),
                prefs.skip_intro,
                |p| p.skip_intro = !p.skip_intro,
            )),
        SettingsPane::Audio => body
            .child(List::Audio.row(s, t, layers))
            .child(List::Output.row(s, t, layers)),
        SettingsPane::Subtitles => {
            let selected = SCALES
                .iter()
                .position(|v| *v == prefs.subtitle_scale)
                .unwrap_or(1);
            body.child(List::Subtitles.row(s, t, layers))
                .child(
                    SettingRow::new(tr("settings.text_size"))
                        .help(tr("settings.text_size_help"))
                        .label_width(None)
                        .end(true)
                        .build(
                            t,
                            Segmented::new(
                                "settings-size",
                                tr("common.subtitle_size"),
                                &["75%", "100%", "125%", "150%", "200%"],
                                selected,
                            )
                            .tight(true)
                            .large()
                            .on_select(move |s, i, _| {
                                s.connection.playback.subtitle_scale = SCALES[i];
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
