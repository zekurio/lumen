//! The Appearance pane: the mode, the themes, the four seeds of the theme in use, two switches
//! and the theme files.

use rune::{Color, El, TextEdit, Tx, col, el, icon, row, text};

use crate::app::State;
use crate::theme::file as themefile;
use crate::theme::{
    self, Accent, DEPTH_MAX, Lch, Mode, NeutralHue, Seeds, TINT_MAX, Theme, ThemeDef,
    tok::{radius, space},
};
use crate::ui::font;
use crate::ui::icons;
use crate::ui::kit::Button;
use crate::ui::kit::controls::{
    Segmented, SettingRow, Slider, Switch, TextField, ThemeSwatch, Track, Well, ui, value,
};
use crate::ui::kit::overlay::{Toast, popover};

use super::preview;

/// What the theme in use is called once the user changes a seed of a named theme.
pub(super) const CUSTOM: &str = crate::theme::OWN_THEME;

const PICKER: &str = "settings-picker";
const WELL: &str = "settings-accent-well";

// --- State changes -------------------------------------------------------------------------

fn server_accent(s: &State) -> Option<Color> {
    s.server.as_ref().and_then(|server| server.accent)
}

/// The listed theme the theme in use is, unchanged, if it is one.
fn listed(s: &State) -> Option<usize> {
    s.themes.iter().position(|def| *def == s.appearance.theme)
}

/// The theme a reset returns to: the one the user's theme started from, else a listed theme
/// of the same name, else "Server".
fn reset_target(s: &State) -> String {
    let current = &s.appearance.theme.name;
    s.screens
        .settings
        .base
        .clone()
        .filter(|name| s.themes.iter().any(|def| def.name == *name))
        .or_else(|| {
            s.themes
                .iter()
                .find(|def| def.name.eq_ignore_ascii_case(current))
                .map(|def| def.name.clone())
        })
        .unwrap_or_else(|| "Server".to_owned())
}

/// `#RRGGBB` for the field.
fn hex_of(color: Color) -> String {
    color.hex()[..7].to_uppercase()
}

/// The hex the field should show for the accent in use.
fn accent_hex(s: &State) -> String {
    hex_of(theme::accent_of(
        &s.appearance.theme.seeds,
        server_accent(s),
    ))
}

/// Puts the accent in use into the hex field, unless the user is typing there. True when the
/// field changed.
pub(super) fn sync_hex(s: &mut State) -> bool {
    let want = accent_hex(s);
    let screen = &mut s.screens.settings;
    if screen.hex.focused || (screen.hex.text == want && screen.hex_error.is_none()) {
        return false;
    }
    screen.hex = TextEdit::new(want);
    screen.hex_error = None;
    true
}

/// Changes the seeds of the theme in use. A named theme becomes the user's own, and a change
/// that lands back on the seeds of the theme it started from returns to that theme.
pub(super) fn edit_seeds(s: &mut State, f: impl FnOnce(&mut Seeds)) {
    let mut seeds = s.appearance.theme.seeds;
    f(&mut seeds);
    if seeds == s.appearance.theme.seeds {
        return;
    }
    if listed(s).is_some() {
        s.screens.settings.base = Some(s.appearance.theme.name.clone());
    }
    let mut def = s.appearance.theme.clone();
    def.seeds = seeds;
    let base = reset_target(s);
    let back = s
        .themes
        .iter()
        .find(|preset| preset.name == base && preset.seeds == seeds && preset.pins == def.pins);
    match back {
        Some(preset) => s.appearance.theme = preset.clone(),
        None => {
            def.name = CUSTOM.to_owned();
            s.appearance.theme = def;
        }
    }
    sync_hex(s);
}

fn pick_theme(s: &mut State, name: &str) {
    if s.use_theme(name) {
        s.screens.settings.base = None;
        s.screens.settings.hex.focused = false;
        sync_hex(s);
    }
}

fn reset(s: &mut State) {
    let name = reset_target(s);
    let mode = s.appearance.mode;
    pick_theme(s, &name);
    // A reset changes the colours, not dark or light.
    if s.appearance.theme.scheme.is_none() {
        s.appearance.mode = mode;
    }
}

/// `#rgb` or `#rrggbb`, with or without the hash, as a colour.
pub(super) fn parse_hex(input: &str) -> Option<Color> {
    let digits = input.trim().trim_start_matches('#');
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    rune::hex(&format!("#{full}"))
}

const HEX_HELP: &str = "Type a colour as # and six hex digits, such as #EF4444.";

fn hex_access(s: &mut State) -> &mut TextEdit {
    &mut s.screens.settings.hex
}

/// Applies the hex field while the user types: six digits take effect at once. Three take
/// effect on Return, so deleting a value does not flash the colours it passes through.
fn hex_changed(s: &mut State, _tx: &mut Tx) {
    let text = s.screens.settings.hex.text.clone();
    let whole = text.trim().trim_start_matches('#').len() == 6;
    match parse_hex(&text).filter(|_| whole) {
        Some(color) => {
            s.screens.settings.hex_error = None;
            set_accent(s, color);
        }
        None => {
            let digits = text.trim().trim_start_matches('#');
            let wrong = digits.len() > 6 || !digits.chars().all(|c| c.is_ascii_hexdigit());
            s.screens.settings.hex_error = wrong.then(|| HEX_HELP.to_owned());
        }
    }
}

fn hex_submitted(s: &mut State, _tx: &mut Tx) {
    let text = s.screens.settings.hex.text.clone();
    match parse_hex(&text) {
        Some(color) => {
            s.screens.settings.hex_error = None;
            set_accent(s, color);
        }
        None => s.screens.settings.hex_error = Some(HEX_HELP.to_owned()),
    }
}

fn set_accent(s: &mut State, color: Color) {
    let focused = s.screens.settings.hex.focused;
    // The field keeps what the user typed while they type.
    s.screens.settings.hex.focused = true;
    edit_seeds(s, |seeds| seeds.accent = Accent::Fixed(color));
    s.screens.settings.hex.focused = focused;
}

fn copy_theme(s: &mut State, tx: &mut Tx) {
    tx.copy(themefile::to_toml(&s.appearance.theme));
    s.toasts.push(
        Toast::ok(format!(
            "Copied the code of {}. Paste it into a .toml file in the themes folder.",
            s.appearance.theme.name
        )),
        tx,
    );
}

#[cfg(target_os = "windows")]
const MISSING_CONFIG_TOAST: &str =
    "Lumen could not find your config folder. Set APPDATA and try again.";
#[cfg(target_os = "macos")]
const MISSING_CONFIG_TOAST: &str =
    "Lumen could not find your Application Support folder. Set HOME and try again.";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_TOAST: &str =
    "Lumen could not find your config folder. Set HOME and try again.";

#[cfg(target_os = "windows")]
const MISSING_CONFIG_HELP: &str = "Lumen could not find your config folder, so it cannot read \
                                   theme files. Set APPDATA and start Lumen again.";
#[cfg(target_os = "macos")]
const MISSING_CONFIG_HELP: &str = "Lumen could not find your Application Support folder, so it cannot read theme files. Set HOME and start Lumen again.";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_HELP: &str = "Lumen could not find your config folder, so it cannot read \
                                   theme files. Set HOME and start Lumen again.";

fn open_folder(s: &mut State, tx: &mut Tx) {
    let Some(dir) = themefile::themes_dir() else {
        s.toasts.push(Toast::error(MISSING_CONFIG_TOAST), tx);
        return;
    };
    if let Err(error) = themefile::write_example(&dir) {
        s.toasts.push(
            Toast::error(format!(
                "Lumen could not create {}: {error}.",
                dir.display()
            )),
            tx,
        );
        return;
    }
    if let Err(error) = tx.open_path(&dir) {
        s.toasts.push(
            Toast::error(format!("Lumen could not open {}: {error}.", dir.display())),
            tx,
        );
    }
}

// --- Words ---------------------------------------------------------------------------------

fn tint_text(tint: f32) -> &'static str {
    match tint / TINT_MAX {
        v if v <= 0.0 => "None",
        v if v < 0.4 => "Subtle",
        v if v < 0.75 => "Tinted",
        _ => "Strong",
    }
}

fn hue_text(hue: f32) -> String {
    format!("{:.0}°", hue.rem_euclid(360.0))
}

fn depth_text(depth: f32) -> String {
    format!("{depth:.2}")
}

/// Windows uses `%APPDATA%` or `%USERPROFILE%`. Unix uses `~/...` for a folder under the home folder (such as `~/.config/lumen/themes` on Linux or
/// `~/Library/Application Support/dev.zekurio.Lumen/themes` on macOS).
fn display_dir(dir: &std::path::Path) -> String {
    #[cfg(target_os = "windows")]
    {
        let raw = dir.to_string_lossy();
        let appdata = std::env::var("APPDATA").ok();
        let userprofile = std::env::var("USERPROFILE").ok();
        display_dir_windows(&raw, appdata.as_deref(), userprofile.as_deref())
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from)
            && let Ok(rest) = dir.strip_prefix(&home)
        {
            return format!("~/{}", rest.display());
        }
        dir.display().to_string()
    }
}

#[cfg(any(target_os = "windows", test))]
fn strip_windows_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let prefix = prefix.trim_end_matches(['\\', '/']);
    if prefix.is_empty() || path.len() < prefix.len() || !path.is_char_boundary(prefix.len()) {
        return None;
    }
    let (head, tail) = path.split_at(prefix.len());
    fn norm(s: &str) -> impl Iterator<Item = char> + '_ {
        s.chars().map(|c| {
            if c == '/' {
                '\\'
            } else {
                c.to_ascii_lowercase()
            }
        })
    }
    if !norm(head).eq(norm(prefix)) {
        return None;
    }
    if tail.is_empty() {
        Some("")
    } else {
        tail.strip_prefix(['\\', '/'])
    }
}

#[cfg(any(target_os = "windows", test))]
fn display_dir_windows(dir: &str, appdata: Option<&str>, userprofile: Option<&str>) -> String {
    for (label, base) in [("%APPDATA%", appdata), ("%USERPROFILE%", userprofile)] {
        if let Some(base) = base
            && let Some(rest) = strip_windows_prefix(dir, base)
        {
            return if rest.is_empty() {
                label.to_owned()
            } else {
                format!("{label}\\{}", rest.replace('/', "\\"))
            };
        }
    }
    dir.to_owned()
}

// --- View ----------------------------------------------------------------------------------

fn heading(t: &Theme, title: &str) -> El {
    text(title.to_owned())
        .font(font::HEAD_S)
        .color(t.fg)
        .role("heading")
}

/// A group of rows with a hairline above it, as `.sc-sec + .sc-sec` draws.
fn section(t: &Theme, first: bool, body: El) -> El {
    let mut sec = col().w_full().child(body);
    if !first {
        sec = sec.mt(14.0).pt(14.0).child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(1.0)
                .fill(t.line)
                .a11y_hidden(),
        );
    }
    sec
}

/// The width of the label column for the room the pane has.
fn label_width(width: f32, side_preview: bool) -> f32 {
    let room = if width < super::NAV_FOLDS_BELOW {
        width - 2.0 * crate::ui::shell::margin(width)
    } else if side_preview {
        (width - 200.0 - 32.0 - 296.0 - 48.0).min(688.0)
    } else {
        width - 200.0 - 32.0 - crate::ui::shell::margin(width)
    };
    if room < 560.0 { 168.0 } else { 248.0 }
}

pub(super) fn pane(s: &State, t: &Theme, width: f32, side_preview: bool) -> El {
    let lw = label_width(width, side_preview);
    let mut body = col()
        .key("settings-appearance")
        .w_full()
        .child(section(t, true, themes(s, t)))
        .child(section(t, false, colours(s, t, lw)))
        .child(section(t, false, switches(s, t)))
        .child(section(t, false, files(s, t)));
    if !side_preview {
        body = body.child(section(
            t,
            false,
            col()
                .w_full()
                .child(heading(t, "Preview"))
                .child(preview::card(s, t, (width - 64.0).clamp(240.0, 400.0)).mt(space::S3)),
        ));
    }
    body
}

fn themes(s: &State, t: &Theme) -> El {
    let mode = match s.appearance.mode {
        Mode::System => 0,
        Mode::Dark => 1,
        Mode::Light => 2,
    };
    let head = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(space::S3)
        .mb(space::S3)
        .child(heading(t, "Theme"))
        .child(
            Segmented::new(
                "settings-mode",
                "Dark or light",
                &["System", "Dark", "Light"],
                mode,
            )
            .on_select(|s: &mut State, i: usize, _tx: &mut Tx| {
                s.appearance.mode = match i {
                    1 => Mode::Dark,
                    2 => Mode::Light,
                    _ => Mode::System,
                };
            })
            .build(t),
        );

    let server = server_accent(s);
    let resolve = |def: &ThemeDef| {
        let dark = match def.scheme {
            Some(theme::Scheme::Dark) => true,
            Some(theme::Scheme::Light) => false,
            None => t.dark,
        };
        theme::resolve(def, dark, server)
    };
    let active = listed(s);
    let mut swatches = row()
        .key("settings-swatches")
        .w_full()
        .flex_wrap()
        .gaps(space::S4, space::S3)
        .role("radiogroup")
        .label("Theme")
        .focus_group();
    for (i, def) in s.themes.iter().enumerate() {
        let preview = resolve(def);
        let name = def.name.clone();
        swatches = swatches.child(
            ThemeSwatch::new(&def.name, &preview)
                .on(active == Some(i))
                .build(t)
                .key(format!("settings-swatch-{i}"))
                .on_press(move |s: &mut State| pick_theme(s, &name)),
        );
    }
    if active.is_none() {
        let preview = resolve(&s.appearance.theme);
        swatches = swatches.child(
            ThemeSwatch::new(&s.appearance.theme.name, &preview)
                .on(true)
                .build(t)
                .key("settings-swatch-custom"),
        );
    }
    col().w_full().child(head).child(swatches)
}

/// A slider and its value, filling the control column.
fn slider_ctl(slider: El, val: El) -> El {
    row()
        .grow(1.0)
        .shrink()
        .gap(12.0)
        .items_center()
        .child(row().grow(1.0).shrink().min_w(0.0).child(slider))
        .child(val)
}

fn colours(s: &State, t: &Theme, lw: f32) -> El {
    let seeds = s.appearance.theme.seeds;
    let server = server_accent(s);
    let accent = theme::accent_of(&seeds, server);
    let hue = theme::hue_of(&seeds, server);
    let screen = &s.screens.settings;

    let mut head = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(space::S3)
        .mb(space::S3)
        .child(heading(t, "Your colours"));
    if listed(s).is_none() {
        let target = reset_target(s);
        head = head.child(
            Button::new(&format!("Reset to {target}"))
                .quiet()
                .sm()
                .icon(&icons::REFRESH)
                .build(t)
                .key("settings-reset")
                .on_press(|s: &mut State| reset(s)),
        );
    }

    let (source, accent_help) = match (seeds.accent, &s.server) {
        (Accent::Fixed(_), _) if listed(s).is_some() => (
            format!("From {}", s.appearance.theme.name),
            "Set by this theme. Pick a colour to change it.",
        ),
        (Accent::Fixed(_), _) => ("Your own".to_owned(), "A colour you picked."),
        (Accent::Server, Some(server)) if server.accent.is_some() => (
            format!("From {}", server.name),
            "Taken from your server. Pick a colour to override it.",
        ),
        (Accent::Server, Some(_)) => (
            "Wheat".to_owned(),
            "Your server names no colour, so Lumen uses wheat. Pick one to override it.",
        ),
        (Accent::Server, None) => (
            "Wheat".to_owned(),
            "Wheat until you connect a server. Pick a colour to override it.",
        ),
    };
    let well_label = format!("Accent, {}. Pick a colour", hex_of(accent));
    let well = Well::new(accent, &well_label)
        .build(t)
        .key(WELL)
        .has_popup(rune::HasPopup::Dialog)
        .expanded(screen.picker)
        .on_press(|s: &mut State| {
            let picker = &mut s.screens.settings.picker;
            *picker = !*picker;
        });
    let field_shown;
    let field_edit = if screen.hex.focused || screen.hex.text == hex_of(accent) {
        &screen.hex
    } else {
        // A frame before `poll` catches up, show the accent in use.
        field_shown = TextEdit::new(hex_of(accent));
        &field_shown
    };
    let accent_ctl = row()
        .grow(1.0)
        .shrink()
        .gap(12.0)
        .items_center()
        .child(well)
        .child(
            text(source)
                .font(ui(14.0, 500.0))
                .color(t.fg_2)
                .shrink()
                .min_w(0.0),
        )
        .child(el().grow(1.0))
        .child(
            TextField::new(
                "settings-hex",
                "Accent colour as hex",
                field_edit,
                hex_access,
            )
            .numeric(true)
            .width(92.0)
            .on_change(hex_changed)
            .on_submit(hex_submitted)
            .build(t),
        );
    let mut accent_row = col().w_full().child(
        SettingRow::new("Accent")
            .help(accent_help)
            .label_width(Some(lw))
            .first()
            .build(t, accent_ctl),
    );
    if let Some(error) = &screen.hex_error {
        accent_row = accent_row.child(
            row()
                .key("settings-hex-error")
                .w_full()
                .pl(lw + 24.0)
                .pb(8.0)
                .gap(6.0)
                .items_center()
                .role("alert")
                .child(icon(&icons::INFO, 14.0).color(t.danger).a11y_hidden())
                .child(
                    text(error.clone())
                        .font(font::SMALL)
                        .color(t.danger)
                        .wrap()
                        .grow(1.0)
                        .shrink(),
                ),
        );
    }

    let follows = seeds.hue == NeutralHue::Accent;
    let mut hue_ctl = row().grow(1.0).shrink().gap(12.0).items_center().child(
        row().grow(1.0).shrink().min_w(0.0).child(
            Slider::new("settings-hue", "Neutral hue", hue / 360.0)
                .track(Track::Hue)
                .step(1.0 / 72.0)
                .value_text(hue_text(hue))
                .on_change(|s: &mut State, v: f32, _tx: &mut Tx| {
                    edit_seeds(s, |seeds| seeds.hue = NeutralHue::Degrees(v * 360.0));
                })
                .build(t),
        ),
    );
    if !follows {
        hue_ctl = hue_ctl.child(
            Button::new("Follow accent")
                .quiet()
                .sm()
                .build(t)
                .key("settings-hue-follow")
                .on_press(|s: &mut State| edit_seeds(s, |seeds| seeds.hue = NeutralHue::Accent)),
        );
    }
    hue_ctl = hue_ctl.child(value(t, hue_text(hue)));

    let tint = seeds.tint.clamp(0.0, TINT_MAX);
    let depth = seeds.depth.clamp(0.0, DEPTH_MAX);
    // The end labels hang under the track without making the row taller.
    let depth_slider = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(
            Slider::new("settings-depth", "Depth", depth / DEPTH_MAX)
                .track(Track::Depth)
                .step(0.01 / DEPTH_MAX)
                .value_text(depth_text(depth))
                .on_change(|s: &mut State, v: f32, _tx: &mut Tx| {
                    edit_seeds(s, |seeds| {
                        seeds.depth = (v * DEPTH_MAX * 200.0).round() / 200.0;
                    });
                })
                .build(t),
        )
        .child(
            row()
                .absolute(0.0, 22.0)
                .w_full()
                .justify_between()
                .child(text("Black").font(ui(12.0, 400.0)).color(t.fg_3))
                .child(text("Dim").font(ui(12.0, 400.0)).color(t.fg_3))
                .a11y_hidden(),
        );

    col()
        .w_full()
        .child(head)
        .child(accent_row)
        .child(
            SettingRow::new("Neutral hue")
                .help(if follows {
                    "The colour the greys lean towards. Follows the accent."
                } else {
                    "The colour the greys lean towards."
                })
                .label_width(Some(lw))
                .build(t, hue_ctl),
        )
        .child(
            SettingRow::new("Tint")
                .help("How much of that hue the greys carry.")
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(
                        Slider::new("settings-tint", "Tint", tint / TINT_MAX)
                            .track(Track::Tint)
                            .step(0.001 / TINT_MAX)
                            .value_text(tint_text(tint))
                            .on_change(|s: &mut State, v: f32, _tx: &mut Tx| {
                                edit_seeds(s, |seeds| {
                                    seeds.tint = (v * TINT_MAX * 1000.0).round() / 1000.0;
                                });
                            })
                            .build(t),
                        value(t, tint_text(tint)),
                    ),
                ),
        )
        .child(
            SettingRow::new("Depth")
                .help(if t.dark {
                    "How dark the window background is."
                } else {
                    "How dark the window background is in dark mode."
                })
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(depth_slider, value(t, depth_text(depth))).pb(6.0),
                ),
        )
}

fn switches(s: &State, t: &Theme) -> El {
    const ARTWORK: &str = "Tint pages with their artwork";
    const GRAIN: &str = "Film grain on backdrops";
    col()
        .w_full()
        .child(
            SettingRow::new(ARTWORK)
                .help("Detail pages borrow a colour from the poster.")
                .label_width(None)
                .first()
                .build(
                    t,
                    Switch::new(s.appearance.tint_with_artwork, ARTWORK)
                        .build(t)
                        .key("settings-switch-artwork")
                        .on_press(|s: &mut State| {
                            s.appearance.tint_with_artwork = !s.appearance.tint_with_artwork;
                        }),
                ),
        )
        .child(
            SettingRow::new(GRAIN)
                .help("Fine noise over dark scrims. It hides banding in gradients.")
                .label_width(None)
                .build(
                    t,
                    Switch::new(s.appearance.grain, GRAIN)
                        .build(t)
                        .key("settings-switch-grain")
                        .on_press(|s: &mut State| s.appearance.grain = !s.appearance.grain),
                ),
        )
}

fn files(s: &State, t: &Theme) -> El {
    let where_ = match themefile::themes_dir() {
        Some(dir) => format!(
            "Themes are small text files in {}. Changes apply as you save.",
            display_dir(&dir)
        ),
        None => MISSING_CONFIG_HELP.to_owned(),
    };
    let mut buttons = row()
        .w_full()
        .flex_wrap()
        .gap(space::S2)
        .mt(space::S3)
        .child(
            Button::new("Copy theme code")
                .sm()
                .icon(&icons::COPY)
                .build(t)
                .key("settings-copy")
                .on_press(copy_theme),
        )
        .child(
            Button::new("Open themes folder")
                .sm()
                .build(t)
                .key("settings-open-folder")
                .on_press(open_folder),
        );
    if matches!(s.appearance.theme.seeds.accent, Accent::Fixed(_)) {
        buttons = buttons.child(el().grow(1.0)).child(
            Button::new(if s.server.is_some() {
                "Follow the server again"
            } else {
                "Use the default accent"
            })
            .quiet()
            .sm()
            .icon(&icons::REFRESH)
            .build(t)
            .key("settings-follow-server")
            .on_press(|s: &mut State| {
                s.screens.settings.hex_error = None;
                edit_seeds(s, |seeds| seeds.accent = Accent::Server);
            }),
        );
    }
    let mut body = col()
        .w_full()
        .child(heading(t, "Theme file").mb(space::S3))
        .child(text(where_).font(font::SMALL).color(t.fg_3).wrap().w_full())
        .child(buttons);
    if !s.theme_problems.is_empty() {
        body = body.child(problems(s, t));
    }
    body
}

fn problems(s: &State, t: &Theme) -> El {
    let count = s.theme_problems.len();
    let title = if count == 1 {
        "One theme file could not be read".to_owned()
    } else {
        format!("{count} theme files could not be read")
    };
    let mut list = col()
        .key("settings-problems")
        .w_full()
        .mt(space::S4)
        .padding(space::S3)
        .gap(space::S3)
        .radius(radius::R3)
        .fill(t.surface_1)
        .border(1.0, t.line)
        .role("list")
        .label(title.clone())
        .child(
            row()
                .gap(space::S2)
                .items_center()
                .child(icon(&icons::INFO, 16.0).color(t.warn).a11y_hidden())
                .child(text(title).font(font::STRONG).color(t.fg)),
        );
    for (i, problem) in s.theme_problems.iter().enumerate() {
        let name = problem
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| problem.path.display().to_string());
        list = list.child(
            col()
                .key(format!("settings-problem-{i}"))
                .w_full()
                .pl(24.0)
                .gap(2.0)
                .role("listitem")
                .child(text(name).font(font::num(ui(13.0, 650.0))).color(t.fg_2))
                .child(
                    text(problem.message.clone())
                        .font(font::SMALL)
                        .color(t.fg_3)
                        .wrap()
                        .w_full(),
                ),
        );
    }
    list
}

/// The accent colour picker, floating under the accent's well while it is open: the accents of
/// the themes, the server's, and a hue slider that keeps the accent's lightness and chroma.
pub(super) fn picker(s: &State, t: &Theme) -> Option<El> {
    if !s.screens.settings.picker {
        return None;
    }
    let server = server_accent(s);
    let accent = theme::accent_of(&s.appearance.theme.seeds, server);
    let mut choices: Vec<(String, Color)> = Vec::new();
    if let Some(color) = server {
        choices.push(("Server".to_owned(), color));
    }
    for def in &s.themes {
        if let Accent::Fixed(color) = def.seeds.accent
            && !choices.iter().any(|(_, c)| c.hex() == color.hex())
        {
            choices.push((def.name.clone(), color));
        }
    }
    let mut wells = row()
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .role("group")
        .label("Accents of the themes");
    for (i, (name, color)) in choices.into_iter().enumerate() {
        let label = format!("{name}, {}", hex_of(color));
        let on = color.hex() == accent.hex();
        let mut well = Well::new(color, &label)
            .build(t)
            .key(format!("settings-picker-well-{i}"))
            .on_press(move |s: &mut State| {
                s.screens.settings.hex_error = None;
                if name == "Server" {
                    edit_seeds(s, |seeds| seeds.accent = Accent::Server);
                } else {
                    edit_seeds(s, |seeds| seeds.accent = Accent::Fixed(color));
                }
            });
        if on {
            well = well.checked(true).child(
                el().absolute(7.0, 7.0)
                    .size(14.0, 14.0)
                    .center()
                    .child(icon(&icons::CHECK, 14.0).color(t.on_accent))
                    .a11y_hidden(),
            );
        }
        wells = wells.child(well);
    }
    let lch = Lch::of(accent);
    let hue_slider = Slider::new("settings-picker-hue", "Accent hue", lch.h / 360.0)
        .track(Track::Hue)
        .step(1.0 / 72.0)
        .value_text(hue_text(lch.h))
        .on_change(|s: &mut State, v: f32, _tx: &mut Tx| {
            let server = server_accent(s);
            let lch = Lch::of(theme::accent_of(&s.appearance.theme.seeds, server));
            // A grey has no hue to turn, so it starts from a mid accent.
            let (l, c) = if lch.c < 0.03 {
                (0.70, 0.15)
            } else {
                (lch.l, lch.c)
            };
            let color = Lch::new(l, c, v * 360.0).color();
            s.screens.settings.hex_error = None;
            edit_seeds(s, |seeds| seeds.accent = Accent::Fixed(color));
        })
        .build(t);
    let content = col()
        .w(232.0)
        .gap(space::S3)
        .child(text("Accent").font(ui(13.0, 650.0)).color(t.fg))
        .child(wells)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(row().grow(1.0).shrink().min_w(0.0).child(hue_slider))
                .child(value(t, hue_text(lch.h))),
        );
    Some(popover(
        t,
        PICKER,
        WELL,
        "Accent colour",
        content,
        |s: &mut State| s.screens.settings.picker = false,
    ))
}

#[cfg(test)]
mod tests {
    use super::display_dir_windows;

    #[test]
    fn windows_display_dir_abbreviates_appdata_and_userprofile() {
        let appdata = Some(r"C:\Users\Alice\AppData\Roaming");
        let profile = Some(r"C:\Users\Alice");
        assert_eq!(
            display_dir_windows(
                r"C:\Users\Alice\AppData\Roaming\lumen\themes",
                appdata,
                profile
            ),
            r"%APPDATA%\lumen\themes"
        );
        assert_eq!(
            display_dir_windows(
                r"c:/users/alice/appdata/roaming/lumen/themes",
                Some(r"C:\Users\Alice\AppData\Roaming\"),
                profile
            ),
            r"%APPDATA%\lumen\themes"
        );
        assert_eq!(
            display_dir_windows(r"C:\Users\Alice\Custom\lumen\themes", appdata, profile),
            r"%USERPROFILE%\Custom\lumen\themes"
        );
        // Never abbreviate a sibling directory that only shares a string prefix.
        assert_eq!(
            display_dir_windows(r"C:\Users\Alice2\lumen\themes", appdata, profile),
            r"C:\Users\Alice2\lumen\themes"
        );
        assert_eq!(
            display_dir_windows(r"D:\Lumen\themes", appdata, profile),
            r"D:\Lumen\themes"
        );
    }
}
