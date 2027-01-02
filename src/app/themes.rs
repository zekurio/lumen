//! Live theme edits. The window shows the latest colours while writes run off-thread.

use std::collections::HashMap;
use std::path::PathBuf;

use rune::Tx;

use super::State;
use crate::theme::file::{self, Loaded, Original};
use crate::theme::{self, ThemeDef};
use crate::ui::kit::overlay::Toast;

#[derive(Default)]
pub struct Edits {
    pub files: HashMap<String, Original>,
    /// Import, rename and colour writes share the same folder. Run one at a time.
    pub saving: bool,
    next_write: f64,
    pending: Vec<Pending>,
}

struct Pending {
    theme: ThemeDef,
    /// Compare against the file at the start of the edit, not a later folder scan.
    original: Option<Original>,
}

impl Edits {
    pub fn pending(&self, name: &str) -> bool {
        self.pending.iter().any(|edit| edit.theme.name == name)
    }

    pub fn busy(&self) -> bool {
        self.saving || !self.pending.is_empty()
    }
}

fn put(themes: &mut Vec<ThemeDef>, theme: &ThemeDef) {
    if let Some(def) = themes
        .iter_mut()
        .find(|d| d.name.eq_ignore_ascii_case(&theme.name))
    {
        *def = theme.clone();
    } else {
        themes.push(theme.clone());
    }
}

impl State {
    pub fn themes_dir(&self) -> Option<PathBuf> {
        self.saved_appearance
            .as_ref()?
            .0
            .parent()
            .map(|p| p.join("themes"))
    }

    /// Follow changes to the chosen files without losing newer slider input.
    pub fn set_theme_files(&mut self, loaded: Loaded) {
        let mut themes = theme::presets();
        themes.extend(loaded.themes);
        for edit in &self.theme_edits.pending {
            put(&mut themes, &edit.theme);
        }
        for choice in
            std::iter::once(&mut self.appearance.primary).chain(&mut self.appearance.light_override)
        {
            let matches = |def: &&ThemeDef| def.name.eq_ignore_ascii_case(&choice.theme.name);
            if let Some(after) = themes.iter().find(matches)
                && self.themes.iter().find(matches) != Some(after)
            {
                choice.theme = after.clone();
            }
        }
        self.themes = themes;
        self.theme_edits.files = loaded.files;
        self.theme_problems = loaded.problems;
    }

    /// Coalesce changes made during a drag, even if the user switches cards before the write.
    pub fn stage_theme(&mut self, theme: &ThemeDef) {
        put(&mut self.themes, theme);
        let edits = &mut self.theme_edits;
        if let Some(edit) = edits
            .pending
            .iter_mut()
            .find(|e| e.theme.name == theme.name)
        {
            edit.theme = theme.clone();
        } else {
            edits.pending.push(Pending {
                theme: theme.clone(),
                original: edits.files.get(&theme.name).cloned(),
            });
        }
    }

    /// Keep both mode assignments, including any edits made during the rename.
    pub fn theme_renamed(&mut self, old: &str, name: &str, loaded: Loaded) {
        for choice in
            std::iter::once(&mut self.appearance.primary).chain(&mut self.appearance.light_override)
        {
            if choice.theme.name == old {
                choice.theme.name = name.to_owned();
            }
            if choice.base.as_deref() == Some(old) {
                choice.base = Some(name.to_owned());
            }
        }
        for edit in &mut self.theme_edits.pending {
            if edit.theme.name == old {
                edit.theme.name = name.to_owned();
                edit.original = loaded.files.get(name).cloned();
            }
        }
        self.set_theme_files(loaded);
    }

    pub(super) fn save_theme_edits(&mut self, now: f64, tx: &mut Tx) {
        let edits = &self.theme_edits;
        let Some(edit) = edits.pending.first() else {
            return;
        };
        if edits.saving {
            return;
        }
        if now < edits.next_write {
            tx.wake_at(edits.next_write);
            return;
        }
        let Some(dir) = self.themes_dir() else { return };
        let theme = edit.theme.clone();
        let original = edit.original.clone();
        self.theme_edits.saving = true;
        self.theme_edits.next_write = now + 0.2;
        self.jobs.run(
            move || {
                let result = match original {
                    Some(file) => file.save_colours(&theme),
                    None => file::install(&dir, &theme),
                };
                // The folder watcher will sort new cards. Don't rescan every file on each drag.
                (theme, result.map_err(|e| (e, file::load_dir(&dir))))
            },
            |s, (written, result), tx| {
                let edits = &mut s.theme_edits;
                edits.saving = false;
                if result.is_err() || edits.pending[0].theme == written {
                    edits.pending.remove(0);
                } else {
                    // The next change must compare against exactly what we wrote.
                    edits.pending[0].original = result.as_ref().ok().cloned();
                }
                match result {
                    Ok(file) => {
                        edits.files.insert(written.name, file);
                    }
                    Err((error, loaded)) => {
                        s.set_theme_files(loaded);
                        s.toasts.push(Toast::error(error.to_string()), tx);
                    }
                }
            },
        );
    }
}
