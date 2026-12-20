//! The last server and this installation's stable device id. Passwords, PINs
//! and tokens never go in this file. The keyring stores the refresh token.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Connection {
    #[serde(default)]
    pub backend: crate::backend::Backend,
    pub device: String,
    #[serde(default)]
    pub playback: crate::player::Preferences,
    pub server: Option<String>,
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
            playback: Default::default(),
            server: None,
            signed_out: false,
            path: None,
        }
    }
}

impl Connection {
    pub fn load() -> Self {
        let Some(path) = crate::theme::file::config_dir().map(|dir| dir.join("connection.toml"))
        else {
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
        assert!(saved.signed_out);
        let text = toml::to_string(&saved).unwrap();
        assert!(text.contains("backend = \"silo\""));
        let loaded: Connection = toml::from_str(&text).unwrap();
        assert_eq!(loaded.device, "stable-id");
        assert!(loaded.signed_out);
        // Never reinterpret another backend's saved login as Silo.
        assert!(toml::from_str::<Connection>(&text.replace("\"silo\"", "\"other\"")).is_err());
    }
}
