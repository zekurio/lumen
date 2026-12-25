//! The last server and this installation's stable device id. Passwords, PINs
//! and tokens never go in this file. The keyring stores the refresh token.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::later;

pub const SHORTCUTS: &[(&str, &str)] = &[
    (later("shortcuts.play_pause"), "k"),
    (later("shortcuts.skip_back"), "j"),
    (later("shortcuts.skip_forward"), "l"),
    (later("common.mute"), "m"),
    (later("common.fullscreen"), "f"),
    (later("shortcuts.audio_tracks"), "a"),
    (later("common.subtitles"), "c"),
    (later("shortcuts.skip_segment"), "s"),
];

#[derive(Serialize, Deserialize)]
pub struct Connection {
    #[serde(default)]
    pub backend: crate::backend::Backend,
    pub device: String,
    /// The code of the window's language, such as `de`. Empty follows the system.
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub tv_mode: bool,
    #[serde(default)]
    pub playback: crate::player::Preferences,
    pub server: Option<String>,
    #[serde(default)]
    pub shortcuts: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub dismissed: std::collections::BTreeMap<String, Vec<String>>,
    /// Honoured on startup even if the desktop closed before the logout
    /// worker finished clearing the keyring.
    #[serde(default)]
    pub signed_out: bool,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Default for Connection {
    fn default() -> Self {
        Self {
            backend: Default::default(),
            device: uuid::Uuid::new_v4().to_string(),
            language: String::new(),
            tv_mode: false,
            playback: Default::default(),
            server: None,
            shortcuts: Default::default(),
            dismissed: Default::default(),
            signed_out: false,
            path: None,
        }
    }
}

impl Connection {
    pub fn binding<'a>(&'a self, default: &'a str) -> &'a str {
        self.shortcuts.get(default).map_or(default, String::as_str)
    }

    pub fn shortcut_action<'a>(&'a self, typed: &'a str, shift: bool) -> &'a str {
        if shift && matches!(typed, "p" | "n") {
            return typed;
        }
        for (_, default) in SHORTCUTS {
            if self.binding(default) == typed {
                return default;
            }
        }
        if SHORTCUTS.iter().any(|(_, default)| *default == typed) {
            ""
        } else {
            typed
        }
    }

    pub fn bind(&mut self, default: &str, key: String) {
        let old = self.binding(default).to_owned();
        if let Some((_, other)) = SHORTCUTS.iter().find(|(_, d)| self.binding(d) == key) {
            self.shortcuts.insert((*other).into(), old);
        }
        self.shortcuts.insert(default.into(), key);
        self.save();
    }

    pub fn load() -> Self {
        let Some(path) = crate::config::app_dir().map(|dir| dir.join("connection.toml")) else {
            return Self::default();
        };
        let mut connection: Self = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default();
        connection.path = Some(path);
        connection
    }

    pub fn persistent(&self) -> bool {
        self.path.is_some()
    }

    pub fn set_server(&mut self, server: Option<String>, signed_out: bool) {
        self.server = server;
        self.signed_out = signed_out;
        self.save();
    }

    /// Switches the window's language and remembers it. An empty code follows the system.
    pub fn set_language(&mut self, code: &str) {
        self.language = code.to_owned();
        crate::i18n::set(code);
        self.save();
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        let Some(parent) = path.parent() else { return };
        let Ok(value) = toml::to_string(self) else {
            return;
        };
        let tmp = path.with_extension("tmp");
        if let Err(e) = std::fs::create_dir_all(parent)
            .and_then(|()| std::fs::write(&tmp, value))
            .and_then(|()| std::fs::rename(tmp, path))
        {
            eprintln!("lumen: could not save connection settings: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Backend;

    #[test]
    fn existing_devices_default_to_silo_and_persist_their_backend() {
        let previous =
            "device = 'stable-id'\nserver = 'https://media.example.org'\nsigned_out = true";
        let saved: Connection = toml::from_str(previous).unwrap();
        assert_eq!(saved.backend, Backend::Silo);
        assert!(!saved.tv_mode);
        assert!(saved.signed_out);
        let text = toml::to_string(&saved).unwrap();
        assert!(text.contains("backend = \"silo\""));
        let loaded: Connection = toml::from_str(&text).unwrap();
        assert_eq!(loaded.device, "stable-id");
        assert!(loaded.signed_out);
        // Someone's own language code must not cost them the saved login.
        let odd: Connection = toml::from_str("device = 'stable-id'\nlanguage = 'tlh'").unwrap();
        assert_eq!(odd.device, "stable-id");
        assert_eq!(loaded.language, "", "older files follow the system");
        // Never reinterpret another backend's saved login as Silo.
        assert!(toml::from_str::<Connection>(&text.replace("\"silo\"", "\"other\"")).is_err());
    }
}
