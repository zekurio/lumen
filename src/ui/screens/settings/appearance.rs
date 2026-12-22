//! The Appearance pane: the mode, the themes, the four seeds of the theme in use, two switches
//! and the theme files.

use rune::{Color, El, TextEdit, Tx, col, el, icon, row, text};

use crate::app::{State, ThemeChoice};
use crate::i18n::{decimal, later, tr, trf};
use crate::theme::file as themefile;
use crate::theme::{
    self, Accent, DEPTH_MAX, Lch, Mode, NeutralHue, Seeds, TINT_MAX, Theme, ThemeDef,
    tok::{radius, space},
};
use crate::ui::font;
use crate::ui::icons;
use crate::ui::kit::controls::{
    Segmented, SettingRow, Slider, Switch, TextField, ThemeSwatch, Track, Well, ui, value,
};
use crate::ui::kit::overlay::{Toast, popover};
use crate::ui::kit::{Button, IconButton};

/// What the theme in use is called once the user changes a seed of a named theme.
pub(super) const CUSTOM: &str = crate::theme::OWN_THEME;

const PICKER: &str = "settings-picker";
const WELL: &str = "settings-accent-well";

// --- State changes -------------------------------------------------------------------------

fn server_accent(s: &State) -> Option<Color> {
    s.server.as_ref().and_then(|server| server.accent)
}

/// Theme files round colours and seeds. A saved preset still has the same
/// name after a restart. Editing a seed explicitly renames it to Custom.
fn listed(s: &State) -> Option<usize> {
    s.themes
        .iter()
        .position(|def| def.name.eq_ignore_ascii_case(&s.active_choice().theme.name))
}

/// The theme a reset returns to: the one the user's theme started from, else a listed theme
/// of the same name, else "Server".
fn reset_target(s: &State) -> String {
    let current = &s.active_choice().theme.name;
    s.active_choice()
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

/// Edits follow the variant displayed in the window, including in System mode.
pub(super) fn seeds(s: &State) -> Seeds {
    let dark = s.appearance.mode.dark(s.system_dark.get());
    s.appearance.variant(dark).seeds
}

fn accent_hex(s: &State) -> String {
    hex_of(theme::accent_of(&seeds(s), server_accent(s)))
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
    let dark = s.appearance.mode.dark(s.system_dark.get());
    let index = s.appearance.index(dark);
    let mut def = s.active_choice().theme.clone();
    f(&mut def.variants[index].seeds);
    if def == s.active_choice().theme {
        return;
    }
    let base = reset_target(s);
    let choice = s.appearance.choice_mut(dark);
    if let Some(preset) = s
        .themes
        .iter()
        .find(|p| p.name == base && p.variants == def.variants)
    {
        *choice = ThemeChoice::new(preset.clone());
    } else {
        if def.name != CUSTOM {
            choice.base = Some(def.name.clone());
        }
        def.name = CUSTOM.to_owned();
        choice.theme = def;
    }
    sync_hex(s);
}

fn pick_theme(s: &mut State, name: &str) {
    if s.use_theme(name) {
        s.screens.settings.hex.focused = false;
        sync_hex(s);
    }
}

fn reset(s: &mut State) {
    let name = reset_target(s);
    let dark = s.appearance.mode.dark(s.system_dark.get());
    if let Some(def) = s.themes.iter().find(|d| d.name == name) {
        *s.appearance.choice_mut(dark) = ThemeChoice::new(def.clone());
        s.screens.settings.hex.focused = false;
        sync_hex(s);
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

const HEX_HELP: &str = later("Type a colour as # and six hex digits, such as #EF4444.");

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
            s.screens.settings.hex_error = wrong.then(|| tr(HEX_HELP).to_owned());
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
        None => s.screens.settings.hex_error = Some(tr(HEX_HELP).to_owned()),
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
    let code = themefile::to_toml(&s.active_choice().theme);
    copy_code(s, tx, code);
}

fn copy_code(s: &mut State, tx: &mut Tx, code: String) {
    tx.copy(code);
    s.toasts.push(
        Toast::ok(tr(
            "Theme copied. Paste it into a .toml file in the themes folder.",
        )),
        tx,
    );
}

#[cfg(target_os = "windows")]
const MISSING_CONFIG_TOAST: &str =
    later("Lumen could not find your config folder. Set APPDATA and try again.");
#[cfg(target_os = "macos")]
const MISSING_CONFIG_TOAST: &str =
    later("Lumen could not find your Application Support folder. Set HOME and try again.");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_TOAST: &str =
    later("Lumen could not find your config folder. Set HOME and try again.");

#[cfg(target_os = "windows")]
const MISSING_CONFIG_HELP: &str = later(
    "Lumen could not find your config folder, so it cannot read theme files. Set APPDATA and start Lumen again.",
);
#[cfg(target_os = "macos")]
const MISSING_CONFIG_HELP: &str = later(
    "Lumen could not find your Application Support folder, so it cannot read theme files. Set HOME and start Lumen again.",
);
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_HELP: &str = later(
    "Lumen could not find your config folder, so it cannot read theme files. Set HOME and start Lumen again.",
);

fn open_folder(s: &mut State, tx: &mut Tx) {
    let Some(dir) = themefile::themes_dir() else {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    };
    if let Err(error) = themefile::write_example(&dir) {
        s.toasts.push(
            Toast::error(trf!(
                "Lumen could not create {folder}: {error}.",
                folder = dir.display(),
                error,
            )),
            tx,
        );
        return;
    }
    if let Err(error) = tx.open_path(&dir) {
        s.toasts.push(
            Toast::error(trf!(
                "Lumen could not open {folder}: {error}.",
                folder = dir.display(),
                error,
            )),
            tx,
        );
    }
}

// --- Words ---------------------------------------------------------------------------------

fn tint_text(tint: f32) -> &'static str {
    match tint / TINT_MAX {
        v if v <= 0.0 => tr("None"),
        v if v < 0.4 => tr("Subtle"),
        v if v < 0.75 => tr("Tinted"),
        _ => tr("Strong"),
    }
}

fn hue_text(hue: f32) -> String {
    format!("{:.0}°", hue.rem_euclid(360.0))
}

fn depth_text(depth: f32) -> String {
    decimal(format_args!("{depth:.2}"))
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
fn label_width(width: f32) -> f32 {
    let room = if width < super::NAV_FOLDS_BELOW {
        width - 2.0 * crate::ui::shell::margin(width)
    } else {
        width - 200.0 - 32.0 - crate::ui::shell::margin(width)
    };
    if room < 560.0 { 168.0 } else { 248.0 }
}

pub(super) fn pane(s: &State, t: &Theme, width: f32) -> El {
    let lw = label_width(width);
    col()
        .key("settings-appearance")
        .w_full()
        .child(section(t, true, themes(s, t)))
        .child(section(t, false, colours(s, t, lw)))
        .child(section(t, false, switches(s, t)))
        .child(section(t, false, language(s, t)))
        .child(section(t, false, files(s, t)))
}

enum Source {
    Current(ThemeDef),
    File(std::path::PathBuf),
}

fn install(s: &mut State, tx: &mut Tx, source: Source) {
    if s.screens.settings.saving {
        return;
    }
    let Some(dir) = s
        .saved_appearance
        .as_ref()
        .and_then(|(path, _, _)| path.parent())
        .map(|p| p.join("themes"))
    else {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    };
    let creating = matches!(source, Source::Current(_));
    let choices = s.appearance.variants.clone();
    s.screens.settings.saving = true;
    s.jobs.run(
        move || -> Result<_, String> {
            let def = match source {
                Source::Current(def) => def,
                Source::File(path) => {
                    let text = std::fs::read_to_string(path)
                        .map_err(|e| trf!("Could not read the theme. {error}", error = e))?;
                    themefile::parse(&text).map_err(|e| e.to_string())?
                }
            };
            themefile::install(&dir, &def).map_err(|e| e.to_string())?;
            Ok((def.name, themefile::load_dir(&dir)))
        },
        move |s, result, tx| {
            s.screens.settings.saving = false;
            match result {
                Ok((name, loaded)) => {
                    s.screens.settings.creating = false;
                    s.set_theme_files(loaded);
                    pick_theme(s, &name);
                    if creating {
                        s.appearance.variants = choices;
                        sync_hex(s);
                    }
                    s.toasts.push(Toast::ok(trf!("Added {name}.", name)), tx);
                }
                Err(error) => s.toasts.push(Toast::error(error), tx),
            }
        },
    );
}

fn create(s: &mut State, tx: &mut Tx) {
    let name = s.screens.settings.theme_name.text.trim();
    if name.is_empty() {
        return;
    }
    let mut def = s.active_choice().theme.clone();
    def.name = name.to_owned();
    install(s, tx, Source::Current(def));
}

fn add(_: &mut State, tx: &mut Tx) {
    tx.open_file(
        rune::FileDialogOptions::new().filter(tr("Lumen theme"), &["toml"]),
        |s: &mut State, answer, tx| match answer {
            Ok(Some(path)) => install(s, tx, Source::File(path)),
            Ok(None) => (),
            Err(e) => s.toasts.push(
                Toast::error(trf!("Could not open theme. {error}", error = e)),
                tx,
            ),
        },
    );
}

fn themes(s: &State, t: &Theme) -> El {
    let mode = match s.appearance.mode {
        Mode::System => 0,
        Mode::Dark => 1,
        Mode::Light => 2,
    };
    let screen = &s.screens.settings;
    let head = row()
        .w_full()
        .items_center()
        .gap(space::S2)
        .mb(space::S3)
        .child(heading(t, tr("Themes")).grow(1.))
        .child(
            Button::new(tr("Create theme"))
                .sm()
                .icon(&icons::PALETTE)
                .disabled(screen.saving)
                .build(t)
                .key("settings-theme-create")
                .help(tr("Save the current colours and variants as a new theme"))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.screens.settings.theme_name = TextEdit::new("");
                    s.screens.settings.creating = true;
                    tx.focus("settings-theme-name-input", false);
                }),
        )
        .child(
            Button::new(tr("Add theme"))
                .sm()
                .icon(&icons::PLUS)
                .disabled(screen.saving)
                .build(t)
                .key("settings-theme-add")
                .help(tr("Import a TOML file"))
                .on_press(add),
        )
        .child(
            Segmented::new(
                "settings-mode",
                tr("Dark or light"),
                &[tr("System"), tr("Dark"), tr("Light")],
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

    let mut body = col().w_full().child(head);
    if screen.creating {
        body = body.child(
            row()
                .w_full()
                .mb(space::S3)
                .gap(space::S2)
                .items_center()
                .child(
                    TextField::new(
                        "settings-theme-name",
                        tr("New theme name"),
                        &screen.theme_name,
                        |s| &mut s.screens.settings.theme_name,
                    )
                    .placeholder(tr("Name this copy of the current theme"))
                    .on_submit(create)
                    .build(t)
                    .grow(1.)
                    .min_w(0.),
                )
                .child(
                    Button::new(tr("Cancel"))
                        .quiet()
                        .sm()
                        .build(t)
                        .on_press(|s: &mut State| s.screens.settings.creating = false),
                )
                .child(
                    Button::new(tr("Save theme"))
                        .sm()
                        .disabled(screen.saving || screen.theme_name.text.trim().is_empty())
                        .build(t)
                        .key("settings-theme-save")
                        .on_press(create),
                ),
        );
    }
    // Keep an edited copy in its original card so dragging never moves the sliders.
    let mut entries: Vec<_> = s.themes.iter().map(|def| (def, None)).collect();
    for choice in std::iter::once(&s.appearance.primary).chain(&s.appearance.light_override) {
        if let Some(entry) = entries
            .iter_mut()
            .find(|(d, _)| d.name.eq_ignore_ascii_case(choice.card()))
        {
            *entry = (&choice.theme, Some(choice));
        } else {
            entries.push((&choice.theme, Some(choice)));
        }
    }
    let mut cards = col().key("settings-swatches").w_full().gap(space::S2);
    for (r, group) in entries.chunks(3).enumerate() {
        let mut line = row().w_full().gap(space::S2);
        for (j, &(def, choice)) in group.iter().enumerate() {
            let i = r * 3 + j;
            let key = if i == s.themes.len() {
                "settings-swatch-custom".to_owned()
            } else {
                format!("settings-swatch-{i}")
            };
            line = line.child(theme_card(s, t, def, choice, &key));
        }
        for _ in group.len()..3 {
            line = line.child(el().flex_basis(0.).grow(1.));
        }
        cards = cards.child(line);
    }
    body.child(cards)
}

fn card_choice(s: &State, name: &str) -> Option<ThemeChoice> {
    std::iter::once(&s.appearance.primary)
        .chain(&s.appearance.light_override)
        .find(|c| c.card() == name)
        .cloned()
        .or_else(|| {
            s.themes
                .iter()
                .find(|d| d.name == name)
                .cloned()
                .map(ThemeChoice::new)
        })
}

fn theme_card(s: &State, t: &Theme, def: &ThemeDef, choice: Option<&ThemeChoice>, key: &str) -> El {
    let selected = choice.is_some();
    let id = choice.map_or(def.name.as_str(), ThemeChoice::card);
    let name = id.to_owned();
    let copy = name.clone();
    let mut card = col()
        .key(key.to_owned())
        .flex_basis(0.)
        .min_w(0.)
        .grow(1.)
        .radius(radius::R3)
        .border(1., t.line)
        .fill(t.surface_1.alpha(if selected { 0.4 } else { 0. }))
        .hover_fill(t.surface_1.alpha(0.75))
        .role("button")
        .label(name.clone())
        .focusable(true)
        .focus_ring(2., 2., t.accent_text)
        .on_press(move |s: &mut State| {
            if let Some(choice) = card_choice(s, &name) {
                s.appearance.select_theme(choice);
                s.screens.settings.hex.focused = false;
                sync_hex(s);
            }
        });
    for (r, chunk) in def.variants.chunks(4).enumerate() {
        let (size, gap) = match chunk.len() {
            4 => (34., 13.),
            3 => (44., 16.),
            _ => (48., 24.),
        };
        let mut previews = row()
            .w_full()
            .h(80.)
            .pt(4.)
            .gap(gap)
            .center()
            .role("group")
            .label(def.name.clone());
        for (j, v) in chunk.iter().enumerate() {
            let index = 4 * r + j;
            let name = id.to_owned();
            let preview = theme::resolve(v, v.dark(), server_accent(s));
            let mode = if v.dark() { tr("Dark") } else { tr("Light") };
            let label = if matches!(v.name.as_str(), "Dark" | "Light") {
                format!("{name} · {mode}")
            } else {
                format!("{name} · {} ({mode})", v.name)
            };
            let on =
                s.appearance.choice(v.dark()).card() == id && s.appearance.index(v.dark()) == index;
            previews = previews.child(
                ThemeSwatch::new(&label, &preview)
                    .size(size)
                    .on(on)
                    .build(t)
                    .key(format!("{key}-variant-{index}"))
                    .on_press(move |s: &mut State| {
                        if let Some(choice) = card_choice(s, &name)
                            && index < choice.theme.variants.len()
                        {
                            s.appearance.select_variant(choice, index);
                            s.screens.settings.hex.focused = false;
                            sync_hex(s);
                        }
                    }),
            );
        }
        card = card.child(previews);
    }
    card.child(
        row()
            .w_full()
            .pl(space::S3)
            .pr(space::S2)
            .pb(space::S2)
            .items_center()
            .gap(space::S1)
            .child(
                text(def.name.clone())
                    .font(ui(14., 650.))
                    .color(t.fg)
                    .grow(1.)
                    .shrink()
                    .min_w(0.)
                    .truncate()
                    .help_when_truncated(def.name.clone()),
            )
            .child(
                IconButton::new(&icons::COPY, tr("Copy theme code"))
                    .sm()
                    .build(t)
                    .key(format!("{key}-copy"))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if let Some(choice) = card_choice(s, &copy) {
                            copy_code(s, tx, themefile::to_toml(&choice.theme));
                        }
                    }),
            ),
    )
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
    let seeds = seeds(s);
    let server = server_accent(s);
    let accent = theme::accent_of(&seeds, server);
    let hue = theme::hue_of(&seeds, server);
    let screen = &s.screens.settings;

    let mut head = row()
        .min_h(theme::tok::size::CONTROL_SM)
        .w_full()
        .items_center()
        .justify_between()
        .gap(space::S3)
        .mb(space::S3)
        .child(
            heading(
                t,
                &trf!(
                    "Your colours · {variant}",
                    variant = tr(&s.appearance.variant(t.dark).name),
                ),
            )
            .min_w(0.)
            .shrink()
            .truncate(),
        );
    if listed(s).is_none() {
        let target = reset_target(s);
        head = head.child(
            Button::new(&trf!("Reset to {theme}", theme = target))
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
            trf!("From {source}", source = s.active_choice().theme.name),
            tr("Set by this theme. Pick a colour to change it."),
        ),
        (Accent::Fixed(_), _) => (tr("Your own").to_owned(), tr("A colour you picked.")),
        (Accent::Server, Some(server)) if server.accent.is_some() => (
            trf!("From {source}", source = server.name),
            tr("Taken from your server. Pick a colour to override it."),
        ),
        (Accent::Server, Some(_)) => (
            tr("Wheat").to_owned(),
            tr("Your server names no colour, so Lumen uses wheat. Pick one to override it."),
        ),
        (Accent::Server, None) => (
            tr("Wheat").to_owned(),
            tr("Wheat until you connect a server. Pick a colour to override it."),
        ),
    };
    let well_label = trf!("Accent, {hex}. Pick a colour", hex = hex_of(accent));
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
                tr("Accent colour as hex"),
                field_edit,
                hex_access,
            )
            .numeric(true)
            .width(92.0)
            .on_change(hex_changed)
            .on_submit(hex_submitted)
            .build(t),
        );
    let mut accent_row = col().w_full().min_h(74.).child(
        SettingRow::new(tr("Accent"))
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
            Slider::new("settings-hue", tr("Neutral hue"), hue / 360.0)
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
            Button::new(tr("Follow accent"))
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
            Slider::new("settings-depth", tr("Depth"), depth / DEPTH_MAX)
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
                .child(text(tr("Black")).font(ui(12.0, 400.0)).color(t.fg_3))
                .child(text(tr("Dim")).font(ui(12.0, 400.0)).color(t.fg_3))
                .a11y_hidden(),
        );

    col()
        .w_full()
        .child(head)
        .child(accent_row)
        .child(
            SettingRow::new(tr("Neutral hue"))
                .help(if follows {
                    tr("The colour the greys lean towards. Follows the accent.")
                } else {
                    tr("The colour the greys lean towards.")
                })
                .label_width(Some(lw))
                .build(t, hue_ctl),
        )
        .child(
            SettingRow::new(tr("Tint"))
                .help(tr("How much of that hue the greys carry."))
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(
                        Slider::new("settings-tint", tr("Tint"), tint / TINT_MAX)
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
        .children(t.dark.then(|| {
            SettingRow::new(tr("Depth"))
                .help(tr("How dark the window background is."))
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(depth_slider, value(t, depth_text(depth))).pb(6.0),
                )
        }))
}

fn switches(s: &State, t: &Theme) -> El {
    const ARTWORK: &str = later("Tint pages with their artwork");
    const GRAIN: &str = later("Film grain on backdrops");
    col()
        .w_full()
        .child(
            SettingRow::new(tr(ARTWORK))
                .help(tr("Detail pages borrow a colour from the poster."))
                .label_width(None)
                .first()
                .build(
                    t,
                    Switch::new(s.appearance.tint_with_artwork, tr(ARTWORK))
                        .build(t)
                        .key("settings-switch-artwork")
                        .on_press(|s: &mut State| {
                            s.appearance.tint_with_artwork = !s.appearance.tint_with_artwork;
                        }),
                ),
        )
        .child(
            SettingRow::new(tr(GRAIN))
                .help(tr(
                    "Fine noise over dark scrims. It hides banding in gradients.",
                ))
                .label_width(None)
                .build(
                    t,
                    Switch::new(s.appearance.grain, tr(GRAIN))
                        .build(t)
                        .key("settings-switch-grain")
                        .on_press(|s: &mut State| s.appearance.grain = !s.appearance.grain),
                ),
        )
}

fn language(s: &State, t: &Theme) -> El {
    let (codes, names): (Vec<_>, Vec<_>) = std::iter::once(("", tr("System")))
        .chain(crate::i18n::languages())
        .unzip();
    let selected = codes
        .iter()
        .position(|code| *code == s.connection.language)
        .unwrap_or(0);
    SettingRow::new(tr("Language"))
        .help(tr("The language of Lumen’s menus and buttons."))
        .label_width(None)
        .first()
        .build(
            t,
            Segmented::new("settings-language", tr("Language"), &names, selected)
                .on_select(move |s: &mut State, i: usize, _tx: &mut Tx| {
                    s.connection.set_language(codes[i]);
                    // Pages keep some names they loaded, such as Watchlist.
                    s.online.refresh();
                })
                .build(t),
        )
}

fn files(s: &State, t: &Theme) -> El {
    let where_ = match themefile::themes_dir() {
        Some(dir) => trf!(
            "Themes are small text files in {folder}. Changes apply as you save.",
            folder = display_dir(&dir),
        ),
        None => tr(MISSING_CONFIG_HELP).to_owned(),
    };
    let mut buttons = row()
        .w_full()
        .flex_wrap()
        .gap(space::S2)
        .mt(space::S3)
        .child(
            Button::new(tr("Copy theme code"))
                .sm()
                .icon(&icons::COPY)
                .build(t)
                .key("settings-copy")
                .on_press(copy_theme),
        )
        .child(
            Button::new(tr("Open themes folder"))
                .sm()
                .build(t)
                .key("settings-open-folder")
                .on_press(open_folder),
        );
    if matches!(seeds(s).accent, Accent::Fixed(_)) {
        buttons = buttons.child(el().grow(1.0)).child(
            Button::new(if s.server.is_some() {
                tr("Follow the server again")
            } else {
                tr("Use the default accent")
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
        .child(heading(t, tr("Theme file")).mb(space::S3))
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
        tr("One theme file could not be read").to_owned()
    } else {
        trf!("{count} theme files could not be read", count)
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
    let accent = theme::accent_of(&seeds(s), server);
    let mut choices: Vec<(String, Color)> = Vec::new();
    if let Some(color) = server {
        choices.push(("Server".to_owned(), color));
    }
    for def in &s.themes {
        for variant in &def.variants {
            if let Accent::Fixed(color) = variant.seeds.accent
                && !choices.iter().any(|(_, c)| c.hex() == color.hex())
            {
                choices.push((format!("{} {}", def.name, variant.name), color));
            }
        }
    }
    let mut wells = row()
        .w_full()
        .flex_wrap()
        .gap(10.0)
        .role("group")
        .label(tr("Accents of the themes"));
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
    let hue_slider = Slider::new("settings-picker-hue", tr("Accent hue"), lch.h / 360.0)
        .track(Track::Hue)
        .step(1.0 / 72.0)
        .value_text(hue_text(lch.h))
        .on_change(|s: &mut State, v: f32, _tx: &mut Tx| {
            let server = server_accent(s);
            let lch = Lch::of(theme::accent_of(&seeds(s), server));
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
        .child(text(tr("Accent")).font(ui(13.0, 650.0)).color(t.fg))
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
        tr("Accent colour"),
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
