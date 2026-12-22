//! Settings for this installation, plus the active account and server.

use rune::{Align, Cx, El, KeyEvent, Side, TextEdit, Tx, col, el, row};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::{Route, SettingsPane, State};
use crate::i18n::{later, tr};
use crate::theme::{Theme, tok::size};
use crate::ui::icons;
use crate::ui::kit::Button;
use crate::ui::kit::controls::SideNav;
use crate::ui::kit::overlay::{Entry, Item, Menu, Open, menu};
use crate::ui::shell::{self, Chrome, Page};

mod appearance;
mod other;
mod overview;

#[cfg(test)]
mod tests;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen {
    /// The text of the accent's hex field.
    hex: TextEdit,
    theme_name: TextEdit,
    creating: bool,
    saving: bool,

    binding: Option<&'static str>,
    outputs: Option<Vec<(String, String)>>,
    /// Why the text in the hex field is not a colour, while it is not.
    hex_error: Option<String>,
    /// The accent colour picker is open.
    picker: bool,
}

/// Every pane, in the order of the side navigation.
const PANES: [SettingsPane; 8] = [
    SettingsPane::Appearance,
    SettingsPane::Playback,
    SettingsPane::Subtitles,
    SettingsPane::Audio,
    SettingsPane::Profiles,
    SettingsPane::Server,
    SettingsPane::Shortcuts,
    SettingsPane::About,
];

const NAV: &[(&rune::Icon, &str)] = &[
    (&icons::PALETTE, later("common.appearance")),
    (&icons::PLAY_LINE, later("common.playback")),
    (&icons::SUBTITLES, later("common.subtitles")),
    (&icons::AUDIO, later("common.audio")),
    (&icons::USERS, later("settings.profiles")),
    (&icons::SERVER, later("common.server")),
    (&icons::GRID, later("settings.shortcuts")),
    (&icons::INFO, later("settings.about")),
];

/// The menu that stands in for the side navigation in a narrow window.
const PANE_MENU: &str = "settings-panes";
const PANE_TRIGGER: &str = "settings-pane-trigger";

/// Below this window width the side navigation folds into a menu above the pane.
const NAV_FOLDS_BELOW: f32 = size::COMPACT_BELOW;
/// Maximum width of the shared settings column.
const COLUMN_WIDTH: f32 = 698.0;

fn pane_of(s: &State) -> SettingsPane {
    match s.route {
        Route::Settings(pane) => pane,
        _ => SettingsPane::Appearance,
    }
}

fn index_of(pane: SettingsPane) -> usize {
    PANES.iter().position(|p| *p == pane).unwrap_or(0)
}

/// Opens another pane in place. Moving between panes is one visit to Settings, so it leaves
/// the history alone.
fn open_pane(s: &mut State, pane: SettingsPane) {
    s.menus.close();
    s.screens.settings.picker = false;
    s.screens.settings.binding = None;
    s.screens.settings.creating = false;
    s.route = Route::Settings(pane);
    s.screens.settings.outputs = None;
}

fn menus(s: &mut State) -> &mut Open {
    &mut s.menus
}

fn pane_entries(current: SettingsPane) -> Vec<Entry> {
    PANES
        .iter()
        .zip(NAV)
        .enumerate()
        .map(|(i, (pane, (glyph, label)))| {
            Item::new(i.to_string(), tr(label))
                .icon(glyph)
                .checked(*pane == current)
                .into()
        })
        .collect()
}

pub fn view(s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let m = shell::margin(width);
    let pane = pane_of(s);
    // Native chrome can leave less than the minimum window height for the fixed list.
    let folded = width < NAV_FOLDS_BELOW || height - cx.chrome_insets().top < crate::MIN_SIZE.1;

    let mut overlays: Vec<El> = Vec::new();
    let content = match pane {
        SettingsPane::Appearance => appearance::pane(s, t, width),
        SettingsPane::About => overview::about(
            s,
            t,
            (width - 2. * m - if folded { 0. } else { 200. }).min(COLUMN_WIDTH),
        ),
        SettingsPane::Server => overview::server(s, t),
        other => other::pane(s, t, other, &mut overlays),
    };

    let column = |child| {
        col()
            .w_full()
            .px(m)
            .items_center()
            .child(col().w_full().max_w(COLUMN_WIDTH).child(child))
    };
    let scroll = col()
        .key(format!("settings-scroll-{pane:?}"))
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .scroll(rune::ScrollSpec::default())
        .child(column(content).pt(20.).pb(32.));
    let body = if folded {
        let entries = pane_entries(pane);
        overlays.extend(
            Menu::new(PANE_MENU, PANE_TRIGGER, &entries)
                .label(tr("common.settings"))
                .width(220.0)
                .place(Side::Bottom, Align::Start)
                .build(
                    t,
                    &s.menus,
                    menus,
                    |s: &mut State, id: &str, _tx: &mut Tx| {
                        if let Some(pane) = id.parse::<usize>().ok().and_then(|i| PANES.get(i)) {
                            open_pane(s, *pane);
                        }
                    },
                ),
        );
        let label = tr(NAV[index_of(pane)].1);
        let trigger = menu::trigger(
            Button::new(label)
                .icon(NAV[index_of(pane)].0)
                .trailing(if s.menus.is(PANE_MENU) {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                })
                .build(t),
            PANE_MENU,
            s.menus.is(PANE_MENU),
        )
        .key(PANE_TRIGGER)
        .on_press(move |s: &mut State| s.menus.toggle(PANE_MENU, &pane_entries(pane)));
        col()
            .key("settings")
            .w_full()
            .pt(16.0)
            .min_h(0.)
            .child(column(row().child(trigger)))
            .child(scroll.w_full())
    } else {
        let entries = NAV.iter().map(|&(glyph, label)| (glyph, tr(label)));
        let entries: Vec<_> = entries.collect();
        let nav = col()
            .w(200.0)
            .h_full()
            .pt(20.0)
            .pl(m - 12.0)
            .pr(12.0)
            .child(
                SideNav::new("settings-nav", &entries, index_of(pane))
                    .on_select(|s: &mut State, i: usize, _tx: &mut Tx| {
                        if let Some(pane) = PANES.get(i) {
                            open_pane(s, *pane);
                        }
                    })
                    .build(t),
            )
            .child(
                el().absolute(199.0, 0.0)
                    .w(1.0)
                    .h_full()
                    .fill(t.line)
                    .a11y_hidden(),
            );
        row()
            .key("settings")
            .w_full()
            .min_h(0.)
            .child(nav)
            .child(scroll.shrink().h_full())
    };

    if pane == SettingsPane::Appearance
        && let Some(picker) = appearance::picker(s, t)
    {
        overlays.push(picker);
    }

    shell::page(
        s,
        t,
        cx,
        Page::new(body)
            .own_scroll()
            .chrome(Chrome::Solid)
            .overlays(overlays),
    )
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(s: &mut State, key: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.screens.settings.creating && key.key == rune::Key::Escape {
        s.screens.settings.creating = false;
        return true;
    }
    let Some(default) = s.screens.settings.binding else {
        return false;
    };
    if pane_of(s) != SettingsPane::Shortcuts {
        return false;
    }
    match &key.key {
        rune::Key::Escape => (),
        rune::Key::Text(letter)
            if !key.mods.ctrl
                && !key.mods.alt
                && !key.mods.cmd
                && !key.mods.logo
                && !key.mods.shift
                && letter.len() == 1
                && letter.as_bytes()[0].is_ascii_alphabetic() =>
        {
            s.connection.bind(default, letter.to_ascii_lowercase());
        }
        _ => return false,
    }
    s.screens.settings.binding = None;
    true
}

/// The page's turn between frames. Keeps the hex field in step with the accent while the
/// user is not typing in it, as when a theme file changes the theme in use. True when it
/// changed something.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if pane_of(s) == SettingsPane::Server
        && s.catalog
            .profile()
            .is_some_and(|p| p.is_primary && !p.is_child)
        && let Some(client) = s.client.clone()
    {
        if !s.online.refreshing_dashboard {
            if now >= s.online.next_activity {
                s.online.next_activity = now + 30.;
                s.online.refreshing_dashboard = true;
                changed = true;
                s.jobs.run(
                    move || client.dashboard(),
                    |s, result, tx| {
                        s.online.refreshing_dashboard = false;
                        match result {
                            Ok(data) => s.online.dashboard = data,
                            Err(error) => {
                                s.online.dashboard = Default::default();
                                crate::app::online::error(s, error, tx);
                            }
                        }
                    },
                );
            }
            tx.wake_at(s.online.next_activity);
        }
    } else {
        s.online.next_activity = 0.;
    }
    if pane_of(s) == SettingsPane::Audio && s.screens.settings.outputs.is_none() {
        s.screens.settings.outputs = Some(Vec::new());
        if !s.is_demo() {
            s.jobs.run(
                || {
                    crate::mpv::Mpv::new()
                        .map(|core| core.outputs())
                        .unwrap_or_default()
                },
                |s, outputs, _| s.screens.settings.outputs = Some(outputs),
            );
        }
    }
    appearance::sync_hex(s) || changed
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("settings", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
        appearance::sync_hex(s);
    }),
    ("settings-create", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
        s.use_theme("Catppuccin Mocha");
        s.screens.settings.creating = true;
        s.screens.settings.theme_name = TextEdit::new("Twilight");
        appearance::sync_hex(s);
    }),
    ("settings-custom", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
        s.use_theme("Kornblume");
        appearance::edit_seeds(s, |seeds| {
            seeds.hue = crate::theme::NeutralHue::Degrees(200.0);
            seeds.tint = 0.02;
            seeds.depth = 0.08;
        });
    }),
    ("settings-light", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
        s.appearance.mode = crate::theme::Mode::Light;
        appearance::sync_hex(s);
    }),
    ("settings-files", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
        let file = |name: &str, accent: &str, hue: f32| {
            crate::theme::ThemeDef::new(
                name,
                crate::theme::Seeds {
                    accent: crate::theme::Accent::Fixed(
                        rune::hex(accent).unwrap_or(rune::Color::WHITE),
                    ),
                    hue: crate::theme::NeutralHue::Degrees(hue),
                    tint: 0.014,
                    depth: 0.14,
                },
            )
        };
        s.set_theme_files(crate::theme::file::Loaded {
            themes: vec![
                file("Lagune", "#2dd4bf", 190.0),
                file("Rost", "#f97316", 40.0),
            ],
            problems: vec![crate::theme::file::Problem {
                path: "/home/lena/.config/lumen/themes/mitternacht.toml".into(),
                message: "Line 3 is not valid TOML: expected `=`. Check the quotes, the equals \
                          sign and the brackets."
                    .into(),
            }],
        });
        s.use_theme("Lagune");
        appearance::sync_hex(s);
    }),
    ("settings-about", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::About);
    }),
    ("settings-about-error", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::About);
        s.engine =
            Err("libmpv.so.2: cannot open shared object file: No such file or directory".into());
    }),
    ("settings-playback", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Playback);
    }),
    ("settings-profiles", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Profiles);
    }),
    ("settings-server", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Server);
        s.online.dashboard = overview::sample_dashboard();
    }),
    ("settings-shortcuts", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Shortcuts);
    }),
    ("settings-audio", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Audio);
    }),
    ("settings-subtitles", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Subtitles);
    }),
    ("settings-signed-out", |s| {
        *s = State::demo();
        s.leave_server();
        s.go(Route::Settings(SettingsPane::Appearance));
        appearance::sync_hex(s);
    }),
];
