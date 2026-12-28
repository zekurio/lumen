//! Theme files: TOML in the `themes` folder of [`app_dir`], read at start and again when they
//! change. `docs/themes.md` describes them for users.
//!
//! Each named variant has a mode, four seeds and optional role colours.
//! A legacy file with one palette at the top level is also accepted.
//!
//! ```toml
//! name = "Afterglow"
//! author = "Mira"
//! version = "1.0"
//! description = "Dark surfaces with the server's accent."
//!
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
//! a copy of the chosen theme, so a theme edited with the sliders survives a restart. A theme
//! that was not edited follows its file.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use rune::Color;
use toml::{Table, Value};

use super::{
    Accent, DEPTH_MAX, Mode, NeutralHue, Scheme, Seeds, TINT_MAX, Theme, ThemeDef, ThemeMetadata,
    Variant,
};
use super::{Appearance, ThemeChoice};
use crate::config::{app_dir, theme_files};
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

const FAMILY_KEYS: &[&str] = &["name", "author", "version", "description", "variants"];
const VARIANT_KEYS: &[&str] = &["name", "mode", "accent", "neutral", "depth", "roles"];
const LEGACY_KEYS: &[&str] = &[
    "name",
    "author",
    "version",
    "description",
    "mode",
    "accent",
    "neutral",
    "depth",
    "roles",
];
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
    let (name, variants) = if let Some(value) = table.get("variants") {
        unknown_keys(table, FAMILY_KEYS, tr("themes.family"))?;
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
            let v = parse_variant(item, VARIANT_KEYS)
                .map_err(|e| Error::new(trf!("themes.variant_error", number = i + 1, error = e)))?;
            if variants
                .iter()
                .any(|other| other.name.eq_ignore_ascii_case(&v.name))
            {
                return Err(Error::new(trf!("themes.variant_twice", name = v.name)));
            }
            variants.push(v);
        }
        (name, variants)
    } else {
        let mut v = parse_variant(table, LEGACY_KEYS)?;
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
        (name, variants)
    };
    let field = |key| optional_text(table, key, tr("themes.allowed_text"));
    let metadata = ThemeMetadata {
        author: field("author")?,
        version: field("version")?,
        description: field("description")?,
    };
    Ok(ThemeDef {
        name,
        metadata,
        variants,
    })
}

fn parse_name(table: &Table) -> Result<String, Error> {
    optional_text(table, "name", tr("themes.allowed_name"))?
        .ok_or_else(|| Error::new(tr("themes.no_name")))
}

fn optional_text(table: &Table, key: &str, allowed: &str) -> Result<Option<String>, Error> {
    match table.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(Some(text.trim().to_owned())),
        Some(value) => Err(wrong(key, value, allowed)),
    }
}

fn parse_variant(table: &Table, keys: &[&str]) -> Result<Variant, Error> {
    unknown_keys(table, keys, tr("themes.theme"))?;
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
    for (key, value) in [
        ("author", &def.metadata.author),
        ("version", &def.metadata.version),
        ("description", &def.metadata.description),
    ] {
        if let Some(text) = value {
            out.push_str(&format!("{key} = {}\n", quote(text)));
        }
    }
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

/// The themes folder inside [`app_dir`].
pub fn themes_dir() -> Option<PathBuf> {
    app_dir().map(|dir| dir.join("themes"))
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

/// Files up to this size are fingerprinted by content so rewrites that keep the same length and
/// timestamp (for instance inside one Windows clock tick) are still detected.
const MAX_HASH_BYTES: u64 = 64 * 1024;

/// What a look at the folder saw of one file. The content hash catches same-length rewrites within
/// a single filesystem timestamp tick (such as on Windows), and on Unix the link target's inode
/// and change time also cover larger files and Nix store symlinks.
#[derive(Clone, Debug, PartialEq)]
struct Stamp {
    path: PathBuf,
    modified: Option<SystemTime>,
    len: u64,
    hash: Option<u64>,
    #[cfg(unix)]
    node: (u64, u64, i64, i64),
}

fn content_hash(path: &Path, len: u64) -> Option<u64> {
    if len > MAX_HASH_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    }))
}

/// The files, and the language their problems are written in. Another one reads them again.
type Snapshot = (&'static str, Vec<Stamp>);

fn snapshot(dir: &Path) -> Snapshot {
    let stamps = theme_files(dir)
        .into_iter()
        .filter_map(|path| {
            let meta = std::fs::metadata(&path).ok()?;
            let len = meta.len();
            let hash = content_hash(&path, len);
            Some(Stamp {
                path,
                modified: meta.modified().ok(),
                len,
                hash,
                #[cfg(unix)]
                node: {
                    use std::os::unix::fs::MetadataExt;
                    (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
                },
            })
        })
        .collect();
    (crate::i18n::code(), stamps)
}

/// What a look at the folder found.
#[derive(Debug, PartialEq)]
enum Look {
    Same,
    /// Something changed since the last look, so a program may still be writing.
    Settling,
    Changed(Loaded),
}

#[derive(Debug)]
struct Scan {
    dir: PathBuf,
    loaded: Snapshot,
    pending: Option<Snapshot>,
}

impl Scan {
    /// Reads the folder once two looks in a row agree. Generators such as matugen empty a file
    /// before they write it, and half a theme would flash the wrong colours.
    fn look(&mut self) -> Look {
        let now = snapshot(&self.dir);
        if now == self.loaded {
            self.pending = None;
            Look::Same
        } else if self.pending.as_ref() == Some(&now) {
            self.pending = None;
            self.loaded = now;
            Look::Changed(load_dir(&self.dir))
        } else {
            self.pending = Some(now);
            Look::Settling
        }
    }
}

/// Watches the themes folder from a thread of its own, so the Rune thread does no file work and
/// sleeps until a theme changes. It polls, which also covers links into other folders and a
/// folder that does not exist yet.
#[derive(Debug)]
pub struct Watch {
    scan: Option<Scan>,
    changed: Arc<Mutex<Option<Loaded>>>,
}

impl Watch {
    /// Between two looks at a quiet folder.
    const INTERVAL: Duration = Duration::from_millis(500);
    /// How long a changed folder has to stay the same before Lumen reads it.
    const SETTLE: Duration = Duration::from_millis(100);

    /// Reads `dir` and remembers what it held. A change from here on is noticed once
    /// [`Watch::start`] runs.
    pub fn open(dir: PathBuf) -> (Watch, Loaded) {
        // Look before reading: a file that changes in between is read twice, not missed.
        let seen = snapshot(&dir);
        let loaded = load_dir(&dir);
        let watch = Watch {
            scan: Some(Scan {
                dir,
                loaded: seen,
                pending: None,
            }),
            changed: Arc::default(),
        };
        (watch, loaded)
    }

    /// Starts the thread. `wake` runs after each change, for [`Watch::take`] to pick up.
    pub fn start(&mut self, wake: impl Fn() + Send + 'static) {
        let Some(mut scan) = self.scan.take() else {
            return;
        };
        let changed = Arc::downgrade(&self.changed);
        std::thread::spawn(move || {
            let mut wait = Self::INTERVAL;
            loop {
                std::thread::sleep(wait);
                let Some(changed) = changed.upgrade() else {
                    return;
                };
                wait = Self::INTERVAL;
                match scan.look() {
                    Look::Same => {}
                    Look::Settling => wait = Self::SETTLE,
                    Look::Changed(loaded) => {
                        *changed.lock().unwrap() = Some(loaded);
                        wake();
                    }
                }
            }
        });
    }

    /// The folder as it is now, when it changed since the last call.
    pub fn take(&self) -> Option<Loaded> {
        self.changed.lock().unwrap().take()
    }
}

/// `appearance.toml`, next to the themes folder.
pub fn appearance_path() -> Option<PathBuf> {
    app_dir().map(|dir| dir.join("appearance.toml"))
}

/// The saved Appearance settings. `themes` are the themes Lumen knows. A theme the user did not
/// edit is read from there, because its file may have changed while Lumen was closed. Edits made
/// with the sliders have a name of their own and come from the copy in the file, as does a theme
/// whose file is missing or broken. None when the file is missing or is not TOML. A key with a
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
        } else if let Some(def) = saved_theme(theme, themes) {
            appearance.primary.theme = def;
        }
    }
    appearance.primary.base = table.get("base").and_then(Value::as_str).map(str::to_owned);
    if let Some(Value::Table(light)) = table.get("light_theme")
        && let Some(theme) = saved_theme(light, themes)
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

/// The theme behind the copy in `appearance.toml`: the listed one of that name, else the copy.
fn saved_theme(copy: &Table, themes: &[ThemeDef]) -> Option<ThemeDef> {
    let name = copy
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    themes
        .iter()
        .find(|def| def.name.eq_ignore_ascii_case(name))
        .cloned()
        .or_else(|| parse_table(copy).ok())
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

# Optional details for the whole theme. Remove the # to include a field.
# author = "Your name"
# version = "1.0.0"
# description = "Cool blues for day and night."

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
            && a.metadata == b.metadata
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

    use crate::config::tests::TempDir;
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
                metadata: ThemeMetadata::default(),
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
    fn metadata_belongs_to_the_whole_theme_and_survives_export() {
        let header = r#"
name = "Heide"
author = '  Zoë "Z"  '
version = "1.2.0-beta"
description = "Lilac at dusk.\nSlate at night."
"#;
        for body in [
            "mode = 'dark'",
            "[[variants]]\nname = 'Dusk'\nmode = 'dark'",
        ] {
            let def = parse(&format!("{header}{body}")).unwrap();
            assert_eq!(def.metadata.author.as_deref(), Some("Zoë \"Z\""));
            assert_eq!(def.metadata.version.as_deref(), Some("1.2.0-beta"));
            assert_eq!(
                def.metadata.description.as_deref(),
                Some("Lilac at dusk.\nSlate at night.")
            );
            assert_eq!(parse(&to_toml(&def)).unwrap(), def);
        }
        for field in ["author = '  '", "version = 1", "description = []"] {
            assert!(err(&format!("name = 'T'\n{field}")).contains("non-empty text in quotes"));
        }
        let misplaced = format!("{header}[[variants]]\nname = 'Dusk'\nmode = 'dark'\nauthor = 'Z'");
        assert!(err(&misplaced).contains("no key called \"author\""));
    }

    #[test]
    fn two_local_themes_keep_independent_metadata_through_reload_and_restart() {
        let dir = TempDir::new("metadata");
        let folder = dir.0.join("themes");
        let path = dir.0.join("appearance.toml");
        let day = parse("name = 'Sky'\nauthor = 'Ada'\nmode = 'light'").unwrap();
        let night = parse("name = 'Stars'\nauthor = 'Lou'\nmode = 'dark'").unwrap();
        install(&folder, &night).unwrap();
        install(&folder, &day).unwrap();
        let (watch, loaded) = Watch::open(folder.clone());
        assert_eq!(loaded.themes, [day.clone(), night.clone()]);
        let mut a = Appearance::default();
        a.select_theme(ThemeChoice::new(night));
        a.select_variant(ThemeChoice::new(day.clone()), 0);
        save_appearance(&path, &a).unwrap();
        assert_eq!(load_appearance(&path, &[]).unwrap(), a);

        let mut scan = watch.scan.unwrap();
        let file = folder.join("theme-stars.toml");
        std::fs::write(&file, "name = 'Stars'\nauthor = 'Sam'\nmode = 'dark'").unwrap();
        let loaded = settle(&mut scan);
        let back = load_appearance(&path, &loaded.themes).unwrap();
        assert_eq!(
            back.choice(true).theme.metadata.author.as_deref(),
            Some("Sam")
        );
        assert_eq!(back.choice(false).theme, day);

        std::fs::write(file, "name = 'Stars'\nauthor = 42").unwrap();
        let loaded = settle(&mut scan);
        assert_eq!(loaded.problems.len(), 1);
        assert_eq!(loaded.themes, [day]);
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
            "The theme has no key called \"acent\". Its keys are name, author, version, description, mode, accent, neutral, depth and roles."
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

    /// Looks until the folder settles, as the thread does.
    fn settle(scan: &mut Scan) -> Loaded {
        assert_eq!(scan.look(), Look::Settling);
        match scan.look() {
            Look::Changed(loaded) => loaded,
            look => panic!("{look:?}"),
        }
    }

    #[test]
    fn watch_notices_changes_and_stays_quiet_otherwise() {
        let dir = TempDir::new("watch");
        std::fs::write(dir.0.join("a.toml"), "name = \"A\"").unwrap();
        let (watch, loaded) = Watch::open(dir.0.clone());
        assert_eq!(loaded.themes.len(), 1);
        let mut scan = watch.scan.unwrap();
        assert_eq!(scan.look(), Look::Same, "nothing changed since open");

        std::fs::write(dir.0.join("b.toml"), "name = \"B\"").unwrap();
        assert_eq!(settle(&mut scan).themes.len(), 2);
        assert_eq!(scan.look(), Look::Same);

        std::fs::write(dir.0.join("b.toml"), "name = \"Bee\"\ndepth = 0.1").unwrap();
        assert_eq!(settle(&mut scan).themes[1].name, "Bee");

        std::fs::write(dir.0.join("notes.txt"), "not a theme").unwrap();
        assert_eq!(scan.look(), Look::Same, "other files do not count");

        std::fs::remove_file(dir.0.join("a.toml")).unwrap();
        assert_eq!(settle(&mut scan).themes.len(), 1);

        std::fs::write(dir.0.join("c.toml"), "name = \"Cee\"\ndepth = 4").unwrap();
        let english = settle(&mut scan);
        crate::i18n::set("de");
        let german = settle(&mut scan);
        assert_ne!(english.problems[0].message, german.problems[0].message);
        assert_eq!(scan.look(), Look::Same);

        std::fs::remove_dir_all(&dir.0).unwrap();
        assert_eq!(settle(&mut scan), Loaded::default(), "the folder went");
        assert_eq!(scan.look(), Look::Same);
    }

    /// matugen empties its output file and then writes it.
    #[test]
    fn a_file_caught_half_written_is_not_read() {
        let dir = TempDir::new("torn");
        let path = dir.0.join("matugen.toml");
        std::fs::write(&path, "name = \"M\"\naccent = \"#112233\"").unwrap();
        let mut scan = Watch::open(dir.0.clone()).0.scan.unwrap();
        std::fs::write(&path, "").unwrap();
        assert_eq!(scan.look(), Look::Settling);
        std::fs::write(&path, "name = \"M\"\naccent = \"#445566\"").unwrap();
        let loaded = settle(&mut scan);
        assert_eq!(loaded.problems, []);
        assert_eq!(
            loaded.themes[0].variants[0].seeds.accent,
            Accent::Fixed(rune::hex("#445566").unwrap())
        );
    }

    /// Rewriting a file in place with the same length and timestamp (as happens within one
    /// Windows clock tick) is still noticed.
    #[test]
    fn watch_notices_a_same_length_rewrite_with_the_same_timestamp() {
        let dir = TempDir::new("same-tick");
        let path = dir.0.join("matugen.toml");
        let pin_time = || {
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        };
        std::fs::write(&path, "name = \"M\"\naccent = \"#112233\"").unwrap();
        pin_time();
        let mut scan = Watch::open(dir.0.clone()).0.scan.unwrap();
        std::fs::write(&path, "name = \"M\"\naccent = \"#445566\"").unwrap();
        pin_time();
        let loaded = settle(&mut scan);
        assert_eq!(loaded.problems, []);
        assert_eq!(
            loaded.themes[0].variants[0].seeds.accent,
            Accent::Fixed(rune::hex("#445566").unwrap())
        );
    }

    /// Home Manager links to the Nix store, where every file has the same modification time.
    #[cfg(unix)]
    #[test]
    fn watch_follows_a_link_to_a_file_with_the_same_time_and_length() {
        let root = TempDir::new("links");
        let dir = root.0.join("themes");
        std::fs::create_dir(&dir).unwrap();
        for (name, accent) in [("old", "#112233"), ("new", "#445566")] {
            let path = root.0.join(name);
            std::fs::write(&path, format!("name = \"M\"\naccent = \"{accent}\"")).unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
        }
        let link = dir.join("matugen.toml");
        std::os::unix::fs::symlink(root.0.join("old"), &link).unwrap();
        let mut scan = Watch::open(dir).0.scan.unwrap();
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(root.0.join("new"), &link).unwrap();
        assert_eq!(
            settle(&mut scan).themes[0].variants[0].seeds.accent,
            Accent::Fixed(rune::hex("#445566").unwrap())
        );
    }

    #[test]
    fn the_thread_hands_over_changes_and_wakes_the_window() {
        let dir = TempDir::new("thread");
        let (mut watch, _) = Watch::open(dir.0.join("themes"));
        // Written before the thread starts, into a folder that did not exist yet.
        std::fs::create_dir(dir.0.join("themes")).unwrap();
        std::fs::write(dir.0.join("themes/a.toml"), "name = \"A\"").unwrap();
        let (woke, wait) = std::sync::mpsc::channel();
        watch.start(move || {
            let _ = woke.send(());
        });
        wait.recv_timeout(Duration::from_secs(30)).unwrap();
        assert_eq!(watch.take().unwrap().themes[0].name, "A");
        assert_eq!(watch.take(), None);
    }

    #[test]
    fn a_theme_regenerated_while_lumen_was_closed_is_current_at_the_next_start() {
        let dir = TempDir::new("closed");
        let path = dir.0.join("appearance.toml");
        let read =
            |accent: &str| parse(&format!("name = \"Matugen\"\naccent = \"{accent}\"")).unwrap();
        let (old, new) = (read("#112233"), read("#445566"));
        let mut edited = old.clone();
        edited.name = super::super::OWN_THEME.to_owned();
        let mut a = Appearance {
            primary: ThemeChoice::new(old.clone()),
            light_override: Some(ThemeChoice::new(old.clone())),
            ..Appearance::default()
        };
        save_appearance(&path, &a).unwrap();
        let back = load_appearance(&path, std::slice::from_ref(&new)).unwrap();
        assert!(same(&back.primary.theme, &new));
        assert!(same(&back.light_override.unwrap().theme, &new));
        let back = load_appearance(&path, &[]).unwrap();
        assert!(same(&back.primary.theme, &old), "the file is gone");

        // Edits made with the sliders stay.
        a.primary = ThemeChoice {
            theme: edited.clone(),
            base: Some(old.name.clone()),
        };
        save_appearance(&path, &a).unwrap();
        let back = load_appearance(&path, std::slice::from_ref(&new)).unwrap();
        assert!(same(&back.primary.theme, &edited));
    }

    /// The template in assets/themes, filled in as matugen would.
    #[test]
    fn the_matugen_template_is_a_theme() {
        let template = include_str!("../../assets/themes/matugen.toml");
        let mut source = String::new();
        let mut rest = template;
        while let Some((before, after)) = rest.split_once("{{") {
            let (name, after) = after.split_once("}}").expect("a closed expression");
            let mut parts = name.trim().split('.');
            assert_eq!(parts.next(), Some("colors"), "{name}");
            assert!(parts.next().is_some_and(|role| !role.is_empty()), "{name}");
            let mode = parts.next();
            assert!(matches!(mode, Some("light" | "dark")), "{name}");
            assert_eq!(parts.next(), Some("hex"), "{name}");
            source.push_str(before);
            source.push_str("#445e91");
            rest = after;
        }
        source.push_str(rest);
        let def = parse(&source).unwrap();
        let dark: Vec<_> = def.variants.iter().map(Variant::dark).collect();
        assert_eq!(dark, [false, true]);
        for (variant, mode) in template
            .split("[[variants]]")
            .skip(1)
            .zip(["light", "dark"])
        {
            let other = if mode == "light" { ".dark." } else { ".light." };
            assert!(
                !variant.contains(other),
                "{mode} only takes its own colours"
            );
        }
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
}
