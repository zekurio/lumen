//! Settings for this installation, plus the active account and server.

use rune::{Align, Cx, El, KeyEvent, Side, TextEdit, Tx, col, el, row};

#[cfg(any(debug_assertions, test))]
use crate::app::Scene;
use crate::app::{Route, SettingsPane, State};
use crate::theme::{Theme, tok::size};
use crate::ui::icons;
use crate::ui::kit::Button;
use crate::ui::kit::controls::SideNav;
use crate::ui::kit::overlay::{Entry, Item, Menu, Open, menu};
use crate::ui::shell::{self, Chrome, Page};

mod appearance;
mod other;
mod preview;
#[cfg(test)]
mod tests;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen {
    /// The text of the accent's hex field.
    hex: TextEdit,
    outputs: Option<Vec<(String, String)>>,
    /// Why the text in the hex field is not a colour, while it is not.
    hex_error: Option<String>,
    /// The accent colour picker is open.
    picker: bool,
    /// The theme the user's own theme started from. Reset returns to it.
    base: Option<String>,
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
    (&icons::PALETTE, "Appearance"),
    (&icons::PLAY_LINE, "Playback"),
    (&icons::SUBTITLES, "Subtitles"),
    (&icons::AUDIO, "Audio"),
    (&icons::USERS, "Profiles"),
    (&icons::SERVER, "Server"),
    (&icons::GRID, "Shortcuts"),
    (&icons::INFO, "About"),
];

/// The menu that stands in for the side navigation in a narrow window.
const PANE_MENU: &str = "settings-panes";
const PANE_TRIGGER: &str = "settings-pane-trigger";

/// Below this window width the side navigation folds into a menu above the pane.
const NAV_FOLDS_BELOW: f32 = size::COMPACT_BELOW;
/// Below this window width the preview moves under the controls.
pub(super) const PREVIEW_SIDE_FROM: f32 = 1040.0;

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
            Item::new(i.to_string(), *label)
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
    let folded = width < NAV_FOLDS_BELOW;
    let side_preview = !folded && width >= PREVIEW_SIDE_FROM;

    let mut overlays: Vec<El> = Vec::new();
    let content = match pane {
        SettingsPane::Appearance => appearance::pane(s, t, width, side_preview),
        SettingsPane::About => other::about(s, t),
        other => other::pane(s, t, other, &mut overlays),
    };

    let body = if folded {
        let entries = pane_entries(pane);
        overlays.extend(
            Menu::new(PANE_MENU, PANE_TRIGGER, &entries)
                .label("Settings")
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
        let label = NAV[index_of(pane)].1;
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
            .px(m)
            .pt(16.0)
            .pb(32.0)
            .child(row().child(trigger))
            .child(col().w_full().pt(20.0).child(content))
    } else {
        let nav = col()
            .w(200.0)
            .pt(20.0)
            .pb(20.0)
            .pl(m - 12.0)
            .pr(12.0)
            .child(
                SideNav::new("settings-nav", NAV, index_of(pane))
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
        let main = col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .pt(20.0)
            .pl(32.0)
            .pr(if side_preview { 0.0 } else { m })
            .pb(32.0)
            .child(col().w_full().max_w(688.0).child(content));
        let mut page = row()
            .key("settings")
            .w_full()
            .min_h((height - size::HEADER).max(0.0))
            .child(nav)
            .child(main);
        if side_preview && pane == SettingsPane::Appearance {
            page = page.child(preview::column(s, t));
        }
        page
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
        Page::new(body).chrome(Chrome::Solid).overlays(overlays),
    )
}

/// Keys no focused control took while this page is open. True when the key was used.
pub fn on_key(_s: &mut State, _key: &KeyEvent, _tx: &mut Tx) -> bool {
    false
}

/// The page's turn between frames. Keeps the hex field in step with the accent while the
/// user is not typing in it, as when a theme file changes the theme in use. True when it
/// changed something.
pub fn poll(s: &mut State, _now: f64, _tx: &mut Tx) -> bool {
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
    appearance::sync_hex(s)
}

/// Named states for headless renders.
#[cfg(any(debug_assertions, test))]
pub const SCENES: &[Scene] = &[
    ("settings", |s| {
        *s = State::demo();
        s.route = Route::Settings(SettingsPane::Appearance);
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
            let mut def = crate::theme::ThemeDef::new(
                name,
                crate::theme::Seeds {
                    accent: crate::theme::Accent::Fixed(
                        rune::hex(accent).unwrap_or(rune::Color::WHITE),
                    ),
                    hue: crate::theme::NeutralHue::Degrees(hue),
                    tint: 0.014,
                    depth: 0.14,
                },
            );
            def.pins = Vec::new();
            def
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
