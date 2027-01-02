use super::{self as theme, Mode, ThemeDef};
/// A theme and the original family to reset to after editing its colours.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeChoice {
    pub theme: ThemeDef,
    pub base: Option<String>,
}

impl ThemeChoice {
    pub fn new(theme: ThemeDef) -> Self {
        Self { theme, base: None }
    }

    pub fn card(&self) -> &str {
        // Legacy edits shared one name and used their base to distinguish the two modes.
        if self.theme.name == theme::OWN_THEME {
            return self.base.as_deref().unwrap_or(&self.theme.name);
        }
        &self.theme.name
    }
}

/// The Appearance settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub mode: Mode,
    /// Both modes share one editable copy until the user pairs different cards.
    pub primary: ThemeChoice,
    pub light_override: Option<ThemeChoice>,
    /// Preferred light and dark variants, by name so files can be reordered.
    pub variants: [String; 2],
    /// Detail pages borrow a colour from the poster.
    pub tint_with_artwork: bool,
    /// Fine noise over dark scrims. It hides banding in gradients.
    pub grain: bool,
}

impl Appearance {
    pub fn choice(&self, dark: bool) -> &ThemeChoice {
        match &self.light_override {
            Some(light) if !dark => light,
            _ => &self.primary,
        }
    }

    pub fn choice_mut(&mut self, dark: bool) -> &mut ThemeChoice {
        match &mut self.light_override {
            Some(light) if !dark => light,
            _ => &mut self.primary,
        }
    }

    pub fn index(&self, dark: bool) -> usize {
        self.choice(dark)
            .theme
            .index(dark, &self.variants[dark as usize])
    }

    pub fn variant(&self, dark: bool) -> &theme::Variant {
        &self.choice(dark).theme.variants[self.index(dark)]
    }

    /// A circle assigns just its own mode. Keep the other mode's edits intact.
    pub fn select_variant(&mut self, choice: ThemeChoice, index: usize) {
        let v = &choice.theme.variants[index];
        let dark = v.dark();
        self.variants[dark as usize] = v.name.clone();
        if self.choice(dark).card() == choice.card() {
            return;
        }
        if self.choice(!dark).card() == choice.card() {
            self.primary = choice;
            self.light_override = None;
        } else if dark {
            self.light_override = Some(self.choice(false).clone());
            self.primary = choice;
        } else {
            self.light_override = Some(choice);
        }
    }

    /// Clicking the card applies its family to both modes.
    pub fn select_theme(&mut self, choice: ThemeChoice) {
        for dark in [false, true] {
            if self.choice(dark).card() != choice.card() {
                self.variants[dark as usize].clear();
            }
        }
        self.primary = choice;
        self.light_override = None;
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            mode: Mode::System,
            primary: ThemeChoice::new(theme::presets().remove(0)),
            light_override: None,
            variants: Default::default(),
            tint_with_artwork: false,
            grain: true,
        }
    }
}
