//! Settings for this installation, plus the active account and server.

use rune::{Align, Cx, El, KeyEvent, Side, TextEdit, Tx, col, el, row, text};

use crate::app::{
    Route, SettingsPane, State,
    keys::{self, Act},
};
use crate::i18n::{later, tr};
use crate::theme::{
    Theme,
    tok::{size, space},
};
use crate::ui::icons;
use crate::ui::kit::Button;
use crate::ui::kit::controls::SideNav;
use crate::ui::kit::overlay::{Entry, Item, Menu, Open, menu};
use crate::ui::shell::{self, Chrome, Page};

mod appearance;
mod other;
mod overview;
mod television;
mod updates;

/// What the page keeps between frames.
#[derive(Default)]
pub struct Screen {
    /// The text of the accent's hex field.
    hex: TextEdit,
    theme_draft: appearance::ThemeDraft,
    editing_theme: bool,

    /// The shortcut waiting for its new key.
    recording: Option<Act>,
    /// It was given a key it cannot have.
    refused: bool,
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
const COLUMN_WIDTH: f32 = 1360.0;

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
    s.screens.settings.recording = None;
    s.screens.settings.editing_theme = false;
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
    if t.tv {
        return television::view(s, t, cx);
    }
    let width = shell::content_width(s, cx);
    let height = cx.window_height();
    let m = (width * 0.04)
        .round()
        .clamp(shell::margin(width), space::S8);
    let nav_w = (width * 0.22).round().clamp(224., 340.);
    let pane = pane_of(s);
    // Native chrome can leave less than the minimum window height for the fixed list.
    let folded = width < NAV_FOLDS_BELOW || height - cx.chrome_insets().top < 420.;

    let mut overlays: Vec<El> = Vec::new();
    let column_width = (width - 2. * m - if folded { 0. } else { nav_w }).min(COLUMN_WIDTH);
    let content = match pane {
        SettingsPane::Appearance => appearance::pane(s, t, column_width),
        SettingsPane::About => overview::about(s, t, column_width),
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
        .scroll_padding_sides([space::S4, 0., space::S4, 0.])
        .child(
            column(
                col()
                    .w_full()
                    .gap(space::S4)
                    .children((!folded).then(|| {
                        text(tr(NAV[index_of(pane)].1))
                            .font(crate::ui::font::PANE)
                            .color(t.fg)
                            .role("heading")
                    }))
                    .child(content),
            )
            .pt(if folded { space::S4 } else { space::S6 })
            .pb(space::S7),
        );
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
            .child(column(row().key("settings-navigation").child(trigger)))
            .child(scroll.w_full())
    } else {
        let entries = NAV.iter().map(|&(glyph, label)| (glyph, tr(label)));
        let entries: Vec<_> = entries.collect();
        let nav = col()
            .key("settings-navigation")
            .w(nav_w)
            .h_full()
            .fill(t.surface_1)
            .px(space::S4)
            .py(space::S5)
            .scroll(rune::ScrollSpec::default())
            .child(
                text(tr("common.settings"))
                    .font(crate::ui::font::HEAD_L)
                    .color(t.fg)
                    .pl(space::S3)
                    .mb(space::S4),
            )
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
                el().absolute(nav_w - 1., 0.)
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
pub fn on_key(s: &mut State, key: &KeyEvent) -> bool {
    if s.tv_mode() {
        return false;
    }
    if s.screens.settings.editing_theme && key.key == rune::Key::Escape {
        s.screens.settings.editing_theme = false;
        return true;
    }
    false
}

/// Takes the next key for the shortcut that waits for one, whatever the key does otherwise.
pub fn record(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(act) = s.screens.settings.recording else {
        return false;
    };
    if pane_of(s) != SettingsPane::Shortcuts || s.tv_mode() {
        s.screens.settings.recording = None;
        return false;
    }
    let chord = match &key.key {
        rune::Key::Escape => {
            s.screens.settings.recording = None;
            return true;
        }
        rune::Key::Backspace | rune::Key::Delete => None,
        rune::Key::Media(_) | rune::Key::Modifier { .. } => return false,
        _ => {
            let chord = keys::chord(key, tx).filter(|chord| !keys::refused(act, *chord));
            if chord.is_none() {
                s.screens.settings.refused = true;
                return true;
            }
            chord
        }
    };
    s.connection.bind(act, chord);
    s.connection.save();
    s.screens.settings.recording = None;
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
        s.jobs.run(
            || {
                crate::mpv::Mpv::new()
                    .map(|core| core.outputs())
                    .unwrap_or_default()
            },
            |s, outputs, _| s.screens.settings.outputs = Some(outputs),
        );
    }
    appearance::sync_hex(s) || changed
}

#[test]
fn all_settings_panes_fit_narrow_and_wide_windows() {
    use crate::ui;
    use rune::{Env, Runtime};
    for size in [crate::MIN_SIZE, (960., 540.), (1920., 1080.)] {
        let mut s = State::default();
        s.updates.enable_for_test();
        let mut rt = Runtime::new(s, ui::view, size, Env::default());
        for &face in ui::font::FILES {
            rt.add_font(face);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        for &pane in &PANES {
            rt.update(move |s, _| s.route = Route::Settings(pane));
            rt.frame(0.);
            rt.frame(0.3);
            let body = rt.presented("settings").unwrap().0;
            assert_eq!(body[2], size.0);
            for e in rt
                .elements()
                .into_iter()
                .filter(|e| e.focusable && !e.exiting && e.path.contains("settings-scroll-"))
            {
                let [x, _, w, _] = e.target;
                assert!(
                    x >= 0. && x + w <= size.0 + 1.,
                    "{pane:?} {size:?} {:?} {:?}",
                    e.key,
                    e.target
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{self, Session};
    use crate::ui;
    use rune::{Env, Key, Mods, Runtime};

    fn page() -> Runtime<State> {
        let s = State {
            session: Session::SignedIn,
            route: Route::Settings(SettingsPane::Shortcuts),
            ..State::default()
        };
        let mut rt = Runtime::new(s, ui::view, (1400., 2400.), Env::default());
        rt.configure(rune::runtime::api::RuntimeConfig {
            on_key_capture: Some(app::on_key_capture),
            ..Default::default()
        });
        rt.on_key = Some(app::on_key);
        rt.poll = Some(app::poll);
        for &face in ui::font::FILES {
            rt.add_font(face);
        }
        rt.set_font_families(ui::font::FAMILIES.0, ui::font::FAMILIES.1);
        settle(&mut rt);
        rt
    }

    fn settle(rt: &mut Runtime<State>) {
        for _ in 0..4 {
            rt.frame(0.1);
        }
    }

    /// Asks for a new key for the shortcut `id` and presses it.
    fn choose(rt: &mut Runtime<State>, id: &str, key: impl Into<KeyEvent>) {
        rt.click(&format!("shortcut-{id}"));
        settle(rt);
        assert!(rt.state.screens.settings.recording.is_some(), "{id}");
        rt.key(key.into());
        settle(rt);
    }

    fn keys(rt: &Runtime<State>, act: Act) -> String {
        let keys = rt.state.connection.keys(act);
        keys.map_or_else(String::new, |keys| keys.to_string())
    }

    fn wait_for_themes(rt: &mut Runtime<State>) {
        use std::time::{Duration, Instant};

        let start = Instant::now();
        while rt.state.theme_edits.busy() {
            assert!(start.elapsed() < Duration::from_secs(8));
            std::thread::sleep(Duration::from_millis(5));
            rt.frame(0.05);
        }
        settle(rt);
    }

    fn appearance_page(dir: &crate::config::tests::TempDir) -> Runtime<State> {
        let mut rt = page();
        rt.update(|s, _| {
            open_pane(s, SettingsPane::Appearance);
            s.saved_appearance = Some((dir.0.join("appearance.toml"), s.appearance.clone(), 0.));
            s.set_theme_files(crate::theme::file::load_dir(&dir.0.join("themes")));
        });
        settle(&mut rt);
        rt
    }

    fn swatch(rt: &Runtime<State>, name: &str, action: &str) -> String {
        let i = rt.state.themes.iter().position(|t| t.name == name).unwrap();
        format!("settings-swatch-{i}-{action}")
    }

    #[test]
    fn new_theme_saves_its_own_details_alongside_the_original() {
        use crate::theme::file;

        let dir = crate::config::tests::TempDir::new("new-theme");
        let folder = dir.0.join("themes");
        let original = file::parse("name = 'Dusk'\nauthor = 'Lou'").unwrap();
        file::install(&folder, &original).unwrap();
        let mut rt = appearance_page(&dir);
        rt.update(|s, _| assert!(s.use_theme("Dusk")));
        settle(&mut rt);
        rt.click("settings-theme-create");
        settle(&mut rt);
        rt.key(Key::Text("Dawn".into()).into());
        for (field, value) in [
            ("author", "Mira"),
            ("version", "1.0"),
            ("description", "Early light"),
        ] {
            rt.click(&format!("settings-theme-{field}-input"));
            rt.key(Key::Text(value.into()).into());
            settle(&mut rt);
        }
        rt.click("settings-theme-save");
        wait_for_themes(&mut rt);
        let active = &rt.state.active_choice().theme;
        assert_eq!(active.name, "Dawn");
        assert_eq!(file::load_dir(&folder).themes, [active.clone(), original]);
        let elements = rt.elements();
        for (name, details) in [
            ("Dawn", "By Mira · Version 1.0\nEarly light"),
            ("Dusk", "By Lou"),
        ] {
            let key = swatch(&rt, name, "info");
            let info = elements
                .iter()
                .find(|e| e.key.as_ref() == Some(&key))
                .unwrap();
            assert_eq!(info.help.as_deref(), Some(details));
            for line in details.lines() {
                assert!(!elements.iter().any(|e| e.text.as_deref() == Some(line)));
            }
        }
        assert!(rt.find("settings-swatch-0-info").is_none());
        let palettes = appearance::palettes(&rt.state);
        let selected = palettes.iter().find(|p| p.on).unwrap();
        assert_eq!(
            selected.detail.as_deref(),
            Some("By Mira · Version 1.0 · Early light")
        );
    }

    #[test]
    fn editing_a_preset_keeps_both_cards_and_only_changes_the_displayed_variant() {
        use crate::theme::{Mode, file};
        let dir = crate::config::tests::TempDir::new("edit-preset");
        let mut rt = appearance_page(&dir);
        rt.update(|s, _| {
            s.appearance.mode = Mode::Dark;
            assert!(s.use_theme("Catppuccin Mocha"));
        });
        settle(&mut rt);
        rt.click(&swatch(&rt, "Tokyo Night", "variant-0"));
        settle(&mut rt);
        let source = rt.state.active_choice().theme.clone();
        let other = rt.state.appearance.choice(false).clone();
        assert_eq!(source.name, "Catppuccin");
        assert_eq!(other.theme.name, "Tokyo Night");
        rt.click("settings-tint");
        settle(&mut rt);
        rt.key(Key::End.into());
        wait_for_themes(&mut rt);
        let copy = &rt.state.active_choice().theme;
        assert_eq!(copy.name, "Copy 1 of Catppuccin");
        assert_eq!(&copy.variants[..3], &source.variants[..3]);
        assert_eq!(rt.state.appearance.variant(true).name, "Mocha");
        assert_eq!(
            rt.state.appearance.variant(true).seeds.tint,
            crate::theme::TINT_MAX
        );
        assert_eq!(rt.state.appearance.choice(false), &other);
        assert!(rt.state.themes.contains(&source));
        assert_eq!(
            file::load_dir(&dir.0.join("themes")).themes,
            std::slice::from_ref(copy)
        );
        rt.click("settings-depth");
        wait_for_themes(&mut rt);
        let loaded = file::load_dir(&dir.0.join("themes"));
        assert_eq!(loaded.themes, [rt.state.active_choice().theme.clone()]);
        let path = dir.0.join("appearance.toml");
        file::save_appearance(&path, &rt.state.appearance).unwrap();
        rt.update(|s, _| {
            s.set_theme_files(loaded.clone());
            s.appearance = file::load_appearance(&path, &s.themes).unwrap();
        });
        settle(&mut rt);
        assert_eq!(rt.state.active_choice().card(), "Copy 1 of Catppuccin");
        assert_eq!(rt.state.appearance.variant(true).name, "Mocha");
        assert_eq!(rt.state.appearance.choice(false), &other);
        rt.click("settings-reset");
        settle(&mut rt);
        assert_eq!(rt.state.active_choice().theme, source);
        assert!(rt.state.themes.contains(&loaded.themes[0]));
    }

    #[test]
    fn a_generated_theme_keeps_its_file_and_the_copy_keeps_later_edits() {
        use crate::theme::file;

        let dir = crate::config::tests::TempDir::new("generated-theme");
        let folder = dir.0.join("themes");
        std::fs::create_dir(&folder).unwrap();
        let original = "# Generated\nname = 'Sky'\naccent = '#345'\n";
        let path = folder.join("sky.toml");
        std::fs::write(&path, original).unwrap();
        std::fs::write(folder.join("other.toml"), "name = 'COPY 1 of sky'").unwrap();
        let mut rt = appearance_page(&dir);
        rt.update(|s, _| {
            s.appearance.mode = crate::theme::Mode::Dark;
            assert!(s.use_theme("Sky"));
        });
        settle(&mut rt);
        rt.click("settings-tint");
        rt.frame(0.01);
        rt.key(Key::End.into());
        rt.frame(0.01);
        rt.key(Key::Home.into());
        rt.frame(0.01);
        rt.update(|s, _| {
            assert_eq!(s.active_choice().theme.name, "Copy 2 of Sky");
            assert_eq!(s.appearance.variant(true).seeds.tint, 0.);
            assert!(s.use_theme("Server"));
            open_pane(s, SettingsPane::Shortcuts);
        });
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Server");
        assert_eq!(std::fs::read_to_string(path).unwrap(), original);
        let loaded = file::load_dir(&folder);
        assert_eq!(loaded.themes.len(), 3);
        assert!(loaded.files["Copy 2 of Sky"].editable);
        let copy = loaded
            .themes
            .iter()
            .find(|t| t.name == "Copy 2 of Sky")
            .unwrap();
        assert_eq!(copy.variants[1].seeds.tint, 0.);
    }

    #[test]
    fn duplicate_and_rename_a_different_card_without_losing_metadata_or_variants() {
        use crate::theme::file;
        let dir = crate::config::tests::TempDir::new("copy-card");
        let folder = dir.0.join("themes");
        let original =
            file::parse("name = 'Dusk'\nauthor = 'Lou'\n[roles]\ndanger = '#f00'").unwrap();
        file::install(&folder, &original).unwrap();
        let mut rt = appearance_page(&dir);
        assert!(rt.find("settings-swatch-0-rename").is_none());
        rt.click(&swatch(&rt, "Dusk", "copy"));
        wait_for_themes(&mut rt);
        let mut copy = original.clone();
        copy.name = "Copy 1 of Dusk".into();
        assert_eq!(rt.state.active_choice().theme, copy);
        rt.click(&swatch(&rt, "Dusk", "copy"));
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Copy 2 of Dusk");
        rt.click(&swatch(&rt, "Copy 1 of Dusk", "rename"));
        settle(&mut rt);
        rt.key(Key::Text("Sundown".into()).into());
        settle(&mut rt);
        rt.click("settings-theme-save");
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Copy 2 of Dusk");
        copy.name = "Sundown".into();
        let loaded = file::load_dir(&folder);
        assert_eq!(loaded.themes.len(), 3);
        assert!(loaded.themes.contains(&copy));
        assert!(loaded.themes.contains(&original));

        rt.click("settings-swatch-0-copy");
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Copy 1 of Server");
        rt.click(&swatch(&rt, "Copy 1 of Server", "rename"));
        settle(&mut rt);
        rt.key(Key::Text("Follow".into()).into());
        rt.key(Key::Enter.into());
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Follow");
        rt.click("settings-tint");
        wait_for_themes(&mut rt);
        assert_eq!(rt.state.active_choice().theme.name, "Follow");
        assert_eq!(file::load_dir(&folder).themes.len(), 4);
    }

    #[test]
    fn update_controls_follow_the_installation() {
        use lumen_updater::Channel;

        let mut rt = page();
        rt.update(|s, _| open_pane(s, SettingsPane::About));
        settle(&mut rt);
        assert!(rt.find("settings-updates-check").is_none());
        rt.update(|s, _| s.updates.enable_for_test());
        settle(&mut rt);
        assert!(rt.find("settings-updates-check").is_some());
        assert!(rt.find("settings-updates-rc").is_none());
        rt.click("settings-updates-channel-1");
        settle(&mut rt);
        assert_eq!(rt.state.updates.channel(), Channel::Nightly);
        rt.click("settings-updates-channel-0");
        settle(&mut rt);
        assert_eq!(rt.state.updates.channel(), Channel::Stable);
    }

    #[test]
    fn every_shortcut_is_on_the_page_once() {
        let rt = page();
        let elements = rt.elements();
        for shortcut in &keys::SHORTCUTS {
            let key = format!("shortcut-{}", shortcut.id);
            let n = elements.iter().filter(|e| e.key.as_deref() == Some(&key));
            assert_eq!(n.count(), 1, "{key}");
        }
    }

    #[test]
    fn a_shortcut_takes_the_next_key_whatever_that_does() {
        let mut rt = page();
        let text = |c: &str| Key::Text(c.into());
        choose(&mut rt, "m", text("x"));
        assert_eq!(keys(&rt, Act::Mute), "x");
        choose(&mut rt, "volume_up", text("k"));
        assert_eq!(keys(&rt, Act::VolumeUp), "k");
        assert_eq!(keys(&rt, Act::PlayPause), "", "volume up had none to give");
        choose(
            &mut rt,
            "previous_episode",
            KeyEvent {
                key: text("Q"),
                mods: Mods::SHIFT,
            },
        );
        assert_eq!(keys(&rt, Act::PreviousEpisode), "shift+q");
        // It would turn TV mode on.
        choose(&mut rt, "slower", Key::Function(9));
        assert_eq!(keys(&rt, Act::Slower), "f9");
        assert_eq!(keys(&rt, Act::TvMode), "<");
        assert!(!rt.state.tv_mode());
        choose(&mut rt, "slower", Key::Backspace);
        assert_eq!(keys(&rt, Act::Slower), "");
        rt.click("shortcuts-reset");
        settle(&mut rt);
        assert!(rt.state.connection.shortcuts.is_empty());
    }

    #[test]
    fn a_reserved_key_leaves_the_shortcut_waiting() {
        let mut rt = page();
        for key in [Key::Enter, Key::Tab, Key::Down, Key::Text("5".into())] {
            choose(&mut rt, "m", key);
            let page = &rt.state.screens.settings;
            assert!(page.refused && page.recording == Some(Act::Mute));
            rt.key(Key::Escape.into());
            settle(&mut rt);
            assert_eq!(rt.state.screens.settings.recording, None);
            assert_eq!(keys(&rt, Act::Mute), "m");
        }
        // Leaving the button gives up.
        rt.click("shortcut-m");
        settle(&mut rt);
        rt.click("shortcut-k");
        settle(&mut rt);
        assert_eq!(
            rt.state.screens.settings.recording,
            Some(Act::PlayPause),
            "one at a time"
        );
    }

    #[test]
    fn search_opens_with_its_new_key() {
        let mut rt = page();
        let focused = |rt: &Runtime<State>| {
            let focused = rt.elements().into_iter().find(|e| e.focused);
            focused.and_then(|e| e.key).unwrap_or_default()
        };
        let before = KeyEvent {
            key: Key::Command('k'),
            mods: Mods {
                cmd: true,
                ctrl: !cfg!(target_os = "macos"),
                logo: cfg!(target_os = "macos"),
                ..Mods::NONE
            },
        };
        rt.key(before.clone());
        settle(&mut rt);
        assert_eq!(focused(&rt), "header-search-input");
        choose(&mut rt, "search", Key::Text("/".into()));
        rt.key(before);
        settle(&mut rt);
        assert_eq!(focused(&rt), "shortcut-search");
        rt.key(Key::Text("/".into()).into());
        settle(&mut rt);
        assert_eq!(focused(&rt), "header-search-input");
    }
}
