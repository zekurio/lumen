//! The one folder Lumen keeps its settings and themes in, and first-launch migration.
//!
//! | Path | Contents |
//! | --- | --- |
//! | `connection.toml` | Server, playback preferences and shortcuts |
//! | `appearance.toml` | The Appearance settings |
//! | `updates.toml` | Update preferences and last verified feed versions |
//! | `themes/` | Theme files, watched while Lumen runs |
//!
//! Artwork goes to the system's cache folder instead. See `artwork.rs`.
use std::io;
use std::path::{Path, PathBuf};

fn absolute(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Lumen's folder. Everything worth keeping goes in here, apart from the login in the keyring.
/// - On Windows: `%APPDATA%\lumen`, falling back to `%USERPROFILE%\AppData\Roaming\lumen`.
/// - On macOS: `~/Library/Application Support/dev.zekurio.Lumen`. It does not read
///   `XDG_CONFIG_HOME`, which a terminal has and the Dock does not.
/// - Elsewhere: `$XDG_CONFIG_HOME/lumen`, falling back to `~/.config/lumen`.
pub(crate) fn app_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        windows_dir(absolute("APPDATA"), absolute("USERPROFILE"))
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| macos_dir(&home))
    } else {
        xdg_dir(absolute("XDG_CONFIG_HOME"), absolute("HOME"))
    }
}

fn windows_dir(appdata: Option<PathBuf>, userprofile: Option<PathBuf>) -> Option<PathBuf> {
    appdata
        .or_else(|| userprofile.map(|home| home.join("AppData").join("Roaming")))
        .map(|dir| dir.join("lumen"))
}

fn macos_dir(home: &Path) -> PathBuf {
    home.join("Library")
        .join("Application Support")
        .join(crate::ID)
}

fn xdg_dir(xdg_config_home: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg_config_home
        .or_else(|| home.map(|home| home.join(".config")))
        .map(|dir| dir.join("lumen"))
}

/// Only the real desktop launch imports preferences. Headless scenes may
/// display the settings path, but must never copy or save anything.
pub(crate) fn import_preferences() {
    let Some(dir) = app_dir() else { return };
    let mut sources = Vec::new();
    if cfg!(target_os = "macos") {
        // Earlier builds also used these folders on macOS.
        sources.extend(xdg_dir(absolute("XDG_CONFIG_HOME"), None));
        sources.extend(xdg_dir(None, absolute("HOME")));
    }
    sources.push(dir.with_file_name("korn"));
    if let Some(source) = sources.iter().find(|source| source.is_dir())
        && let Err(error) = import_previous(source, &dir)
    {
        eprintln!("lumen: could not import previous preferences: {error}");
    }
}

/// Publish all known preferences together. Leave the old directory untouched
/// and never merge stale settings into an existing installation.
fn import_previous(source: &Path, dest: &Path) -> io::Result<()> {
    if dest.try_exists()? || !source.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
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

/// The `*.toml` files of `dir`, sorted by file name. Hidden files are skipped.
pub(crate) fn theme_files(dir: &Path) -> Vec<PathBuf> {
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
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    /// A folder under the system temp dir that is removed when dropped.
    pub(crate) struct TempDir(pub(crate) PathBuf);

    impl TempDir {
        pub(crate) fn new(label: &str) -> Self {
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
        import_previous(&old, &new).unwrap();
        assert!(!new.exists());

        fs::create_dir_all(old.join("themes")).unwrap();
        fs::write(old.join("themes/custom.toml"), "name = 'Orion'").unwrap();
        fs::write(old.join("themes/.hidden.toml"), "ignored").unwrap();
        fs::write(old.join("appearance.toml"), "mode = 'light'").unwrap();
        fs::write(old.join("connection.toml"), "device = 'desktop'").unwrap();
        fs::write(old.join("unrelated"), "ignored").unwrap();
        import_previous(&old, &new).unwrap();
        assert_eq!(
            fs::read_to_string(new.join("appearance.toml")).unwrap(),
            "mode = 'light'"
        );
        assert_eq!(
            fs::read_to_string(new.join("connection.toml")).unwrap(),
            "device = 'desktop'"
        );
        assert_eq!(
            fs::read_to_string(new.join("themes/custom.toml")).unwrap(),
            "name = 'Orion'"
        );
        assert!(!new.join("themes/.hidden.toml").exists());
        assert!(!new.join("unrelated").exists());

        fs::write(new.join("connection.toml"), "signed_out = true").unwrap();
        import_previous(&old, &new).unwrap();
        assert_eq!(
            fs::read_to_string(new.join("connection.toml")).unwrap(),
            "signed_out = true"
        );
        assert_eq!(
            fs::read_to_string(old.join("connection.toml")).unwrap(),
            "device = 'desktop'"
        );
    }

    #[test]
    fn each_system_has_one_folder() {
        let home = PathBuf::from("/home/lena");
        let xdg = PathBuf::from("/custom");
        assert_eq!(
            xdg_dir(None, Some(home.clone())),
            Some(home.join(".config").join("lumen"))
        );
        assert_eq!(
            xdg_dir(Some(xdg.clone()), Some(home.clone())),
            Some(xdg.join("lumen"))
        );
        assert_eq!(xdg_dir(None, None), None);

        // The folder keeps its name in every language of the window.
        crate::i18n::set("de");
        assert_eq!(
            macos_dir(&home),
            home.join("Library")
                .join("Application Support")
                .join("dev.zekurio.Lumen")
        );

        let appdata = PathBuf::from(r"C:\Users\Alice\AppData\Roaming");
        let profile = PathBuf::from(r"C:\Users\Alice");
        assert_eq!(
            windows_dir(Some(appdata.clone()), Some(profile.clone())),
            Some(appdata.join("lumen"))
        );
        assert_eq!(
            windows_dir(None, Some(profile.clone())),
            Some(profile.join("AppData").join("Roaming").join("lumen"))
        );
        assert_eq!(windows_dir(None, None), None);
    }

    #[test]
    fn preferences_move_into_a_folder_whose_parent_is_missing() {
        let home = TempDir::new("macos-migration");
        let old = xdg_dir(None, Some(home.0.clone())).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("connection.toml"), "device = 'desktop'").unwrap();
        let new = macos_dir(&home.0);
        import_previous(&old, &new).unwrap();
        assert_eq!(
            std::fs::read_to_string(new.join("connection.toml")).unwrap(),
            "device = 'desktop'"
        );
    }
}
