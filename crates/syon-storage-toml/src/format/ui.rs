//! Sección `[ui]` de `settings.toml`: tema, idioma, segundo plano, búsqueda de actualizaciones y estado de la
//! bienvenida de la interfaz (ADR-0044).

use serde::Serialize;
use syon_app::UiSettings;
use toml::Table;

/// Sección `[ui]`. Los textos se leen tal cual: qué temas e idiomas existen lo sabe la interfaz, y un valor que ya no
/// existe vuelve al del sistema sin descartar la sección.
#[derive(Serialize)]
pub(super) struct UiSection {
    theme: String,
    language: String,
    keep_in_background: bool,
    check_updates: bool,
    auto_install_updates: bool,
    onboarding_done: bool,
}

impl UiSection {
    pub(super) fn parse(table: &Table) -> Result<UiSettings, String> {
        let mut section = Self::default();
        if let Some(theme) = super::read::<String>(table, &["ui", "theme"])? {
            section.theme = theme;
        }
        if let Some(language) = super::read::<String>(table, &["ui", "language"])? {
            section.language = language;
        }
        if let Some(keep) = super::read::<bool>(table, &["ui", "keep_in_background"])? {
            section.keep_in_background = keep;
        }
        if let Some(check) = super::read::<bool>(table, &["ui", "check_updates"])? {
            section.check_updates = check;
        }
        if let Some(auto) = super::read::<bool>(table, &["ui", "auto_install_updates"])? {
            section.auto_install_updates = auto;
        }
        if let Some(done) = super::read::<bool>(table, &["ui", "onboarding_done"])? {
            section.onboarding_done = done;
        }
        UiSettings::try_from(section)
    }
}

impl Default for UiSection {
    fn default() -> Self {
        Self::from(&UiSettings::default())
    }
}

impl From<&UiSettings> for UiSection {
    fn from(settings: &UiSettings) -> Self {
        Self {
            theme: settings.theme.clone(),
            language: settings.language.clone(),
            keep_in_background: settings.keep_in_background,
            check_updates: settings.check_updates,
            auto_install_updates: settings.auto_install_updates,
            onboarding_done: settings.onboarding_done,
        }
    }
}

impl TryFrom<UiSection> for UiSettings {
    type Error = String;

    fn try_from(section: UiSection) -> Result<Self, Self::Error> {
        let theme = section.theme.trim();
        if theme.is_empty() {
            return Err(format!(
                "ui.theme: no puede estar vacío (usa \"{}\" para seguir al sistema)",
                Self::SYSTEM
            ));
        }
        let language = section.language.trim();
        if language.is_empty() {
            return Err(format!(
                "ui.language: no puede estar vacío (usa \"{}\" para seguir al sistema)",
                Self::SYSTEM
            ));
        }
        Ok(Self {
            theme: theme.to_owned(),
            language: language.to_owned(),
            keep_in_background: section.keep_in_background,
            check_updates: section.check_updates,
            auto_install_updates: section.auto_install_updates,
            onboarding_done: section.onboarding_done,
        })
    }
}
