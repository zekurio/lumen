//! The window's language. English is the source: views wrap their text in [`tr`], or in
//! [`trf!`] when it has values to fill in, and a table in `assets/lang` holds the other
//! languages, keyed by the English. Text without a translation shows in English.
//!
//! To add a language, add its table to `assets/lang` and one line to [`LANGUAGES`].

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

struct Language {
    /// The ISO 639-1 code, as `connection.toml` stores it.
    code: &'static str,
    /// Its name in the language itself.
    name: &'static str,
    /// The source of its table. English needs none.
    table: &'static str,
    /// 7,8 rather than 7.8.
    decimal_comma: bool,
}

static LANGUAGES: [Language; 2] = [
    Language {
        code: "en",
        name: "English",
        table: "",
        decimal_comma: false,
    },
    Language {
        code: "de",
        name: "Deutsch",
        table: include_str!("../assets/lang/de.toml"),
        decimal_comma: true,
    },
];

type Table = HashMap<String, String>;
static TABLES: [OnceLock<Table>; LANGUAGES.len()] = [const { OnceLock::new() }; LANGUAGES.len()];

/// The index into [`LANGUAGES`]. Decoder and network threads word their messages too, so the
/// whole process shares it.
#[cfg(not(test))]
mod current {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CURRENT: AtomicUsize = AtomicUsize::new(0);

    pub fn get() -> usize {
        CURRENT.load(Ordering::Relaxed)
    }

    pub fn set(index: usize) {
        CURRENT.store(index, Ordering::Relaxed);
    }
}

/// Tests share a process under `cargo test`, so each keeps a language of its own.
#[cfg(test)]
mod current {
    use std::cell::Cell;

    thread_local! {
        static CURRENT: Cell<usize> = const { Cell::new(0) };
    }

    pub fn get() -> usize {
        CURRENT.get()
    }

    pub fn set(index: usize) {
        CURRENT.set(index);
    }
}

fn language() -> &'static Language {
    &LANGUAGES[current::get()]
}

/// The code of the language in use.
pub fn code() -> &'static str {
    language().code
}

/// Every language's code and name, for Settings.
pub fn languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    LANGUAGES.iter().map(|l| (l.code, l.name))
}

/// Switches to the language with this code. An empty or unknown code follows the system.
pub fn set(code: &str) {
    let find = |code: &str| LANGUAGES.iter().position(|l| l.code == code);
    let index = find(code)
        .or_else(|| find(primary(&sys_locale::get_locale()?)))
        .unwrap_or(0);
    current::set(index);
}

/// The language of a locale: "de" for `de-AT`.
fn primary(locale: &str) -> &str {
    locale.split(['-', '_', '.']).next().unwrap_or(locale)
}

fn parse(source: &str) -> Table {
    #[derive(serde::Deserialize)]
    struct File {
        ui: Table,
        server: Table,
    }
    let file: File = toml::from_str(source).expect("bundled translations are valid");
    let mut table = file.ui;
    table.extend(file.server);
    table
}

fn lookup(text: &str) -> Option<&'static str> {
    let index = current::get();
    let source = LANGUAGES[index].table;
    if source.is_empty() {
        return None;
    }
    TABLES[index]
        .get_or_init(|| parse(source))
        .get(text)
        .map(String::as_str)
}

/// The text in the language in use.
pub fn tr(text: &str) -> &str {
    lookup(text).unwrap_or(text)
}

/// [`tr`] for a word whose translation depends on where it stands. The table's key puts the
/// context first: `"many|Series"`.
pub fn trc<'a>(context: &str, text: &'a str) -> &'a str {
    lookup(&format!("{context}|{text}")).unwrap_or(text)
}

/// Marks text in a constant, which goes through [`tr`] where it is shown.
pub const fn later(text: &'static str) -> &'static str {
    text
}

/// The text of a key from Silo's own catalogue, such as `home.section.nextUp`. `None` when the
/// language in use has none, or when the text needs a value the server did not send.
pub fn keyed(key: &str, args: &HashMap<String, String>) -> Option<String> {
    let template = lookup(key)?;
    let args: Vec<_> = args
        .iter()
        .map(|(name, value)| (name.as_str(), value as &dyn Display))
        .collect();
    placeholders(template)
        .iter()
        .all(|name| args.iter().any(|(arg, _)| arg == name))
        .then(|| fill(template, &args))
}

/// Replaces each `{name}` in one pass, so a value may contain braces.
pub fn fill(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            rest = &rest[before.len()..];
            break;
        };
        match args.iter().find(|(arg, _)| *arg == name) {
            Some((_, value)) => out.push_str(&value.to_string()),
            None => out.push_str(&rest[before.len()..before.len() + name.len() + 2]),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// The names in braces, in order.
fn placeholders(template: &str) -> Vec<&str> {
    template
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name))
        .collect()
}

/// [`tr`] for text with values: `trf!("Added {title} to your watchlist", title = item.title)`.
/// Without a value, `name` takes the variable of that name.
macro_rules! trf {
    (@value $name:ident = $value:expr) => { $value };
    (@value $name:ident) => { $name };
    ($text:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::i18n::fill(
            $crate::i18n::tr($text),
            &[$((
                stringify!($name),
                &$crate::i18n::trf!(@value $name $(= $value)?) as &dyn ::std::fmt::Display,
            )),+],
        )
    };
}
pub(crate) use trf;

/// A number with the language's decimal mark.
pub fn decimal(number: impl Display) -> String {
    let number = number.to_string();
    if language().decimal_comma {
        number.replace('.', ",")
    } else {
        number
    }
}

/// A name inside a sentence: "season 2" in English. German keeps its nouns capitalised.
pub fn mid_sentence(name: &str) -> String {
    if code() == "en" {
        name.to_lowercase()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// The string literals inside each `tr(…)` or `later(…)`, the first one of each `trf!(…)`,
    /// and both of each `trc(…)` as one key.
    fn marked(source: &str) -> Vec<String> {
        let mut found = Vec::new();
        for (call, only_first) in [
            ("tr(", false),
            ("later(", false),
            ("trc(", false),
            ("trf!(", true),
        ] {
            for (at, _) in source.match_indices(call) {
                let before = source[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut rest = &source[at + call.len()..];
                let mut depth = 1;
                let start = found.len();
                while depth > 0 {
                    let next = rest.find(['(', ')', '"']).expect("a closed call");
                    let c = rest.as_bytes()[next];
                    rest = &rest[next + 1..];
                    match c {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {
                            let mut end = 0;
                            while rest.as_bytes()[end] != b'"' {
                                end += if rest.as_bytes()[end] == b'\\' { 2 } else { 1 };
                            }
                            let literal = format!("text = \"{}\"", &rest[..end]);
                            let literal: Table = toml::from_str(&literal).unwrap();
                            found.push(literal["text"].clone());
                            rest = &rest[end + 1..];
                            if only_first {
                                break;
                            }
                        }
                    }
                }
                if call == "trc(" {
                    let key = found.split_off(start).join("|");
                    found.push(key);
                }
            }
        }
        found
    }

    #[test]
    fn every_language_covers_the_text_views_mark() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut paths = Vec::new();
        sources(&root, &mut paths);
        let mut used: Vec<String> = Vec::new();
        for path in paths {
            if path.ends_with("i18n.rs") {
                continue;
            }
            used.extend(marked(&std::fs::read_to_string(path).unwrap()));
        }
        assert!(used.len() > 300, "the scan found {}", used.len());
        for language in LANGUAGES.iter().filter(|l| !l.table.is_empty()) {
            let file: HashMap<String, Table> = toml::from_str(language.table).unwrap();
            let table = &file["ui"];
            let missing: Vec<_> = used.iter().filter(|t| !table.contains_key(*t)).collect();
            assert!(missing.is_empty(), "{} lacks {missing:#?}", language.code);
            let stale: Vec<_> = table.keys().filter(|t| !used.contains(t)).collect();
            assert!(stale.is_empty(), "{} keeps {stale:#?}", language.code);
            for (english, text) in table {
                let sorted = |text| {
                    let mut names = placeholders(text);
                    names.sort_unstable();
                    names
                };
                assert_eq!(sorted(english), sorted(text), "{english}");
            }
        }
    }

    #[test]
    fn values_fill_by_name_and_are_not_read_again() {
        let title = "{count}";
        assert_eq!(trf!("{count} of {title}", count = 2, title), "2 of {count}");
        assert_eq!(fill("{open", &[]), "{open");
        assert_eq!(fill("{who} left", &[]), "{who} left");
        set("de");
        assert_eq!(tr("Play"), "Abspielen");
        assert_eq!(trf!("Season {number}", number = 2), "Staffel 2");
        assert_eq!(tr("Tidewater"), "Tidewater");
        assert_eq!(decimal(7.8), "7,8");
    }

    #[test]
    fn silo_keys_need_every_value() {
        let args = HashMap::from([("library".to_owned(), "Kino".to_owned())]);
        let key = "home.section.recentlyAddedIn";
        assert_eq!(keyed(key, &args), None, "English shows the server's title");
        set("de");
        assert_eq!(keyed(key, &args).as_deref(), Some("Neu in Kino"));
        assert_eq!(keyed(key, &HashMap::new()), None);
        assert_eq!(keyed("home.section.unheardOf", &args), None);
    }

    #[test]
    fn locales_name_their_language_first() {
        for locale in ["de", "de-AT", "de_DE.UTF-8"] {
            assert_eq!(primary(locale), "de");
        }
        assert_eq!(primary("C"), "C");
    }
}
