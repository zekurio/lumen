//! The Appearance pane: the mode, the themes, the four seeds of the theme in use, two switches
//! and the theme files.

use rune::{Color, El, TextEdit, Tx, col, el, icon, row, text};

use crate::app::{State, ThemeChoice};
use crate::i18n::{decimal, later, tr, trf};
use crate::theme::file as themefile;
use crate::theme::{
    self, Accent, DEPTH_MAX, Lch, Mode, NeutralHue, Seeds, TINT_MAX, Theme, ThemeDef,
    ThemeMetadata,
    tok::{radius, space},
};
use crate::ui::font;
use crate::ui::icons;
use crate::ui::kit::controls::{
    Segmented, SettingRow, Slider, Switch, TextField, ThemeSwatch, Track, Well, value,
};
use crate::ui::kit::overlay::{Toast, popover};
use crate::ui::kit::{Button, IconButton};

const PICKER: &str = "settings-picker";
const WELL: &str = "settings-accent-well";

// --- State changes -------------------------------------------------------------------------

fn server_accent(s: &State) -> Option<Color> {
    s.server.as_ref().and_then(|server| server.accent)
}

/// The active theme can be missing if its file was moved or could not be read.
fn listed(s: &State) -> bool {
    s.themes
        .iter()
        .any(|def| def.name.eq_ignore_ascii_case(&s.active_choice().theme.name))
}

/// A copy can return to its source. A missing file can fall back to Server.
fn reset_target(s: &State) -> Option<&ThemeDef> {
    if let Some(base) = &s.active_choice().base
        && let Some(source) = s.themes.iter().find(|d| d.name == *base)
    {
        return Some(source);
    }
    if listed(s) { None } else { s.themes.first() }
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

fn copy_name(s: &State, theme: &str) -> String {
    (1..)
        .map(|number| trf!("appearance.copy_name", number, theme))
        .find(|name| !s.themes.iter().any(|d| d.name.eq_ignore_ascii_case(name)))
        .unwrap()
}

fn duplicate(s: &mut State, tx: &mut Tx, mut theme: ThemeDef) -> ThemeChoice {
    if s.saved_appearance.is_none() {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
    }
    let source = theme.name;
    theme.name = copy_name(s, &source);
    ThemeChoice {
        theme,
        base: Some(source),
    }
}

fn duplicate_card(s: &mut State, tx: &mut Tx, name: &str) {
    let Some(source) = card_choice(s, name) else {
        return;
    };
    let copy = duplicate(s, tx, source.theme.clone());
    let card = format!("settings-swatch-{}", s.themes.len());
    s.stage_theme(&copy.theme);
    tx.scroll_into_view(card);
    // Keep the selected variants of the source, not those of an unrelated card.
    s.appearance.select_theme(source);
    s.appearance.primary = copy;
    s.screens.settings.hex.focused = false;
    sync_hex(s);
}

/// Fork a preset or hand-written file on the first actual change. Replace only the
/// displayed choice, so a separate theme for the other mode stays selected.
fn edit_seeds(s: &mut State, tx: &mut Tx, f: impl FnOnce(&mut Seeds)) {
    let dark = s.appearance.mode.dark(s.system_dark.get());
    let index = s.appearance.index(dark);
    let mut seeds = seeds(s);
    f(&mut seeds);
    let active = s.active_choice();
    if seeds == active.theme.variants[index].seeds {
        return;
    }
    let name = &active.theme.name;
    let mut choice = if s
        .theme_edits
        .files
        .get(name)
        .is_some_and(|file| file.editable)
        || s.theme_edits.pending(name)
    {
        active.clone()
    } else {
        // A new row of cards above the sliders must not move the thumb under the pointer.
        tx.keep_on_screen("settings-colours");
        duplicate(s, tx, active.theme.clone())
    };
    choice.theme.variants[index].seeds = seeds;
    s.stage_theme(&choice.theme);
    *s.appearance.choice_mut(dark) = choice;
    sync_hex(s);
}

fn pick_theme(s: &mut State, name: &str) {
    if s.use_theme(name) {
        s.screens.settings.hex.focused = false;
        sync_hex(s);
    }
}

fn reset(s: &mut State) {
    let Some(def) = reset_target(s) else { return };
    let dark = s.appearance.mode.dark(s.system_dark.get());
    if s.appearance.choice(!dark).theme.name == def.name {
        s.appearance.primary = s.appearance.choice(!dark).clone();
        s.appearance.light_override = None;
    } else {
        *s.appearance.choice_mut(dark) = ThemeChoice::new(def.clone());
    }
    s.screens.settings.hex.focused = false;
    sync_hex(s);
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

const HEX_HELP: &str = later("appearance.hex_help");

fn hex_access(s: &mut State) -> &mut TextEdit {
    &mut s.screens.settings.hex
}

/// Applies the hex field while the user types: six digits take effect at once. Three take
/// effect on Return, so deleting a value does not flash the colours it passes through.
fn hex_changed(s: &mut State, tx: &mut Tx) {
    let text = s.screens.settings.hex.text.clone();
    let whole = text.trim().trim_start_matches('#').len() == 6;
    match parse_hex(&text).filter(|_| whole) {
        Some(color) => {
            s.screens.settings.hex_error = None;
            set_accent(s, tx, color);
        }
        None => {
            let digits = text.trim().trim_start_matches('#');
            let wrong = digits.len() > 6 || !digits.chars().all(|c| c.is_ascii_hexdigit());
            s.screens.settings.hex_error = wrong.then(|| tr(HEX_HELP).to_owned());
        }
    }
}

fn hex_submitted(s: &mut State, tx: &mut Tx) {
    let text = s.screens.settings.hex.text.clone();
    match parse_hex(&text) {
        Some(color) => {
            s.screens.settings.hex_error = None;
            set_accent(s, tx, color);
        }
        None => s.screens.settings.hex_error = Some(tr(HEX_HELP).to_owned()),
    }
}

fn set_accent(s: &mut State, tx: &mut Tx, color: Color) {
    let focused = s.screens.settings.hex.focused;
    // The field keeps what the user typed while they type.
    s.screens.settings.hex.focused = true;
    edit_seeds(s, tx, |seeds| seeds.accent = Accent::Fixed(color));
    s.screens.settings.hex.focused = focused;
}

fn copy_theme(s: &mut State, tx: &mut Tx) {
    tx.copy(themefile::to_toml(&s.active_choice().theme));
    s.toasts.push(Toast::ok(tr("appearance.copied")), tx);
}

#[cfg(target_os = "windows")]
const MISSING_CONFIG_TOAST: &str = later("appearance.toast_appdata");
#[cfg(target_os = "macos")]
const MISSING_CONFIG_TOAST: &str = later("appearance.toast_mac");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_TOAST: &str = later("appearance.toast_home");

#[cfg(target_os = "windows")]
const MISSING_CONFIG_HELP: &str = later("appearance.config_appdata");
#[cfg(target_os = "macos")]
const MISSING_CONFIG_HELP: &str = later("appearance.config_mac");
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const MISSING_CONFIG_HELP: &str = later("appearance.config_home");

fn open_folder(s: &mut State, tx: &mut Tx) {
    let Some(dir) = themefile::themes_dir() else {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    };
    if let Err(error) = themefile::write_example(&dir) {
        s.toasts.push(
            Toast::error(trf!(
                "appearance.create_failed",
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
                "appearance.open_failed",
                folder = dir.display(),
                error,
            )),
            tx,
        );
    }
}

// --- Words ---------------------------------------------------------------------------------

/// The two plain variants in the window's language. Others, such as Mocha, are names.
fn variant_name(name: &str) -> &str {
    match name {
        "Dark" => tr("common.dark"),
        "Light" => tr("common.light"),
        _ => name,
    }
}

fn tint_text(tint: f32) -> &'static str {
    match tint / TINT_MAX {
        v if v <= 0.0 => tr("common.none"),
        v if v < 0.4 => tr("appearance.tint_subtle"),
        v if v < 0.75 => tr("appearance.tint_tinted"),
        _ => tr("appearance.tint_strong"),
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
        .font(font::HEAD_L)
        .color(t.fg)
        .role("heading")
}

/// A group of rows with a hairline above it, as `.sc-sec + .sc-sec` draws.
fn section(t: &Theme, first: bool, body: El) -> El {
    let mut sec = col().w_full().child(body);
    if !first {
        sec = sec.mt(space::S5).pt(space::S5).child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(1.0)
                .fill(t.line)
                .a11y_hidden(),
        );
    }
    sec
}

/// The width of the label column for the width of the settings column.
fn label_width(column_width: f32) -> f32 {
    (column_width * 0.43).round().clamp(180.0, 480.0)
}

pub(super) fn pane(s: &State, t: &Theme, column_width: f32) -> El {
    let lw = label_width(column_width);
    col()
        .key("settings-appearance")
        .w_full()
        .child(
            SettingRow::new(tr("settings.tv"))
                .help(tr("settings.tv_help"))
                .label_width(None)
                .first()
                .build(
                    t,
                    Switch::new(s.tv_mode(), tr("settings.tv"))
                        .build(t)
                        .key("settings-tv")
                        .on_press(State::toggle_tv),
                ),
        )
        .child(language(s, t))
        .child(section(t, false, themes(s, t, column_width)))
        .child(section(t, false, colours(s, t, lw)))
        .child(section(t, false, switches(s, t)))
        .child(section(t, false, files(s, t)))
}

enum Source {
    Current(ThemeDef),
    File(std::path::PathBuf),
}

fn install(s: &mut State, tx: &mut Tx, source: Source) {
    if s.theme_edits.saving {
        return;
    }
    let Some(dir) = s.themes_dir() else {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    };
    let creating = matches!(source, Source::Current(_));
    let choices = s.appearance.variants.clone();
    s.theme_edits.saving = true;
    s.jobs.run(
        move || -> Result<_, String> {
            let def = match source {
                Source::Current(def) => def,
                Source::File(path) => {
                    let text = std::fs::read_to_string(path)
                        .map_err(|e| trf!("appearance.read_failed", error = e))?;
                    themefile::parse(&text).map_err(|e| e.to_string())?
                }
            };
            themefile::install(&dir, &def).map_err(|e| e.to_string())?;
            Ok((def.name, themefile::load_dir(&dir)))
        },
        move |s, result, tx| {
            s.theme_edits.saving = false;
            match result {
                Ok((name, loaded)) => {
                    s.screens.settings.editing_theme = false;
                    s.set_theme_files(loaded);
                    pick_theme(s, &name);
                    if creating {
                        s.appearance.variants = choices;
                        sync_hex(s);
                    }
                    s.toasts.push(Toast::ok(trf!("appearance.added", name)), tx);
                }
                Err(error) => s.toasts.push(Toast::error(error), tx),
            }
        },
    );
}

#[derive(Default)]
pub(super) struct ThemeDraft {
    renaming: Option<String>,
    name: TextEdit,
    author: TextEdit,
    version: TextEdit,
    description: TextEdit,
}

fn begin_edit(s: &mut State, tx: &mut Tx, renaming: Option<&str>) {
    let name = renaming.map_or_else(
        || copy_name(s, &s.active_choice().theme.name),
        str::to_owned,
    );
    let mut field = TextEdit::new(name);
    field.anchor = 0;
    field.focus = field.text.len();
    s.screens.settings.theme_draft = ThemeDraft {
        renaming: renaming.map(str::to_owned),
        name: field,
        ..Default::default()
    };
    s.screens.settings.editing_theme = true;
    tx.focus("settings-theme-name-input", false);
    tx.scroll_into_view("settings-theme-name");
}

fn rename(s: &mut State, tx: &mut Tx, old: String, name: String) {
    if name == old {
        s.screens.settings.editing_theme = false;
        return;
    }
    let Some(file) = s.theme_edits.files.get(&old).cloned() else {
        s.toasts.push(Toast::error(tr("themes.changed")), tx);
        return;
    };
    let Some(dir) = s.themes_dir() else {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    };
    s.theme_edits.saving = true;
    s.jobs.run(
        move || {
            file.rename(&name)?;
            Ok::<_, themefile::Error>((name, themefile::load_dir(&dir)))
        },
        move |s, result, tx| {
            s.theme_edits.saving = false;
            match result {
                Ok((name, loaded)) => {
                    s.theme_renamed(&old, &name, loaded);
                    s.screens.settings.editing_theme = false;
                }
                Err(error) => s.toasts.push(Toast::error(error.to_string()), tx),
            }
        },
    );
}

fn save_draft(s: &mut State, tx: &mut Tx) {
    let draft = &s.screens.settings.theme_draft;
    let name = draft.name.text.trim();
    if s.saved_appearance.is_none() {
        s.toasts.push(Toast::error(tr(MISSING_CONFIG_TOAST)), tx);
        return;
    }
    if name.is_empty() || s.theme_edits.busy() {
        return;
    }
    if let Some(old) = &draft.renaming {
        rename(s, tx, old.clone(), name.to_owned());
        return;
    }
    let optional = |field: &TextEdit| {
        let text = field.text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let def = ThemeDef {
        name: name.to_owned(),
        metadata: ThemeMetadata {
            author: optional(&draft.author),
            version: optional(&draft.version),
            description: optional(&draft.description),
        },
        variants: s.active_choice().theme.variants.clone(),
    };
    install(s, tx, Source::Current(def));
}

fn add(_: &mut State, tx: &mut Tx) {
    tx.open_file(
        rune::FileDialogOptions::new().filter(tr("appearance.file_type"), &["toml"]),
        |s: &mut State, answer, tx| match answer {
            Ok(Some(path)) => install(s, tx, Source::File(path)),
            Ok(None) => (),
            Err(e) => s.toasts.push(
                Toast::error(trf!("appearance.open_theme_failed", error = e)),
                tx,
            ),
        },
    );
}

fn theme_editor(s: &State, t: &Theme) -> El {
    let draft = &s.screens.settings.theme_draft;
    let field = |key, label, hint, edit, access| {
        TextField::new(key, label, edit, access)
            .placeholder(hint)
            .on_submit(save_draft)
            .disabled(s.theme_edits.saving)
            .build(t)
            .flex_basis(0.)
            .grow(1.)
            .min_w(0.)
    };
    let name = field(
        "settings-theme-name",
        tr("appearance.new_name"),
        tr("appearance.new_name_hint"),
        &draft.name,
        |s| &mut s.screens.settings.theme_draft.name,
    );
    let cancel = Button::new(tr("common.cancel"))
        .quiet()
        .sm()
        .build(t)
        .on_press(|s: &mut State| s.screens.settings.editing_theme = false);
    let save = Button::new(tr("appearance.save"))
        .sm()
        .disabled(
            (s.saved_appearance.is_some() && s.theme_edits.busy())
                || draft.name.text.trim().is_empty(),
        )
        .build(t)
        .key("settings-theme-save")
        .on_press(save_draft);
    if draft.renaming.is_some() {
        return row()
            .w_full()
            .mb(space::S3)
            .gap(space::S2)
            .items_center()
            .child(
                text(tr("appearance.rename"))
                    .font(font::LABEL_M)
                    .color(t.fg),
            )
            .child(name)
            .child(cancel)
            .child(save);
    }
    let author = tr("appearance.new_author");
    let version = tr("appearance.new_version");
    let description = tr("appearance.new_description");
    let names = row()
        .w_full()
        .gap(space::S2)
        .child(name)
        .child(field(
            "settings-theme-author",
            author,
            author,
            &draft.author,
            |s| &mut s.screens.settings.theme_draft.author,
        ))
        .child(field(
            "settings-theme-version",
            version,
            version,
            &draft.version,
            |s| &mut s.screens.settings.theme_draft.version,
        ));
    let details = row()
        .w_full()
        .gap(space::S2)
        .items_center()
        .child(field(
            "settings-theme-description",
            description,
            description,
            &draft.description,
            |s| &mut s.screens.settings.theme_draft.description,
        ))
        .child(cancel)
        .child(save);
    col()
        .w_full()
        .mb(space::S3)
        .gap(space::S2)
        .child(names)
        .child(details)
}

fn themes(s: &State, t: &Theme, width: f32) -> El {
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
        .child(heading(t, tr("appearance.themes")).grow(1.))
        .child(
            Button::new(tr("appearance.create"))
                .icon(&icons::PALETTE)
                .disabled(s.theme_edits.saving)
                .build(t)
                .key("settings-theme-create")
                .help(tr("appearance.create_help"))
                .on_press(|s: &mut State, tx: &mut Tx| begin_edit(s, tx, None)),
        )
        .child(
            Button::new(tr("appearance.add"))
                .icon(&icons::PLUS)
                .disabled(s.theme_edits.saving)
                .build(t)
                .key("settings-theme-add")
                .help(tr("appearance.add_help"))
                .on_press(add),
        )
        .child(
            Segmented::new(
                "settings-mode",
                tr("appearance.mode"),
                &[tr("common.system"), tr("common.dark"), tr("common.light")],
                mode,
            )
            .large()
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
    if screen.editing_theme {
        body = body.child(theme_editor(s, t));
    }
    let entries = cards(s);
    let columns = ((width / 245.).floor() as usize).clamp(2, 4);
    let mut cards = col().key("settings-swatches").w_full().gap(space::S2);
    for (r, group) in entries.chunks(columns).enumerate() {
        let mut line = row()
            .key(format!("settings-swatches-{columns}-{r}"))
            .w_full()
            .gap(space::S2);
        for (j, &(def, choice)) in group.iter().enumerate() {
            let i = r * columns + j;
            let key = if i == s.themes.len() {
                "settings-swatch-custom".to_owned()
            } else {
                format!("settings-swatch-{i}")
            };
            line = line.child(theme_card(s, t, def, choice, &key));
        }
        for _ in group.len()..columns {
            line = line.child(el().flex_basis(0.).grow(1.));
        }
        cards = cards.child(line);
    }
    body.child(cards)
}

/// The listed themes plus any selected theme whose file is missing.
fn cards(s: &State) -> Vec<(&ThemeDef, Option<&ThemeChoice>)> {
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
    entries
}

fn theme_details(metadata: &ThemeMetadata) -> Vec<String> {
    let credit = metadata
        .author
        .as_ref()
        .map(|author| trf!("appearance.by", author));
    let version = metadata
        .version
        .as_ref()
        .map(|version| trf!("appearance.version", version));
    let byline = match (credit, version) {
        (Some(author), Some(version)) => Some(format!("{author} · {version}")),
        (author, version) => author.or(version),
    };
    byline
        .into_iter()
        .chain(metadata.description.clone())
        .collect()
}

/// One palette a television offers.
pub(super) struct Palette {
    card: String,
    variant: usize,
    pub name: String,
    pub detail: Option<String>,
    pub preview: Theme,
    pub on: bool,
}

/// The palettes for the brightness the window has now, one line each instead of the cards.
pub(super) fn palettes(s: &State) -> Vec<Palette> {
    let dark = s.appearance.mode.dark(s.system_dark.get());
    let mut out = Vec::new();
    for (def, choice) in cards(s) {
        let card = choice.map_or(def.name.as_str(), ThemeChoice::card);
        let details = theme_details(&def.metadata);
        let detail = (!details.is_empty()).then(|| details.join(" · "));
        let mut variants: Vec<_> = (0..def.variants.len())
            .filter(|&i| def.variants[i].dark() == dark)
            .collect();
        if variants.is_empty() {
            variants.push(def.index(dark, ""));
        }
        let several = variants.len() > 1;
        for index in variants {
            let variant = &def.variants[index];
            out.push(Palette {
                card: card.to_owned(),
                detail: detail.clone(),
                variant: index,
                name: if several {
                    format!("{} {}", def.name, variant.name)
                } else {
                    def.name.clone()
                },
                preview: theme::resolve(variant, dark, server_accent(s)),
                on: s.appearance.choice(dark).card() == card && s.appearance.index(dark) == index,
            });
        }
    }
    out
}

impl Palette {
    /// Uses the theme for light and dark, and this palette for the one the window has now.
    pub(super) fn pick(&self, s: &mut State) {
        let Some(choice) = card_choice(s, &self.card) else {
            return;
        };
        s.appearance.select_theme(choice.clone());
        if self.variant < choice.theme.variants.len() {
            s.appearance.select_variant(choice, self.variant);
        }
        s.screens.settings.hex.focused = false;
        sync_hex(s);
    }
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
            .h(98.)
            .pt(4.)
            .gap(gap)
            .center()
            .role("group")
            .label(def.name.clone());
        for (j, v) in chunk.iter().enumerate() {
            let index = 4 * r + j;
            let name = id.to_owned();
            let preview = theme::resolve(v, v.dark(), server_accent(s));
            let mode = if v.dark() {
                tr("common.dark")
            } else {
                tr("common.light")
            };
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
    let mut footer = row()
        .w_full()
        .pl(space::S3)
        .pr(space::S2)
        .pb(space::S2)
        .items_center()
        .gap(space::S1)
        .child(
            text(def.name.clone())
                .font(font::strong(font::LABEL_L))
                .color(t.fg)
                .shrink()
                .min_w(0.)
                .truncate()
                .help_when_truncated(def.name.clone()),
        );
    let details = theme_details(&def.metadata);
    if !details.is_empty() {
        card = card.description(details.join(", "));
        footer = footer.child(
            icon(&icons::INFO, space::S4)
                .key(format!("{key}-info"))
                .color(t.fg_2)
                .help(details.join("\n"))
                .a11y_hidden(),
        );
    }
    footer = footer.child(el().grow(1.));
    if s.theme_edits.files.contains_key(id) || s.theme_edits.pending(id) {
        let name = id.to_owned();
        footer = footer.child(
            IconButton::new(&icons::PENCIL, tr("appearance.rename"))
                .sm()
                .disabled(s.theme_edits.saving)
                .build(t)
                .key(format!("{key}-rename"))
                .on_press(move |s: &mut State, tx: &mut Tx| begin_edit(s, tx, Some(&name))),
        );
    }
    card.child(
        footer.child(
            IconButton::new(&icons::COPY, tr("appearance.duplicate"))
                .sm()
                .build(t)
                .key(format!("{key}-copy"))
                .on_press(move |s: &mut State, tx: &mut Tx| duplicate_card(s, tx, &copy)),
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
                    "appearance.your_colours",
                    variant = variant_name(&s.appearance.variant(t.dark).name),
                ),
            )
            .min_w(0.)
            .shrink()
            .truncate(),
        );
    if let Some(target) = reset_target(s) {
        head = head.child(
            Button::new(&trf!("appearance.reset", theme = target.name))
                .quiet()
                .sm()
                .icon(&icons::REFRESH)
                .build(t)
                .key("settings-reset")
                .on_press(|s: &mut State| reset(s)),
        );
    }

    let (source, accent_help) = match (seeds.accent, &s.server) {
        (Accent::Fixed(_), _) if listed(s) => (
            trf!(
                "appearance.accent_from",
                source = s.active_choice().theme.name
            ),
            tr("appearance.accent_help"),
        ),
        (Accent::Fixed(_), _) => (
            tr("appearance.accent_own").to_owned(),
            tr("appearance.accent_help"),
        ),
        (Accent::Server, Some(server)) if server.accent.is_some() => (
            trf!("appearance.accent_from", source = server.name),
            tr("appearance.accent_help"),
        ),
        (Accent::Server, Some(_)) => (
            tr("appearance.wheat").to_owned(),
            tr("appearance.wheat_server_help"),
        ),
        (Accent::Server, None) => (
            tr("appearance.wheat").to_owned(),
            tr("appearance.wheat_help"),
        ),
    };
    let well_label = trf!("appearance.accent_pick", hex = hex_of(accent));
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
                .font(font::LABEL_M)
                .color(t.fg_2)
                .shrink()
                .min_w(0.0),
        )
        .child(el().grow(1.0))
        .child(
            TextField::new(
                "settings-hex",
                tr("appearance.accent_hex"),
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
        SettingRow::new(tr("appearance.accent"))
            .help(accent_help)
            .label_width(Some(lw))
            .first()
            .build(t, accent_ctl),
    );
    if lw < 240.0 {
        accent_row = accent_row.min_h(74.);
    }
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
            Slider::new("settings-hue", tr("appearance.hue"), hue / 360.0)
                .track(Track::Hue)
                .step(1.0 / 72.0)
                .value_text(hue_text(hue))
                .on_change(|s: &mut State, v: f32, tx: &mut Tx| {
                    edit_seeds(s, tx, |seeds| seeds.hue = NeutralHue::Degrees(v * 360.0));
                })
                .build(t),
        ),
    );
    if !follows {
        hue_ctl = hue_ctl.child(
            Button::new(tr("appearance.hue_follow"))
                .quiet()
                .sm()
                .build(t)
                .key("settings-hue-follow")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    edit_seeds(s, tx, |seeds| seeds.hue = NeutralHue::Accent)
                }),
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
            Slider::new("settings-depth", tr("appearance.depth"), depth / DEPTH_MAX)
                .track(Track::Depth)
                .step(0.01 / DEPTH_MAX)
                .value_text(depth_text(depth))
                .on_change(|s: &mut State, v: f32, tx: &mut Tx| {
                    edit_seeds(s, tx, |seeds| {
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
                .child(
                    text(tr("appearance.depth_black"))
                        .font(font::quiet(font::LABEL_XS))
                        .color(t.fg_3),
                )
                .child(
                    text(tr("appearance.depth_dim"))
                        .font(font::quiet(font::LABEL_XS))
                        .color(t.fg_3),
                )
                .a11y_hidden(),
        );

    col()
        .key("settings-colours")
        .w_full()
        .child(head)
        .child(accent_row)
        .child(
            SettingRow::new(tr("appearance.hue"))
                .help(if follows {
                    tr("appearance.hue_following_help")
                } else {
                    tr("appearance.hue_help")
                })
                .label_width(Some(lw))
                .build(t, hue_ctl),
        )
        .child(
            SettingRow::new(tr("appearance.tint"))
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(
                        Slider::new("settings-tint", tr("appearance.tint"), tint / TINT_MAX)
                            .track(Track::Tint)
                            .step(0.001 / TINT_MAX)
                            .value_text(tint_text(tint))
                            .on_change(|s: &mut State, v: f32, tx: &mut Tx| {
                                edit_seeds(s, tx, |seeds| {
                                    seeds.tint = (v * TINT_MAX * 1000.0).round() / 1000.0;
                                });
                            })
                            .build(t),
                        value(t, tint_text(tint)),
                    ),
                ),
        )
        .children(t.dark.then(|| {
            SettingRow::new(tr("appearance.depth"))
                .label_width(Some(lw))
                .build(
                    t,
                    slider_ctl(depth_slider, value(t, depth_text(depth))).pb(6.0),
                )
        }))
}

fn switches(s: &State, t: &Theme) -> El {
    const ARTWORK: &str = later("appearance.artwork");
    const GRAIN: &str = later("appearance.grain");
    col()
        .w_full()
        .child(
            SettingRow::new(tr(ARTWORK))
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
                .help(tr("appearance.grain_help"))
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
    let (codes, names): (Vec<_>, Vec<_>) = std::iter::once(("", tr("common.system")))
        .chain(crate::i18n::languages())
        .unzip();
    let selected = codes
        .iter()
        .position(|code| *code == s.connection.language)
        .unwrap_or(0);
    SettingRow::new(tr("common.language"))
        .label_width(None)
        .build(
            t,
            Segmented::new("settings-language", tr("common.language"), &names, selected)
                .large()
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
        Some(dir) => trf!("appearance.files_help", folder = display_dir(&dir),),
        None => tr(MISSING_CONFIG_HELP).to_owned(),
    };
    let mut buttons = row()
        .w_full()
        .flex_wrap()
        .gap(space::S2)
        .mt(space::S3)
        .child(
            Button::new(tr("appearance.copy_code"))
                .sm()
                .icon(&icons::COPY)
                .build(t)
                .key("settings-copy")
                .on_press(copy_theme),
        )
        .child(
            Button::new(tr("appearance.open_folder"))
                .sm()
                .build(t)
                .key("settings-open-folder")
                .on_press(open_folder),
        );
    if matches!(seeds(s).accent, Accent::Fixed(_)) {
        buttons = buttons.child(el().grow(1.0)).child(
            Button::new(if s.server.is_some() {
                tr("appearance.follow_server")
            } else {
                tr("appearance.default_accent")
            })
            .quiet()
            .sm()
            .icon(&icons::REFRESH)
            .build(t)
            .key("settings-follow-server")
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.screens.settings.hex_error = None;
                edit_seeds(s, tx, |seeds| seeds.accent = Accent::Server);
            }),
        );
    }
    let mut body = col()
        .w_full()
        .child(heading(t, tr("appearance.file")).mb(space::S3))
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
        tr("appearance.file_problem").to_owned()
    } else {
        trf!("appearance.file_problems", count)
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
                .child(
                    text(name)
                        .font(font::num(font::strong(font::LABEL_S)))
                        .color(t.fg_2),
                )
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
        .label(tr("appearance.accents"));
    for (i, (name, color)) in choices.into_iter().enumerate() {
        let label = format!("{name}, {}", hex_of(color));
        let well = Well::new(color, &label)
            .selected(color.hex() == accent.hex())
            .build(t)
            .key(format!("settings-picker-well-{i}"))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.screens.settings.hex_error = None;
                if name == "Server" {
                    edit_seeds(s, tx, |seeds| seeds.accent = Accent::Server);
                } else {
                    edit_seeds(s, tx, |seeds| seeds.accent = Accent::Fixed(color));
                }
            });

        wells = wells.child(well);
    }
    let lch = Lch::of(accent);
    let hue_slider = Slider::new(
        "settings-picker-hue",
        tr("appearance.accent_hue"),
        lch.h / 360.0,
    )
    .track(Track::Hue)
    .step(1.0 / 72.0)
    .value_text(hue_text(lch.h))
    .on_change(|s: &mut State, v: f32, tx: &mut Tx| {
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
        edit_seeds(s, tx, |seeds| seeds.accent = Accent::Fixed(color));
    })
    .build(t);
    let content = col()
        .w(232.0)
        .gap(space::S3)
        .child(
            text(tr("appearance.accent"))
                .font(font::strong(font::LABEL_S))
                .color(t.fg),
        )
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
        tr("appearance.accent_colour"),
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
