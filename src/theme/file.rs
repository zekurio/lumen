//! Theme files: TOML in `~/.config/lumen/themes`, read at start and again when they change.
//!
//! Each named variant has a mode, four seeds and optional role colours.
//! A legacy file with one palette at the top level is also accepted.
//!
//! ```toml
//! name = "Server"
//! [[variants]]
//! name = "Midnight"
//! mode = "dark"
//! accent = "server"
//! neutral = { hue = "accent", tint = 0.008 }
//! depth = 0.150
//!
//! [variants.roles]
//! danger = "#ff8a70"
//! ```
//!
//! Missing seed values fall back to [`Seeds::default`]. A key Lumen does
//! not know is an error, so a typo never silently does nothing.
//!
//! The Appearance settings live next to the themes folder in `appearance.toml`. That file keeps
//! a copy of the chosen theme, so a theme edited with the sliders survives a restart.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rune::Color;
use toml::{Table, Value};

use super::{
    Accent, DEPTH_MAX, Mode, NeutralHue, Scheme, Seeds, TINT_MAX, Theme, ThemeDef, Variant,
};
use crate::app::{Appearance, ThemeChoice};
use crate::i18n::{tr, trf};

/// Why a theme file was not read. The message is one sentence a user can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Error(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The keys a theme file may have, in the order [`to_toml`] writes them.
const KEYS: &[&str] = &["name", "mode", "accent", "neutral", "depth", "roles"];
const NEUTRAL_KEYS: &[&str] = &["hue", "tint"];

/// The colours a value may be.
fn colour_help() -> String {
    trf!(
        "themes.allowed_colour",
        first = "\"#ef4444\", \"#e44\"",
        last = "\"oklch(0.87 0.105 92)\"",
    )
}

fn accent_help() -> String {
    trf!("themes.allowed_accent", colour = colour_help())
}

/// Reads one theme file.
pub fn parse(source: &str) -> Result<ThemeDef, Error> {
    parse_table(&parse_toml(source)?)
}

fn parse_toml(source: &str) -> Result<Table, Error> {
    source.parse::<Table>().map_err(|error| {
        let line = error.span().map(|span| {
            1 + source.as_bytes()[..span.start.min(source.len())]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
        });
        let reason = error.message().trim().trim_end_matches('.');
        match line {
            Some(line) => Error::new(trf!("themes.bad_line", line, reason)),
            None => Error::new(trf!("themes.bad_toml", reason)),
        }
    })
}

fn parse_table(table: &Table) -> Result<ThemeDef, Error> {
    if let Some(value) = table.get("variants") {
        unknown_keys(table, &["name", "variants"], tr("themes.family"))?;
        let name = parse_name(table)?;
        let entries = value
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| Error::new(tr("themes.no_variants")))?;
        let mut variants: Vec<Variant> = Vec::new();
        for (i, entry) in entries.iter().enumerate() {
            let item = entry
                .as_table()
                .ok_or_else(|| Error::new(tr("themes.variant_table")))?;
            if !item.contains_key("mode") {
                return Err(Error::new(trf!("themes.variant_mode", number = i + 1)));
            }
            let v = parse_variant(item)
                .map_err(|e| Error::new(trf!("themes.variant_error", number = i + 1, error = e)))?;
            if variants
                .iter()
                .any(|other| other.name.eq_ignore_ascii_case(&v.name))
            {
                return Err(Error::new(trf!("themes.variant_twice", name = v.name)));
            }
            variants.push(v);
        }
        Ok(ThemeDef { name, variants })
    } else {
        let mut v = parse_variant(table)?;
        let name = std::mem::take(&mut v.name);
        v.name = if v.dark() { "Dark" } else { "Light" }.into();
        let variants = if table.contains_key("mode") {
            vec![v]
        } else {
            vec![
                v.clone(),
                Variant {
                    name: "Dark".into(),
                    scheme: Scheme::Dark,
                    ..v
                },
            ]
        };
        Ok(ThemeDef { name, variants })
    }
}

fn parse_name(table: &Table) -> Result<String, Error> {
    Ok(match table.get("name") {
        None => {
            return Err(Error::new(tr("themes.no_name")));
        }
        Some(Value::String(name)) if !name.trim().is_empty() => name.trim().to_owned(),
        Some(value) => {
            return Err(wrong("name", value, tr("themes.allowed_name")));
        }
    })
}

fn parse_variant(table: &Table) -> Result<Variant, Error> {
    unknown_keys(table, KEYS, tr("themes.theme"))?;
    let name = parse_name(table)?;
    let scheme = match table.get("mode") {
        None => Scheme::Light,
        Some(Value::String(mode)) if mode == "dark" => Scheme::Dark,
        Some(Value::String(mode)) if mode == "light" => Scheme::Light,
        Some(value) => return Err(wrong("mode", value, tr("themes.allowed_mode"))),
    };
    let mut seeds = Seeds::default();
    if let Some(value) = table.get("accent") {
        seeds.accent = match value {
            Value::String(text) if text.trim().eq_ignore_ascii_case("server") => Accent::Server,
            Value::String(text) => match colour(text) {
                Some(color) => Accent::Fixed(color),
                None => {
                    return Err(wrong("accent", value, &accent_help()));
                }
            },
            _ => {
                return Err(wrong("accent", value, &accent_help()));
            }
        };
    }
    if let Some(value) = table.get("neutral") {
        let Value::Table(neutral) = value else {
            return Err(wrong(
                "neutral",
                value,
                &trf!(
                    "themes.allowed_neutral",
                    example = "{ hue = \"accent\", tint = 0.008 }"
                ),
            ));
        };
        unknown_keys(neutral, NEUTRAL_KEYS, "neutral")?;
        if let Some(value) = neutral.get("hue") {
            seeds.hue = match value {
                Value::String(text) if text == "accent" => NeutralHue::Accent,
                _ => match number(value).filter(|hue| (0.0..=360.0).contains(hue)) {
                    Some(hue) => NeutralHue::Degrees(hue as f32),
                    None => {
                        return Err(wrong("neutral.hue", value, tr("themes.allowed_hue")));
                    }
                },
            };
        }
        if let Some(value) = neutral.get("tint") {
            seeds.tint = ranged("neutral.tint", value, TINT_MAX)?;
        }
    }
    if let Some(value) = table.get("depth") {
        seeds.depth = ranged("depth", value, DEPTH_MAX)?;
    }
    let mut pins = Vec::new();
    if let Some(value) = table.get("roles") {
        let Value::Table(roles) = value else {
            return Err(wrong("roles", value, tr("themes.allowed_roles")));
        };
        // Older theme files may override the three shades of the previous mark.
        let mut roles = roles.clone();
        for n in 1..=3 {
            if let Some(value) = roles.remove(&format!("ear-{n}")) {
                roles.entry(format!("beam-{n}")).or_insert(value);
            }
        }
        unknown_keys(&roles, Theme::ROLES, "roles")?;
        for role in Theme::ROLES {
            let Some(value) = roles.get(*role) else {
                continue;
            };
            match value.as_str().and_then(colour) {
                Some(color) => pins.push(((*role).to_owned(), color)),
                None => return Err(wrong(&format!("roles.{role}"), value, &colour_help())),
            }
        }
    }
    Ok(Variant {
        name,
        scheme,
        seeds,
        pins,
    })
}

fn unknown_keys(table: &Table, known: &[&str], owner: &str) -> Result<(), Error> {
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        None => Ok(()),
        Some(key) => Err(Error::new(trf!(
            "themes.unknown_key",
            owner,
            key,
            keys = and_list(known),
        ))),
    }
}

fn and_list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => trf!("common.and", first = rest.join(", "), last),
    }
}

fn wrong(key: &str, value: &Value, allowed: &str) -> Error {
    Error::new(trf!(
        "themes.wrong_value",
        key,
        value = value.to_string().trim(),
        allowed,
    ))
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(x) if x.is_finite() => Some(*x),
        Value::Integer(x) => Some(*x as f64),
        _ => None,
    }
}

fn ranged(key: &str, value: &Value, max: f32) -> Result<f32, Error> {
    // A tolerance so a value written with fewer digits than the limit still passes.
    match number(value).filter(|x| (0.0..=f64::from(max) + 1e-9).contains(x)) {
        Some(x) => Ok((x as f32).min(max)),
        None => Err(wrong(
            key,
            value,
            &trf!("themes.allowed_range", max = short(max)),
        )),
    }
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa` or `oklch(L C H)`, with an optional `/ alpha` and `L` as a
/// fraction or a percentage.
fn colour(text: &str) -> Option<Color> {
    let text = text.trim();
    if text.starts_with('#') {
        return rune::hex(text);
    }
    let inner = text
        .strip_prefix("oklch(")
        .or_else(|| text.strip_prefix("OKLCH("))?
        .strip_suffix(')')?;
    let (channels, alpha) = match inner.split_once('/') {
        Some((channels, alpha)) => (channels, Some(alpha.trim())),
        None => (inner, None),
    };
    let parts: Vec<&str> = channels.split_whitespace().collect();
    let [l, c, h] = parts[..] else {
        return None;
    };
    let l = match l.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok()? / 100.0,
        None => l.parse::<f32>().ok()?,
    };
    let c = c.parse::<f32>().ok()?;
    let h = h.strip_suffix("deg").unwrap_or(h).parse::<f32>().ok()?;
    let a = match alpha {
        None => 1.0,
        Some(a) => match a.strip_suffix('%') {
            Some(percent) => percent.parse::<f32>().ok()? / 100.0,
            None => a.parse::<f32>().ok()?,
        },
    };
    let ok = (0.0..=1.0).contains(&l)
        && (0.0..=0.5).contains(&c)
        && h.is_finite()
        && (0.0..=1.0).contains(&a);
    ok.then(|| rune::oklch(l, c, h).alpha(a))
}

/// The theme as a theme file. What "Copy theme code" puts on the clipboard.
pub fn to_toml(def: &ThemeDef) -> String {
    let mut out = String::new();
    write_def(&mut out, def, "");
    out
}

fn write_def(out: &mut String, def: &ThemeDef, prefix: &str) {
    out.push_str(&format!("name = {}\n", quote(&def.name)));
    for variant in &def.variants {
        out.push_str(&format!("\n[[{prefix}variants]]\n"));
        write_variant(out, variant, prefix);
    }
}

fn write_variant(out: &mut String, def: &Variant, prefix: &str) {
    let seeds = &def.seeds;
    out.push_str(&format!("name = {}\n", quote(&def.name)));
    match def.scheme {
        Scheme::Dark => out.push_str("mode = \"dark\"\n"),
        Scheme::Light => out.push_str("mode = \"light\"\n"),
    }
    let accent = match seeds.accent {
        Accent::Server => "server".to_owned(),
        Accent::Fixed(color) => hex(color),
    };
    out.push_str(&format!("accent = \"{accent}\"\n"));
    let hue = match seeds.hue {
        NeutralHue::Accent => "\"accent\"".to_owned(),
        NeutralHue::Degrees(hue) => short(hue),
    };
    out.push_str(&format!(
        "neutral = {{ hue = {hue}, tint = {} }}\n",
        short(seeds.tint)
    ));
    out.push_str(&format!("depth = {}\n", short(seeds.depth)));
    if !def.pins.is_empty() {
        out.push_str(&format!("\n[{prefix}variants.roles]\n"));
        for role in Theme::ROLES {
            if let Some((_, color)) = def.pins.iter().rev().find(|(name, _)| name == role) {
                out.push_str(&format!("{role} = \"{}\"\n", hex(*color)));
            }
        }
    }
}

fn quote(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// `#rrggbb`, with alpha only when the colour has some.
fn hex(color: Color) -> String {
    let hex = color.hex();
    if hex.ends_with("ff") {
        hex[..7].to_owned()
    } else {
        hex
    }
}

/// A number with at most four decimals and no trailing zeros.
fn short(x: f32) -> String {
    let text = format!("{x:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// The themes folder inside [`config_dir`].
pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("themes"))
}

/// Resolves Lumen's configuration directory:
/// - On Windows: `%APPDATA%\lumen`, falling back to `%USERPROFILE%\AppData\Roaming\lumen`.
/// - On Unix: `$XDG_CONFIG_HOME/lumen` when `XDG_CONFIG_HOME` is explicitly set to an absolute path.
/// - On macOS: `~/Library/Application Support/dev.zekurio.Lumen`, falling back to an existing
///   `~/.config/lumen` directory so prior dev setups keep working until migrated.
/// - Elsewhere: `~/.config/lumen`.
pub(crate) fn config_dir() -> Option<PathBuf> {
    let absolute = |var: &str| {
        std::env::var_os(var)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    #[cfg(target_os = "windows")]
    {
        config_dir_windows(absolute("APPDATA"), absolute("USERPROFILE"))
    }
    #[cfg(not(target_os = "windows"))]
    resolve_config_dir(
        absolute("XDG_CONFIG_HOME"),
        absolute("HOME"),
        cfg!(target_os = "macos"),
    )
}

#[cfg(any(not(target_os = "windows"), test))]
fn resolve_config_dir(
    xdg_config_home: Option<PathBuf>,
    home: Option<PathBuf>,
    macos: bool,
) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home {
        return Some(xdg.join("lumen"));
    }
    let home = home?;
    if macos {
        let app_support = home
            .join("Library")
            .join("Application Support")
            .join(crate::ID);
        let legacy = home.join(".config").join("lumen");
        if !app_support.exists() && legacy.is_dir() {
            return Some(legacy);
        }
        return Some(app_support);
    }
    Some(home.join(".config").join("lumen"))
}

#[cfg(any(target_os = "windows", test))]
fn config_dir_windows(appdata: Option<PathBuf>, userprofile: Option<PathBuf>) -> Option<PathBuf> {
    appdata
        .or_else(|| userprofile.map(|home| home.join("AppData").join("Roaming")))
        .map(|dir| dir.join("lumen"))
}

/// Only the real desktop launch imports preferences. Headless scenes may
/// display the settings path, but must never copy or save anything.
pub(crate) fn import_preferences() {
    if let Some(dir) = config_dir()
        && let Err(error) = import_previous(&dir)
    {
        eprintln!("lumen: could not import previous preferences: {error}");
    }
}

/// Publish all known preferences together. Leave the old directory untouched
/// and never merge stale settings into an existing installation.
fn import_previous(dest: &Path) -> io::Result<()> {
    let source = dest.with_file_name("korn");
    if dest.try_exists()? || !source.is_dir() {
        return Ok(());
    }

    let stage = dest.with_file_name(format!(".lumen-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&stage)?;
    let result = (|| {
        for name in ["appearance.toml", "connection.toml"] {
            let from = source.join(name);
            if from.try_exists()? {
                std::fs::copy(from, stage.join(name))?;
            }
        }
        let themes = stage.join("themes");
        for file in theme_files(&source.join("themes")) {
            std::fs::create_dir_all(&themes)?;
            std::fs::copy(&file, themes.join(file.file_name().unwrap()))?;
        }
        std::fs::rename(&stage, dest)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&stage);
    }
    result
}

/// The theme files of one folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    /// The themes that read cleanly, sorted by file name.
    pub themes: Vec<ThemeDef>,
    /// The files that did not, and why.
    pub problems: Vec<Problem>,
}

/// A theme file Lumen could not use.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub path: PathBuf,
    pub message: String,
}

/// The `*.toml` files of `dir`, sorted by file name. Hidden files are skipped.
fn theme_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let toml = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
            toml && !name.starts_with('.') && path.is_file()
        })
        .collect();
    files.sort();
    files
}

/// Reads every theme file in `dir`. A missing folder gives an empty result. A theme whose name
/// a preset or an earlier file already uses is reported and left out.
pub fn load_dir(dir: &Path) -> Loaded {
    let presets = super::presets();
    let mut loaded = Loaded::default();
    let mut owners: Vec<(String, PathBuf)> = Vec::new();
    for path in theme_files(dir) {
        let def = std::fs::read(&path)
            .map_err(|error| Error::new(trf!("themes.unreadable", error)))
            .and_then(|bytes| {
                String::from_utf8(bytes).map_err(|_| Error::new(tr("themes.not_utf8")))
            })
            .and_then(|source| parse(&source));
        let def = match def {
            Ok(def) => def,
            Err(error) => {
                loaded.problems.push(Problem {
                    path,
                    message: error.0,
                });
                continue;
            }
        };
        let clash = if def.name.eq_ignore_ascii_case(super::OWN_THEME) {
            Some(trf!("themes.name_own", name = def.name))
        } else if presets
            .iter()
            .any(|preset| preset.name.eq_ignore_ascii_case(&def.name))
        {
            Some(trf!("themes.name_preset", name = def.name))
        } else {
            owners
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(&def.name))
                .map(|(_, other)| {
                    trf!(
                        "themes.name_used",
                        name = def.name,
                        file = other.file_name().unwrap_or_default().to_string_lossy(),
                    )
                })
        };
        match clash {
            Some(message) => loaded.problems.push(Problem { path, message }),
            None => {
                owners.push((def.name.clone(), path));
                loaded.themes.push(def);
            }
        }
    }
    loaded
}

/// What a scan saw of one file.
type Stamp = (PathBuf, Option<SystemTime>, u64);

fn stamps(dir: &Path) -> Vec<Stamp> {
    theme_files(dir)
        .into_iter()
        .map(|path| {
            let meta = std::fs::metadata(&path).ok();
            let modified = meta.as_ref().and_then(|meta| meta.modified().ok());
            let len = meta.map_or(0, |meta| meta.len());
            (path, modified, len)
        })
        .collect()
}

/// Watches the themes folder by looking at it at most once a second.
#[derive(Debug)]
pub struct Watch {
    dir: PathBuf,
    seen: Vec<Stamp>,
    /// The language the problems were written in. Another one reads the folder again.
    language: &'static str,
    last: Option<f64>,
    background: Option<std::sync::Arc<std::sync::Mutex<Option<Loaded>>>>,
}

impl Watch {
    /// Seconds between two looks at the folder.
    pub const INTERVAL: f64 = 1.0;

    /// Starts watching `dir` as it is now. Read it with [`load_dir`] alongside.
    pub fn new(dir: PathBuf) -> Watch {
        let seen = stamps(&dir);
        Watch {
            dir,
            seen,
            language: crate::i18n::code(),
            last: None,
            background: None,
        }
    }

    /// Moves directory polling onto a background thread so the UI thread does zero
    /// filesystem I/O and stays completely asleep at rest until a file actually changes.
    pub fn start_background(&mut self, wake: rune::Waker) {
        if self.background.is_some() {
            return;
        }
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let dir = self.dir.clone();
        let mut seen = (self.language, self.seen.clone());
        let out = slot.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let next = (crate::i18n::code(), stamps(&dir));
                if next != seen {
                    seen = next;
                    let loaded = load_dir(&dir);
                    *out.lock().unwrap() = Some(loaded);
                    wake();
                }
            }
        });
        self.background = Some(slot);
    }

    /// True once polling has been moved onto a background thread.
    pub fn is_background(&self) -> bool {
        self.background.is_some()
    }

    /// When the next look is due, on the same clock as `now` in [`Watch::poll`].
    pub fn due(&self) -> f64 {
        self.last.map_or(0.0, |last| last + Self::INTERVAL)
    }

    /// The folder read again when a file came, went or changed since the last look. `now` is
    /// seconds on a monotonic clock.
    pub fn poll(&mut self, now: f64) -> Option<Loaded> {
        if let Some(slot) = &self.background {
            return slot.lock().unwrap().take();
        }
        if self
            .last
            .is_some_and(|last| now - last < Self::INTERVAL && now >= last)
        {
            return None;
        }
        self.last = Some(now);
        let seen = stamps(&self.dir);
        let language = crate::i18n::code();
        if seen == self.seen && language == self.language {
            return None;
        }
        self.seen = seen;
        self.language = language;
        Some(load_dir(&self.dir))
    }
}

/// `appearance.toml`, next to the themes folder.
pub fn appearance_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("appearance.toml"))
}

/// The saved Appearance settings. `themes` are the themes Lumen knows. The copy of the theme in
/// the file wins, so edits made with the sliders survive; the theme of that name stands in when
/// the copy is missing or broken. None when the file is missing or is not TOML. A key with a
/// bad value keeps its default.
pub fn load_appearance(path: &Path, themes: &[ThemeDef]) -> Option<Appearance> {
    let source = std::fs::read_to_string(path).ok()?;
    let table = source.parse::<Table>().ok()?;
    let mut appearance = Appearance::default();
    match table.get("mode").and_then(Value::as_str) {
        Some("system") => appearance.mode = Mode::System,
        Some("dark") => appearance.mode = Mode::Dark,
        Some("light") => appearance.mode = Mode::Light,
        _ => {}
    }
    if let Some(on) = table.get("tint_with_artwork").and_then(Value::as_bool) {
        appearance.tint_with_artwork = on;
    }
    if let Some(on) = table.get("grain").and_then(Value::as_bool) {
        appearance.grain = on;
    }
    if let Some(Value::Table(theme)) = table.get("theme") {
        let named = theme.get("name").and_then(Value::as_str).and_then(|name| {
            themes
                .iter()
                .find(|def| def.name.eq_ignore_ascii_case(name.trim()))
        });
        // Old appearances kept one palette under a standalone preset name.
        if !theme.contains_key("variants")
            && let Some((family, variant)) = theme
                .get("name")
                .and_then(Value::as_str)
                .and_then(super::legacy_variant)
            && let Some(def) = themes.iter().find(|def| def.name == family)
            && let Some(v) = def.variants.iter().find(|v| v.name == variant)
        {
            appearance.primary.theme = def.clone();
            appearance.variants[v.dark() as usize] = v.name.clone();
        } else {
            match (parse_table(theme), named) {
                (Ok(def), _) => appearance.primary.theme = def,
                (Err(_), Some(def)) => appearance.primary.theme = def.clone(),
                (Err(_), None) => {}
            }
        }
    }
    appearance.primary.base = table.get("base").and_then(Value::as_str).map(str::to_owned);
    if let Some(Value::Table(light)) = table.get("light_theme")
        && let Ok(theme) = parse_table(light)
    {
        appearance.light_override = Some(ThemeChoice {
            theme,
            base: table
                .get("light_base")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
    for (i, key) in ["light_variant", "dark_variant"].iter().enumerate() {
        if let Some(name) = table.get(*key).and_then(Value::as_str) {
            appearance.variants[i] = name.into();
        }
    }
    Some(appearance)
}

/// Saves the Appearance settings. Writes a temporary file and renames it over the old one, so a
/// crash never leaves half a file. Creates the folder.
pub fn save_appearance(path: &Path, appearance: &Appearance) -> io::Result<()> {
    let mode = match appearance.mode {
        Mode::System => "system",
        Mode::Dark => "dark",
        Mode::Light => "light",
    };
    let mut out = format!(
        "# Lumen's Appearance settings. Lumen rewrites this file when they change.\n\
         mode = \"{mode}\"\n\
         {}{}light_variant = {}\n\
         dark_variant = {}\n\
         tint_with_artwork = {}\n\
         grain = {}\n\n\
         # The theme in use, as it was on screen.\n\
         [theme]\n",
        appearance
            .primary
            .base
            .as_deref()
            .map_or_else(String::new, |name| format!("base = {}\n", quote(name))),
        appearance
            .light_override
            .as_ref()
            .and_then(|light| light.base.as_deref())
            .map_or_else(String::new, |name| format!(
                "light_base = {}\n",
                quote(name)
            )),
        quote(&appearance.variants[0]),
        quote(&appearance.variants[1]),
        appearance.tint_with_artwork,
        appearance.grain
    );
    write_def(&mut out, &appearance.primary.theme, "theme.");
    if let Some(light) = &appearance.light_override {
        out.push_str("\n[light_theme]\n");
        write_def(&mut out, &light.theme, "light_theme.");
    }
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, out)
        .and_then(|()| std::fs::rename(&temp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })
}

/// Install a validated palette without replacing any file. Keep the display
/// name out of the path, including when it comes from an imported file.
pub fn install(dir: &Path, def: &ThemeDef) -> Result<(), Error> {
    use std::io::Write;
    let used = |other: &ThemeDef| other.name.eq_ignore_ascii_case(&def.name);
    if def.name.trim().is_empty()
        || def.name.eq_ignore_ascii_case(super::OWN_THEME)
        || super::presets().iter().any(used)
        || load_dir(dir).themes.iter().any(used)
    {
        return Err(Error::new(tr("themes.name_taken")));
    }
    let save = || -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let slug: String = def
            .name
            .chars()
            .take(64)
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let data = to_toml(def);
        for i in 0.. {
            let path = dir.join(if i == 0 {
                format!("theme-{slug}.toml")
            } else {
                format!("theme-{slug}-{i}.toml")
            });
            match std::fs::File::create_new(&path) {
                Ok(mut file) => {
                    return file.write_all(data.as_bytes()).inspect_err(|_| {
                        let _ = std::fs::remove_file(&path);
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    };
    save().map_err(|e| Error::new(trf!("themes.save_failed", error = e)))
}

/// Creates `dir` and writes a commented `example.toml` into it, unless it already holds a theme
/// file. "Open themes folder" calls this first.
pub fn write_example(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    if !theme_files(dir).is_empty() {
        return Ok(());
    }
    std::fs::write(dir.join("example.toml"), example())
}

fn example() -> String {
    let mut roles = String::new();
    let mut line = String::from("#");
    for role in Theme::ROLES {
        if line.len() + role.len() > 90 {
            roles.push_str(&line);
            roles.push('\n');
            line = String::from("#");
        }
        line.push(' ');
        line.push_str(role);
    }
    roles.push_str(&line);
    format!(
        r##"# A Lumen theme. Copy this file, change the name and the values, and save it. Lumen reads
# every .toml file in this folder and picks up changes while it runs. Each variant needs a
# unique name and a mode. Colours only apply to the variant they belong to.

# The name in the theme list. It must differ from the built-in themes and from other files.
name = "Example"

[[variants]]
name = "Day"
mode = "light"
accent = "#3653a3"

[[variants]]
name = "Night"
mode = "dark"

# The accent. "server" follows the colour of the server you are signed in to. A colour can be
# written "#3b82f6", "#38f", "#3b82f6cc" or "oklch(0.70 0.15 268)".
accent = "oklch(0.70 0.15 268)"

# The greys. hue is the hue they lean towards: "accent" for the accent's own hue, or degrees
# from 0 to 360. tint is how much of it they carry, from 0 for pure grey to 0.03.
neutral = {{ hue = "accent", tint = 0.012 }}

# How light the window is in dark mode, from 0 for black to 0.25. Light mode ignores it.
depth = 0.15

# Optional. Set single colours by hand. They win over the ones Lumen derives. The roles are:
{roles}
[variants.roles]
danger = "#ff8a70"
"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn hex8(color: Color) -> String {
        color.hex()
    }

    /// Compares two themes with colours rounded to 8 bits.
    fn same(a: &ThemeDef, b: &ThemeDef) -> bool {
        let accent = |s: &Seeds| match s.accent {
            Accent::Server => None,
            Accent::Fixed(c) => Some(hex8(c)),
        };
        let pins = |d: &Variant| {
            d.pins
                .iter()
                .map(|(n, c)| (n.clone(), hex8(*c)))
                .collect::<Vec<_>>()
        };
        a.name == b.name
            && a.variants.len() == b.variants.len()
            && a.variants.iter().zip(&b.variants).all(|(a, b)| {
                a.name == b.name
                    && a.scheme == b.scheme
                    && accent(&a.seeds) == accent(&b.seeds)
                    && a.seeds.hue == b.seeds.hue
                    && a.seeds.tint == b.seeds.tint
                    && a.seeds.depth == b.seeds.depth
                    && pins(a) == pins(b)
            })
    }

    /// A folder under the system temp dir that is removed when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "lumen-themefile-{}-{label}-{n}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn first_launch_imports_only_preferences_and_never_resurrects_a_signed_out_session() {
        use std::fs;
        let home = TempDir::new("migration");
        let old = home.0.join("korn");
        let new = home.0.join("lumen");
        import_previous(&new).unwrap();
        assert!(!new.exists());

        fs::create_dir_all(old.join("themes")).unwrap();
        fs::write(old.join("themes/custom.toml"), "name = 'Orion'").unwrap();
        fs::write(old.join("themes/.hidden.toml"), "ignored").unwrap();
        fs::write(old.join("appearance.toml"), "mode = 'light'").unwrap();
        fs::write(old.join("connection.toml"), "device = 'desktop'").unwrap();
        fs::write(old.join("unrelated"), "ignored").unwrap();
        import_previous(&new).unwrap();
        assert_eq!(
            fs::read_to_string(new.join("appearance.toml")).unwrap(),
            "mode = 'light'"
        );
        assert_eq!(
            fs::read_to_string(new.join("connection.toml")).unwrap(),
            "device = 'desktop'"
        );
        assert_eq!(load_dir(&new.join("themes")).themes[0].name, "Orion");
        assert!(!new.join("themes/.hidden.toml").exists());
        assert!(!new.join("unrelated").exists());

        fs::write(new.join("connection.toml"), "signed_out = true").unwrap();
        import_previous(&new).unwrap();
        assert_eq!(
            fs::read_to_string(new.join("connection.toml")).unwrap(),
            "signed_out = true"
        );
        assert_eq!(
            fs::read_to_string(old.join("connection.toml")).unwrap(),
            "device = 'desktop'"
        );
    }

    fn err(source: &str) -> String {
        parse(source).expect_err(source).0
    }

    #[test]
    fn old_theme_overrides_follow_the_new_mark_and_explicit_beams_take_priority() {
        let def = parse(
            "name = 'Orion'\n[roles]\near-1 = '#ff6900'\near-2 = '#444444'\nbeam-2 = '#112233'",
        )
        .unwrap();
        let exported = to_toml(&def);
        assert!(exported.contains("beam-1") && exported.contains("beam-2"));
        assert!(!exported.contains("ear-") && !exported.contains("444444"));
        assert!(same(&def, &parse(&exported).unwrap()));
    }

    #[test]
    fn every_preset_round_trips() {
        for def in super::super::presets() {
            let text = to_toml(&def);
            let back = parse(&text).unwrap_or_else(|e| panic!("{}: {e}\n{text}", def.name));
            assert!(same(&def, &back), "{}:\n{text}\n{back:?}", def.name);
            assert_eq!(to_toml(&back), text, "stable");
        }
    }

    #[test]
    fn a_preset_exports_both_palettes() {
        let text = to_toml(&super::super::presets()[2]);
        assert_eq!(text.matches("[[variants]]").count(), 2);
        assert!(text.contains("mode = \"light\"") && text.contains("mode = \"dark\""));
        assert_eq!(text.matches("hue = 262").count(), 2);
    }

    #[test]
    fn the_settled_example_parses() {
        let source = r##"
name = "Server"
mode = "dark"                                  # optional
accent = "server"
neutral = { hue = "accent", tint = 0.008 }
depth = 0.150

[roles]
danger = "#ff8a70"
"##;
        let def = parse(source).unwrap();
        assert_eq!(
            def,
            ThemeDef {
                name: "Server".into(),
                variants: vec![Variant {
                    name: "Dark".into(),
                    scheme: Scheme::Dark,
                    seeds: Seeds::default(),
                    pins: vec![("danger".into(), rune::hex("#ff8a70").unwrap())],
                }],
            }
        );
        assert!(same(&parse(&to_toml(&def)).unwrap(), &def));
    }

    /// The file README.md shows. Change both together.
    #[test]
    fn the_readme_example_parses() {
        let source = r##"
name = "Heide"
mode = "dark"
accent = "#b06ab3"
neutral = { hue = "accent", tint = 0.008 }
depth = 0.150
"##;
        let def = parse(source).unwrap();
        assert_eq!(def.name, "Heide");
        assert_eq!(def.variants[0].scheme, Scheme::Dark);
        assert_eq!(
            def.variants[0].seeds.accent,
            Accent::Fixed(rune::hex("#b06ab3").unwrap())
        );
    }

    #[test]
    fn only_the_name_is_required() {
        let def = parse("name = \"  Mine  \"").unwrap();
        assert_eq!(def, ThemeDef::new("Mine", Seeds::default()));
        let def = parse("name = \"Mine\"\nneutral = { hue = 200 }\ndepth = 0").unwrap();
        assert_eq!(def.variants[0].seeds.hue, NeutralHue::Degrees(200.0));
        assert_eq!(def.variants[0].seeds.tint, Seeds::default().tint);
        assert_eq!(def.variants[0].seeds.depth, 0.0);
        let table = parse("name = \"T\"\n[neutral]\nhue = 12.5\ntint = 0.03").unwrap();
        assert_eq!(table.variants[0].seeds.hue, NeutralHue::Degrees(12.5));
        assert_eq!(table.variants[0].seeds.tint, TINT_MAX);
    }

    #[test]
    fn every_colour_syntax_reads() {
        let accent = |value: &str| {
            let def = parse(&format!("name = \"T\"\naccent = \"{value}\"")).unwrap();
            match def.variants[0].seeds.accent {
                Accent::Fixed(c) => c.hex(),
                Accent::Server => "server".into(),
            }
        };
        assert_eq!(accent("#ef4444"), "#ef4444ff");
        assert_eq!(accent("#EF4444"), "#ef4444ff");
        assert_eq!(accent("#e44"), "#ee4444ff");
        assert_eq!(accent("#ef444480"), "#ef444480");
        assert_eq!(accent("server"), "server");
        assert_eq!(accent("Server"), "server");
        let wheat = super::super::WEIZEN.color().hex();
        assert_eq!(accent("oklch(0.87 0.105 92)"), wheat);
        assert_eq!(accent("oklch(87% 0.105 92deg)"), wheat);
        assert_eq!(accent(" oklch( 0.87  0.105 92 ) "), wheat);
        assert_eq!(
            accent("oklch(0.87 0.105 92 / 0.5)"),
            super::super::WEIZEN.color().alpha(0.5).hex()
        );
        assert_eq!(
            accent("oklch(0.87 0.105 92 / 50%)"),
            super::super::WEIZEN.color().alpha(0.5).hex()
        );
        let pin = parse("name = \"T\"\n[roles]\nscrim = \"#00000080\"").unwrap();
        assert_eq!(pin.variants[0].pins[0].1.hex(), "#00000080");
        assert!(to_toml(&pin).contains("scrim = \"#00000080\""));
    }

    #[test]
    fn every_error_says_what_is_allowed() {
        assert_eq!(
            err("mode = \"dark\""),
            "The theme has no name. Add a line such as name = \"My theme\"."
        );
        assert_eq!(
            err("name = \"\""),
            "name is \"\", but it must be a word in quotes, such as \"My theme\"."
        );
        assert_eq!(
            err("name = 3"),
            "name is 3, but it must be a word in quotes, such as \"My theme\"."
        );
        assert_eq!(
            err("name = \"T\"\nmode = \"dusk\""),
            "mode is \"dusk\", but it must be \"dark\" or \"light\"."
        );
        let colours = "\"#ef4444\", \"#e44\" or \"oklch(0.87 0.105 92)\"";
        assert_eq!(
            err("name = \"T\"\naccent = \"blue\""),
            format!("accent is \"blue\", but it must be \"server\" or a colour such as {colours}.")
        );
        assert_eq!(
            err("name = \"T\"\naccent = \"#ef44\""),
            format!(
                "accent is \"#ef44\", but it must be \"server\" or a colour such as {colours}."
            )
        );
        assert!(err("name = \"T\"\naccent = \"oklch(1.2 0.1 20)\"").starts_with("accent is"));
        assert!(err("name = \"T\"\naccent = 5").starts_with("accent is 5, but"));
        assert_eq!(
            err("name = \"T\"\nneutral = \"warm\""),
            "neutral is \"warm\", but it must be a table such as { hue = \"accent\", tint = 0.008 }."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { hue = 400 }"),
            "neutral.hue is 400, but it must be \"accent\" or a number of degrees from 0 to 360."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { hue = \"red\" }"),
            "neutral.hue is \"red\", but it must be \"accent\" or a number of degrees from 0 to 360."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { tint = 0.05 }"),
            "neutral.tint is 0.05, but it must be a number from 0 to 0.03."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { tint = -0.01 }"),
            "neutral.tint is -0.01, but it must be a number from 0 to 0.03."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { tnt = 0.01 }"),
            "neutral has no key called \"tnt\". Its keys are hue and tint."
        );
        assert_eq!(
            err("name = \"T\"\ndepth = 0.4"),
            "depth is 0.4, but it must be a number from 0 to 0.25."
        );
        assert_eq!(
            err("name = \"T\"\ndepth = \"deep\""),
            "depth is \"deep\", but it must be a number from 0 to 0.25."
        );
        assert_eq!(
            err("name = \"T\"\nacent = \"server\""),
            "The theme has no key called \"acent\". Its keys are name, mode, accent, neutral, depth and roles."
        );
        let roles = err("name = \"T\"\n[roles]\ndnager = \"#fff\"");
        assert!(
            roles.starts_with(
                "roles has no key called \"dnager\". Its keys are sunken, bg, surface-1,"
            ),
            "{roles}"
        );
        assert!(roles.ends_with(", shadow-far and shadow-near."), "{roles}");
        assert_eq!(
            err("name = \"T\"\n[roles]\ndanger = \"tomato\""),
            format!("roles.danger is \"tomato\", but it must be a colour such as {colours}.")
        );
        assert_eq!(
            err("name = \"T\"\nroles = 1"),
            "roles is 1, but it must be a table such as [roles] with lines like danger = \"#ff8a70\"."
        );
        let syntax = err("name = \"T\"\n\naccent = #ef4444");
        assert!(syntax.starts_with("Line 3 is not valid TOML: "), "{syntax}");
        assert!(syntax.ends_with("Check the quotes, the equals sign and the brackets."));
        assert!(err("name = \"T\"\nname = \"U\"").starts_with("Line 2 is not valid TOML: "));
    }

    #[test]
    fn errors_speak_the_language_of_the_window() {
        crate::i18n::set("de");
        assert_eq!(
            err("name = \"T\"\ndepth = 0.4"),
            "depth ist 0.4. Möglich ist nur eine Zahl von 0 bis 0.25."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = { tnt = 0.01 }"),
            "neutral kennt „tnt“ nicht. Möglich sind hue und tint."
        );
        assert_eq!(
            err("name = \"T\"\naccent = 5"),
            "accent ist 5. Möglich ist nur \"server\" oder eine Farbe wie \"#ef4444\", \"#e44\" oder \"oklch(0.87 0.105 92)\"."
        );
        assert_eq!(
            err("name = \"T\"\nneutral = 1"),
            "neutral ist 1. Möglich ist nur eine Tabelle wie { hue = \"accent\", tint = 0.008 }."
        );
    }

    #[test]
    fn the_example_file_parses_and_is_written_once() {
        let def = parse(&example()).unwrap();
        assert_eq!(def.name, "Example");
        assert_eq!(def.variants[0].scheme, Scheme::Light);
        assert!(def.variants[0].pins.is_empty());
        assert_eq!(def.variants[1].scheme, Scheme::Dark);
        assert_eq!(def.variants[1].pins.len(), 1);
        for role in Theme::ROLES {
            assert!(example().contains(role), "the example lists {role}");
        }

        let dir = TempDir::new("example");
        let themes = dir.0.join("nested").join("themes");
        write_example(&themes).unwrap();
        assert_eq!(load_dir(&themes).themes, vec![def]);
        std::fs::write(themes.join("example.toml"), "name = \"Edited\"").unwrap();
        write_example(&themes).unwrap();
        assert_eq!(load_dir(&themes).themes[0].name, "Edited");
    }

    #[test]
    fn load_dir_reads_sorted_files_and_reports_problems() {
        let dir = TempDir::new("load");
        assert_eq!(load_dir(&dir.0.join("missing")), Loaded::default());
        let write = |name: &str, text: &str| std::fs::write(dir.0.join(name), text).unwrap();
        write("b.toml", "name = \"Beta\"");
        write("a.toml", "name = \"Alpha\"\ndepth = 0.1");
        write("c.toml", "name = \"beta\"");
        write("d.toml", "name = \"Mohn\"");
        write("e.toml", "name = \"Broken\"\ndepth = 1");
        write("notes.txt", "name = \"Ignored\"");
        write(".hidden.toml", "name = \"Hidden\"");
        std::fs::create_dir(dir.0.join("dir.toml")).unwrap();
        std::fs::write(dir.0.join("f.toml"), [0xff, 0xfe]).unwrap();

        let loaded = load_dir(&dir.0);
        let names: Vec<_> = loaded.themes.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Beta"]);
        let problems: Vec<_> = loaded
            .problems
            .iter()
            .map(|p| {
                (
                    p.path.file_name().unwrap().to_str().unwrap(),
                    p.message.as_str(),
                )
            })
            .collect();
        assert_eq!(
            problems,
            [
                (
                    "c.toml",
                    "The name \"beta\" is already used by b.toml. Give one of them another name."
                ),
                (
                    "d.toml",
                    "The name \"Mohn\" belongs to a built-in theme. Give this theme another name."
                ),
                (
                    "e.toml",
                    "depth is 1, but it must be a number from 0 to 0.25."
                ),
                ("f.toml", "The file is not UTF-8 text. Save it as UTF-8."),
            ]
        );
    }

    #[test]
    fn watch_notices_changes_and_stays_quiet_otherwise() {
        let dir = TempDir::new("watch");
        std::fs::write(dir.0.join("a.toml"), "name = \"A\"").unwrap();
        let mut watch = Watch::new(dir.0.clone());
        assert_eq!(watch.poll(0.0), None, "nothing changed since new");
        assert_eq!(watch.due(), 1.0);

        std::fs::write(dir.0.join("b.toml"), "name = \"B\"").unwrap();
        assert_eq!(watch.poll(0.5), None, "too soon to look");
        let loaded = watch.poll(1.0).expect("a new file");
        assert_eq!(loaded.themes.len(), 2);
        assert_eq!(watch.poll(2.0), None);
        assert_eq!(watch.poll(3.0), None);

        std::fs::write(dir.0.join("b.toml"), "name = \"Bee\"\ndepth = 0.1").unwrap();
        let loaded = watch.poll(4.0).expect("an edit");
        assert_eq!(loaded.themes[1].name, "Bee");
        assert_eq!(watch.poll(5.0), None);

        std::fs::write(dir.0.join("notes.txt"), "not a theme").unwrap();
        assert_eq!(watch.poll(6.0), None, "other files do not count");

        std::fs::remove_file(dir.0.join("a.toml")).unwrap();
        let loaded = watch.poll(7.0).expect("a deletion");
        assert_eq!(loaded.themes.len(), 1);
        assert_eq!(watch.poll(8.0), None);

        std::fs::write(dir.0.join("c.toml"), "name = \"Cee\"\ndepth = 4").unwrap();
        let english = watch.poll(8.0 + Watch::INTERVAL).expect("a broken file");
        crate::i18n::set("de");
        let german = watch.poll(10.0).expect("another language");
        assert_ne!(english.problems[0].message, german.problems[0].message);
        assert_eq!(watch.poll(11.0), None);

        std::fs::remove_dir_all(&dir.0).unwrap();
        assert_eq!(watch.poll(12.0), Some(Loaded::default()), "the folder went");
        assert_eq!(watch.poll(13.0), None);
    }

    #[test]
    fn variant_files_require_unambiguous_names_and_modes() {
        let header = "name = 'Dawn'\n";
        let night = "[[variants]]\nname = 'Night'\nmode = 'dark'\n";
        for body in [
            "variants = []",
            "[[variants]]\nname = 'Night'",
            "[[variants]]\nmode = 'dark'",
            &format!("depth = 0.1\n{night}"),
            &format!("{night}{night}"),
        ] {
            assert!(parse(&format!("{header}{body}")).is_err(), "{body}");
        }
    }

    #[test]
    fn legacy_presets_remember_the_selected_variant_after_migration() {
        let dir = TempDir::new("migration");
        let path = dir.0.join("appearance.toml");
        let presets = super::super::presets();
        std::fs::write(
            &path,
            "mode = 'system'\n[theme]\nname = 'Catppuccin Mocha'\nmode = 'dark'",
        )
        .unwrap();
        let mut a = load_appearance(&path, &presets).unwrap();
        assert_eq!(a.mode, Mode::System);
        assert_eq!(a.variant(true).name, "Mocha");
        assert_eq!(a.variant(false).name, "Latte");
        a.primary.theme.variants.reverse();
        assert_eq!(a.variant(true).name, "Mocha");
        a.primary.base = Some(a.primary.theme.name.clone());
        a.primary.theme.name = super::super::OWN_THEME.to_owned();
        save_appearance(&path, &a).unwrap();
        let back = load_appearance(&path, &presets).unwrap();
        assert_eq!(back.primary.base, a.primary.base);
        assert_eq!(back.variant(true).name, "Mocha");
        assert!(same(&a.primary.theme, &back.primary.theme));
    }

    #[test]
    fn installing_a_theme_preserves_files_and_rejects_duplicate_names() {
        let dir = TempDir::new("install");
        let existing = dir.0.join("theme-example.toml");
        std::fs::write(&existing, "name = 'Other'").unwrap();
        let def = parse(&example()).unwrap();
        install(&dir.0, &def).unwrap();
        assert!(install(&dir.0, &def).is_err());
        assert_eq!(std::fs::read_to_string(existing).unwrap(), "name = 'Other'");
        assert_eq!(load_dir(&dir.0).themes.len(), 2);
    }

    #[test]
    fn mixed_theme_choices_and_edits_survive_a_restart() {
        let dir = TempDir::new("mixed-themes");
        let path = dir.0.join("appearance.toml");
        let presets = super::super::presets();
        let choice =
            |name| ThemeChoice::new(presets.iter().find(|d| d.name == name).unwrap().clone());
        let mut a = Appearance::default();
        a.select_variant(choice("Catppuccin"), 3);
        a.select_variant(choice("Tokyo Night"), 0);
        let light = a.choice_mut(false);
        light.base = Some(light.theme.name.clone());
        light.theme.name = super::super::OWN_THEME.to_owned();
        light.theme.variants[0].seeds.depth = 0.1;
        save_appearance(&path, &a).unwrap();
        let back = load_appearance(&path, &presets).unwrap();
        assert_eq!(back.mode, Mode::System);
        assert_eq!(back.choice(true).card(), "Catppuccin");
        assert_eq!(back.variant(true).name, "Mocha");
        assert_eq!(back.choice(false).card(), "Tokyo Night");
        assert_eq!(back.variant(false).name, "Day");
        assert_eq!(back.variant(false).seeds.depth, 0.1);
    }

    #[test]
    fn the_appearance_round_trips() {
        let dir = TempDir::new("appearance");
        let path = dir.0.join("lumen").join("appearance.toml");
        assert_eq!(load_appearance(&path, &[]), None);

        let mut theme = super::super::presets().remove(3);
        theme.variants[0].seeds.tint = 0.0213;
        theme.variants[0].seeds.depth = 0.2;
        theme.variants[1].seeds.tint = 0.006;
        theme.variants[0]
            .pins
            .push(("danger".into(), rune::hex("#ff8a70").unwrap()));
        theme.variants[0]
            .pins
            .push(("scrim".into(), rune::hex("#00000080").unwrap()));
        let appearance = Appearance {
            mode: Mode::Light,
            primary: ThemeChoice::new(theme),
            light_override: None,
            variants: ["Light".into(), "Dark".into()],
            tint_with_artwork: true,
            grain: false,
        };
        save_appearance(&path, &appearance).unwrap();
        let back = load_appearance(&path, &[]).unwrap();
        assert_eq!(back.mode, appearance.mode);
        assert_eq!(back.variants, appearance.variants);
        assert!(back.tint_with_artwork);
        assert!(!back.grain);
        assert!(
            same(&back.primary.theme, &appearance.primary.theme),
            "{back:?}"
        );
        let files: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(files, ["appearance.toml"], "no temporary file is left");

        save_appearance(&path, &Appearance::default()).unwrap();
        assert_eq!(
            load_appearance(&path, &[]),
            Some(Appearance::default()),
            "overwrites"
        );
    }

    #[test]
    fn a_broken_appearance_falls_back() {
        let dir = TempDir::new("broken");
        let path = dir.0.join("appearance.toml");
        std::fs::write(&path, "mode = ").unwrap();
        assert_eq!(load_appearance(&path, &[]), None);

        std::fs::write(
            &path,
            "mode = \"sideways\"\ngrain = \"yes\"\n[theme]\nname = \"Mohn\"\ndepth = 9",
        )
        .unwrap();
        let presets = super::super::presets();
        let back = load_appearance(&path, &presets).unwrap();
        assert_eq!(back.mode, Mode::System);
        assert!(back.grain);
        assert_eq!(
            back.primary.theme, presets[3],
            "the theme of that name stands in"
        );
        assert_eq!(
            load_appearance(&path, &[]).unwrap().primary.theme,
            Appearance::default().primary.theme
        );
    }

    #[test]
    fn short_numbers() {
        assert_eq!(short(0.15), "0.15");
        assert_eq!(short(0.0), "0");
        assert_eq!(short(262.0), "262");
        assert_eq!(short(0.0123), "0.0123");
    }

    #[test]
    fn macos_config_dir_uses_application_support_with_xdg_override_and_legacy_fallback() {
        let root = TempDir::new("macos-config");
        let home = root.0.clone();
        let xdg = home.join("custom-xdg");
        let app_support = home
            .join("Library")
            .join("Application Support")
            .join(crate::ID);
        let legacy = home.join(".config").join("lumen");

        // Fresh macOS install uses Application Support.
        assert_eq!(
            resolve_config_dir(None, Some(home.clone()), true),
            Some(app_support.clone())
        );

        // Explicit XDG_CONFIG_HOME override wins on both macOS and Linux.
        assert_eq!(
            resolve_config_dir(Some(xdg.clone()), Some(home.clone()), true),
            Some(xdg.join("lumen"))
        );
        assert_eq!(
            resolve_config_dir(Some(xdg.clone()), Some(home.clone()), false),
            Some(xdg.join("lumen"))
        );

        // Existing ~/.config/lumen on macOS is preserved when Application Support does not exist.
        std::fs::create_dir_all(&legacy).unwrap();
        assert_eq!(
            resolve_config_dir(None, Some(home.clone()), true),
            Some(legacy.clone())
        );

        // Once Application Support exists, macOS prefers it over legacy ~/.config/lumen.
        std::fs::create_dir_all(&app_support).unwrap();
        assert_eq!(
            resolve_config_dir(None, Some(home.clone()), true),
            Some(app_support)
        );

        // Non-macOS keeps ~/.config/lumen.
        assert_eq!(resolve_config_dir(None, Some(home), false), Some(legacy));
    }

    #[test]
    fn windows_config_dir_prefers_appdata_and_falls_back_to_userprofile() {
        let appdata = PathBuf::from(r"C:\Users\Alice\AppData\Roaming");
        let profile = PathBuf::from(r"C:\Users\Alice");
        assert_eq!(
            config_dir_windows(Some(appdata.clone()), Some(profile.clone())),
            Some(appdata.join("lumen"))
        );
        assert_eq!(
            config_dir_windows(None, Some(profile.clone())),
            Some(profile.join("AppData").join("Roaming").join("lumen"))
        );
        assert_eq!(config_dir_windows(None, None), None);
    }
}
