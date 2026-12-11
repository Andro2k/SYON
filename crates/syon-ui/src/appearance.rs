//! Lo que sale de `[ui]` en `settings.toml`: el tema, el idioma y el segundo plano (ADR-0044).
//!
//! Los temas se leen de la carpeta `themes`, junto a `settings.toml`; la primera vez que se crea, se copian ahí los tres
//! conjuntos que trae la aplicación (`assets/themes/`). El registro de GPUI Kit vigila la carpeta, así que un tema
//! importado aparece sin reiniciar.

use crate::i18n::{Language, set as set_language, t};
use gpui_kit::component::{Theme, ThemeRegistry};
use gpui_kit::{App, Global, SharedString, Window};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use syon_app::UiSettings;

/// Conjuntos de temas que trae la aplicación: nombre de archivo y contenido.
const DEFAULT_THEMES: [(&str, &str); 6] = [
    (
        "catppuccin.json",
        include_str!("../../../assets/themes/catppuccin.json"),
    ),
    (
        "gruvbox.json",
        include_str!("../../../assets/themes/gruvbox.json"),
    ),
    (
        "tokyonight.json",
        include_str!("../../../assets/themes/tokyonight.json"),
    ),
    (
        "macos-classic.json",
        include_str!("../../../assets/themes/macos-classic.json"),
    ),
    (
        "mellifluous.json",
        include_str!("../../../assets/themes/mellifluous.json"),
    ),
    (
        "rosa-pastel.json",
        include_str!("../../../assets/themes/rosa-pastel.json"),
    ),
];

/// Archivo de la carpeta de temas que anota cuáles ya se copiaron.
const INSTALLED: &str = ".instalados";

/// Cuántos temas de [`DEFAULT_THEMES`] se copiaban antes de existir [`INSTALLED`].
const BEFORE_INSTALLED: usize = 5;

/// Los ajustes de la interfaz que están aplicados ahora, para que quien reacciona a un evento ajeno (la recarga de los
/// temas, un cambio del aspecto del sistema) sepa qué tema se eligió.
struct CurrentUi(UiSettings);

impl Global for CurrentUi {}

/// Si cerrar la ventana la minimiza en lugar de salir.
struct KeepInBackground(bool);

impl Global for KeepInBackground {}

/// Copia a la carpeta de temas los que trae la aplicación y aún no se habían copiado nunca. Los ya anotados no se vuelven
/// a escribir, para respetar lo que el usuario edite o borre.
pub(crate) fn install_default_themes(dir: &Path) -> io::Result<()> {
    let existed = dir.exists();
    fs::create_dir_all(dir)?;
    let marker = dir.join(INSTALLED);
    let known = match fs::read_to_string(&marker) {
        Ok(known) => known,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let before = if existed { BEFORE_INSTALLED } else { 0 };
            DEFAULT_THEMES[..before]
                .iter()
                .map(|(name, _)| format!("{name}\n"))
                .collect()
        }
        Err(error) => return Err(error),
    };
    for (name, content) in DEFAULT_THEMES {
        let target = dir.join(name);
        if !known.lines().any(|line| line == name) && !target.exists() {
            fs::write(target, content)?;
        }
    }
    let all: String = DEFAULT_THEMES
        .iter()
        .map(|(name, _)| format!("{name}\n"))
        .collect();
    fs::write(marker, all)
}

/// Prepara la carpeta de temas y empieza a vigilarla. Un fallo no impide arrancar: se queda con los temas por defecto de
/// GPUI Kit y lo dice en el registro.
pub(crate) fn watch_themes(dir: PathBuf, cx: &mut App) {
    if let Err(error) = install_default_themes(&dir) {
        log::warn!("temas: no se pudo preparar {}: {error}", dir.display());
    }
    let shown = dir.display().to_string();
    let watching = ThemeRegistry::watch_dir(dir, cx, |cx| {
        // Al recargar, el tema elegido puede haber aparecido, cambiado o desaparecido.
        if let Some(ui) = cx
            .try_global::<CurrentUi>()
            .map(|current| current.0.clone())
        {
            apply_theme(&ui, None, cx);
        }
    });
    if let Err(error) = watching {
        log::warn!("temas: no se pudo vigilar {shown}: {error}");
    }
}

/// Aplica el tema, el idioma y el segundo plano de `ui` y redibuja las ventanas.
pub(crate) fn apply(ui: &UiSettings, window: Option<&mut Window>, cx: &mut App) {
    set_language(Language::from_setting(&ui.language));
    cx.set_global(KeepInBackground(ui.keep_in_background));
    cx.set_global(CurrentUi(ui.clone()));
    apply_theme(ui, window, cx);
    cx.refresh_windows();
}

/// Aplica el tema elegido; si no hay ninguno con ese nombre, o se eligió el del sistema, sigue al del sistema.
fn apply_theme(ui: &UiSettings, window: Option<&mut Window>, cx: &mut App) {
    let chosen = if ui.theme == UiSettings::SYSTEM {
        None
    } else {
        let found = ThemeRegistry::global(cx)
            .themes()
            .get(&SharedString::from(ui.theme.clone()))
            .cloned();
        if found.is_none() {
            log::warn!(
                "temas: no hay ningún tema llamado «{}»; se sigue al del sistema",
                ui.theme
            );
        }
        found
    };
    match chosen {
        Some(config) => Theme::update(cx, |theme| theme.apply_config(&config)),
        None => {
            let registry = ThemeRegistry::global(cx);
            let light = registry.default_light_theme().clone();
            let dark = registry.default_dark_theme().clone();
            Theme::update(cx, |theme| {
                theme.light_theme = light;
                theme.dark_theme = dark;
            });
            Theme::sync_system_appearance(window, cx);
        }
    }
}

/// `true` si el tema sigue al del sistema, y por tanto un cambio del aspecto del sistema debe reflejarse.
pub(crate) fn follows_system_theme(cx: &App) -> bool {
    cx.try_global::<CurrentUi>()
        .is_none_or(|current| current.0.theme == UiSettings::SYSTEM)
}

/// `true` si cerrar la ventana debe minimizarla en lugar de salir.
pub(crate) fn keeps_in_background(cx: &App) -> bool {
    cx.try_global::<KeepInBackground>()
        .is_some_and(|keep| keep.0)
}

/// Las opciones del selector de tema: «Sistema» y cada tema cargado, claros primero. Valor y texto a mostrar.
pub(crate) fn theme_choices(cx: &App) -> Vec<(SharedString, SharedString)> {
    let mut choices = vec![(
        SharedString::from(UiSettings::SYSTEM),
        SharedString::from(t!("settings-theme-system")),
    )];
    choices.extend(
        ThemeRegistry::global(cx)
            .sorted_themes()
            .into_iter()
            .filter(|theme| !theme.is_default)
            .map(|theme| (theme.name.clone(), theme.name.clone())),
    );
    choices
}

/// Las opciones del selector de idioma: «Sistema» y cada idioma que trae la aplicación. Valor y texto a mostrar.
pub(crate) fn language_choices() -> Vec<(SharedString, SharedString)> {
    let mut choices = vec![(
        SharedString::from(UiSettings::SYSTEM),
        SharedString::from(t!("settings-language-system")),
    )];
    choices.extend(Language::ALL.into_iter().map(|language| {
        (
            SharedString::from(language.id()),
            SharedString::from(language.native_name()),
        )
    }));
    choices
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("syon-ui-{name}-{}", std::process::id()))
    }

    #[test]
    fn la_primera_vez_se_copian_los_tres_conjuntos_de_temas() {
        let dir = temp_dir("themes-first").join("themes");
        let _ = fs::remove_dir_all(&dir);
        install_default_themes(&dir).unwrap();
        for (name, content) in DEFAULT_THEMES {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), content);
        }
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn una_carpeta_anterior_solo_recibe_los_temas_nuevos() {
        let dir = temp_dir("themes-upgrade").join("themes");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        install_default_themes(&dir).unwrap();
        assert!(dir.join("rosa-pastel.json").exists());
        assert!(!dir.join("gruvbox.json").exists());
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn despues_no_se_vuelve_a_escribir_nada() {
        let dir = temp_dir("themes-again").join("themes");
        let _ = fs::remove_dir_all(&dir);
        install_default_themes(&dir).unwrap();
        fs::write(dir.join("catppuccin.json"), "editado").unwrap();
        fs::remove_file(dir.join("gruvbox.json")).unwrap();
        install_default_themes(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("catppuccin.json")).unwrap(),
            "editado"
        );
        assert!(!dir.join("gruvbox.json").exists());
        let _ = fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn los_temas_que_trae_la_aplicacion_son_json_con_temas() {
        for (name, content) in DEFAULT_THEMES {
            assert!(content.trim_start().starts_with('{'), "{name}");
            assert!(content.contains("\"themes\""), "{name}");
        }
    }

    #[test]
    fn el_selector_de_idioma_ofrece_sistema_y_los_que_trae_la_aplicacion() {
        let choices = language_choices();
        assert_eq!(choices[0].0.as_ref(), UiSettings::SYSTEM);
        assert_eq!(choices.len(), 1 + Language::ALL.len());
        assert!(
            choices
                .iter()
                .any(|(id, name)| id.as_ref() == "es" && name.as_ref() == "Español")
        );
    }
}
