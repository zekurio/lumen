//! Desktop preference locations and first-launch migration.
use std::io;
use std::path::{Path, PathBuf};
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
        assert_eq!(
            fs::read_to_string(new.join("themes/custom.toml")).unwrap(),
            "name = 'Orion'"
        );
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
