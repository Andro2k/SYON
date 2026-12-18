//! Preferencias de la interfaz: tema, idioma y segundo plano (ADR-0044). Son texto libre porque lo que se puede elegir
//! depende de la interfaz (los temas de la carpeta `themes`, los idiomas que trae); un valor que ya no existe lo resuelve
//! quien lo usa, volviendo al del sistema, sin invalidar el resto de los ajustes.

/// Ajustes de la sección `[ui]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSettings {
    /// Tema: [`UiSettings::SYSTEM`] o el nombre de un tema de la carpeta `themes`.
    pub theme: String,
    /// Idioma: [`UiSettings::SYSTEM`] o el código de un idioma que trae la aplicación.
    pub language: String,
    /// Si cerrar la ventana la minimiza en lugar de salir, para que SYON siga funcionando.
    pub keep_in_background: bool,
    /// Si al abrir se busca una versión nueva y se avisa (diseño 020, D3).
    pub check_updates: bool,
    /// Si una versión nueva que se encuentra al abrir se instala sin preguntar (ADR-0055).
    pub auto_install_updates: bool,
    /// Si el menú de bienvenida ya se terminó o se omitió. Ajustes lo vuelve a poner en `false` para verlo otra vez.
    pub onboarding_done: bool,
}

impl UiSettings {
    /// Valor de `theme` y de `language` que significa «el del sistema».
    pub const SYSTEM: &'static str = "system";
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: Self::SYSTEM.to_owned(),
            language: Self::SYSTEM.to_owned(),
            keep_in_background: false,
            check_updates: true,
            auto_install_updates: false,
            onboarding_done: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn por_defecto_sigue_al_sistema_y_no_se_queda_en_segundo_plano() {
        let ui = UiSettings::default();
        assert_eq!(ui.theme, UiSettings::SYSTEM);
        assert_eq!(ui.language, UiSettings::SYSTEM);
        assert!(!ui.keep_in_background);
        assert!(ui.check_updates);
        assert!(!ui.auto_install_updates);
    }

    #[test]
    fn la_bienvenida_esta_pendiente_por_defecto() {
        assert!(!UiSettings::default().onboarding_done);
    }
}
