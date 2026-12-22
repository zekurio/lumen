//! The window's language. Each language has a list of texts in `assets/lang`, with the same keys
//! in each. Views name a text by its key: `tr("player.skip_intro")`, or [`trf!`] when it has
//! values to fill in. A text missing from a list shows in English.
//!
//! To add a language, add its list to `assets/lang` and one entry to [`LANGUAGES`].

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

struct Language {
    /// The ISO 639-1 code, as `connection.toml` stores it.
    code: &'static str,
    /// Its name in the language itself.
    name: &'static str,
    /// Its list of texts, as TOML.
    texts: &'static str,
    /// 7,8 rather than 7.8.
    decimal_comma: bool,
}

/// English comes first. The others fall back to it.
static LANGUAGES: [Language; 2] = [
    Language {
        code: "en",
        name: "English",
        texts: include_str!("../assets/lang/en.toml"),
        decimal_comma: false,
    },
    Language {
        code: "de",
        name: "Deutsch",
        texts: include_str!("../assets/lang/de.toml"),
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

/// The texts of a list by `section.key`.
fn parse(source: &str) -> Table {
    let sections: HashMap<String, Table> =
        toml::from_str(source).expect("bundled translations are valid");
    sections
        .into_iter()
        .flat_map(|(section, texts)| {
            texts
                .into_iter()
                .map(move |(key, text)| (format!("{section}.{key}"), text))
        })
        .collect()
}

fn lookup(language: usize, key: &str) -> Option<&'static str> {
    TABLES[language]
        .get_or_init(|| parse(LANGUAGES[language].texts))
        .get(key)
        .map(String::as_str)
}

/// The text with this key in the language in use, else in English.
pub fn tr(key: &'static str) -> &'static str {
    lookup(current::get(), key)
        .or_else(|| lookup(0, key))
        .unwrap_or(key)
}

/// Marks a key in a constant, which goes through [`tr`] where its text is shown.
pub const fn later(key: &'static str) -> &'static str {
    key
}

/// What a language makes of the server's English, from the `[silo]` section of its list.
fn silo(text: &str) -> Option<&'static str> {
    lookup(current::get(), &format!("silo.{text}"))
}

/// A crew job, such as "Director". One without a translation shows as the server sent it.
pub fn job(name: &str) -> &str {
    silo(name).unwrap_or(name)
}

/// The text of a key from Silo's own catalogue, such as `home.section.nextUp`. `None` when the
/// language in use has none, or when the text needs a value the server did not send.
pub fn keyed(key: &str, args: &HashMap<String, String>) -> Option<String> {
    let template = silo(key)?;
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

/// [`tr`] for text with values: `trf!("home.watchlist_added", title = item.title)`.
/// Without a value, `name` takes the variable of that name.
macro_rules! trf {
    (@value $name:ident = $value:expr) => { $value };
    (@value $name:ident) => { $name };
    ($key:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::i18n::fill(
            $crate::i18n::tr($key),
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
    use std::collections::HashSet;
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

    /// The keys in `tr("…")`, `trf!("…", …)` and `later("…")`.
    fn marked(source: &str) -> Vec<String> {
        let mut found = Vec::new();
        for call in ["tr(", "trf!(", "later("] {
            for (at, _) in source.match_indices(call) {
                let before = source[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let argument = source[at + call.len()..].trim_start();
                if let Some((key, _)) = argument
                    .strip_prefix('"')
                    .and_then(|rest| rest.split_once('"'))
                {
                    found.push(key.to_owned());
                }
            }
        }
        found
    }

    #[test]
    fn the_code_and_the_english_list_name_the_same_texts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut paths = Vec::new();
        sources(&root.join("src"), &mut paths);
        sources(&root.join("crates"), &mut paths);
        let used: HashSet<String> = paths
            .iter()
            .filter(|path| !path.ends_with("i18n.rs"))
            .flat_map(|path| marked(&std::fs::read_to_string(path).unwrap()))
            .collect();
        let english: HashSet<String> = parse(LANGUAGES[0].texts).into_keys().collect();
        let missing: Vec<_> = used.difference(&english).collect();
        assert!(missing.is_empty(), "en.toml lacks {missing:#?}");
        let unused: Vec<_> = english.difference(&used).collect();
        assert!(unused.is_empty(), "nothing shows {unused:#?}");
    }

    #[test]
    fn every_list_has_the_same_keys_and_values() {
        let english = parse(LANGUAGES[0].texts);
        for language in &LANGUAGES[1..] {
            let mut texts = parse(language.texts);
            texts.retain(|key, _| !key.starts_with("silo."));
            let missing: Vec<_> = english.keys().filter(|k| !texts.contains_key(*k)).collect();
            assert!(missing.is_empty(), "{} lacks {missing:#?}", language.code);
            let extra: Vec<_> = texts.keys().filter(|k| !english.contains_key(*k)).collect();
            assert!(extra.is_empty(), "only {} has {extra:#?}", language.code);
            for (key, text) in &texts {
                let sorted = |text| {
                    let mut names = placeholders(text);
                    names.sort_unstable();
                    names
                };
                assert_eq!(sorted(&english[key]), sorted(text), "{key}");
            }
        }
    }

    #[test]
    fn values_fill_by_name_and_are_not_read_again() {
        let title = "{count}";
        assert_eq!(
            fill("{count} of {title}", &[("count", &2), ("title", &title)]),
            "2 of {count}"
        );
        assert_eq!(fill("{open", &[]), "{open");
        assert_eq!(fill("{who} left", &[]), "{who} left");
        assert_eq!(tr("common.play"), "Play");
        set("de");
        assert_eq!(tr("common.play"), "Abspielen");
        assert_eq!(trf!("item.season", number = 2), "Staffel 2");
        assert_eq!(job("Director"), "Regie");
        assert_eq!(job("Best boy"), "Best boy");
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
