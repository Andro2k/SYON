//! Lo que sale de `[ui]` en `settings.toml`: el tema, el idioma y el segundo plano (ADR-0044).
//!
//! Los temas que trae la aplicación (`assets/themes/`) van dentro del ejecutable y se cargan en memoria. La carpeta
//! `themes`, junto a `settings.toml`, queda para los del usuario; uno con el mismo nombre gana al incrustado. El
//! registro de GPUI Kit vigila la carpeta, así que un tema importado aparece sin reiniciar.

use crate::i18n::{Language, set as set_language, t};
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme, ThemeRegistry};
use gpui_kit::{App, Global, SharedString, Window};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use syon_app::UiSettings;

/// Conjuntos de temas que trae la aplicación: nombre de archivo y contenido.
const DEFAULT_THEMES: [(&str, &str); 5] = [
    (
        "catppuccin.json",
        include_str!("../../../assets/themes/catppuccin.json"),
    ),
    (
        "gruvbox.json",
        include_str!("../../../assets/themes/gruvbox.json"),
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

/// Marca que dejaban las versiones que copiaban los temas de la aplicación a la carpeta del usuario.
const INSTALLED: &str = ".instalados";

/// Nombres de los temas incrustados, para saber si una recarga de la carpeta los quitó del registro.
struct EmbeddedThemes(Vec<SharedString>);

impl Global for EmbeddedThemes {}

/// Los ajustes de la interfaz que están aplicados ahora, para que quien reacciona a un evento ajeno (la recarga de los
/// temas, un cambio del aspecto del sistema) sepa qué tema se eligió.
struct CurrentUi(UiSettings);

impl Global for CurrentUi {}

/// Si cerrar la ventana la minimiza en lugar de salir.
struct KeepInBackground(bool);

impl Global for KeepInBackground {}

/// Borra las copias sin editar que dejaron versiones anteriores, que taparían a las incrustadas. Las editadas se
/// quedan. Sin [`INSTALLED`] no toca nada.
fn remove_extracted_themes(dir: &Path) -> io::Result<()> {
    let marker = dir.join(INSTALLED);
    if !marker.try_exists()? {
        return Ok(());
    }
    for (name, content) in DEFAULT_THEMES {
        let copy = dir.join(name);
        match fs::read_to_string(&copy) {
            Ok(text) if text == content => fs::remove_file(copy)?,
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    fs::remove_file(marker)
}

/// Añade al registro los temas incrustados. No sustituye a uno ya cargado con el mismo nombre.
fn load_embedded_themes(cx: &mut App) {
    let registry = ThemeRegistry::global_mut(cx);
    for (name, content) in DEFAULT_THEMES {
        if let Err(error) = registry.load_themes_from_str(content) {
            log::error!("temas: {name} no es válido: {error}");
        }
    }
}

/// `true` si alguno de los incrustados ya no está en el registro.
fn embedded_themes_missing(cx: &App) -> bool {
    let themes = ThemeRegistry::global(cx).themes();
    cx.try_global::<EmbeddedThemes>()
        .is_some_and(|names| names.0.iter().any(|name| !themes.contains_key(name)))
}

/// Vuelve a aplicar el tema elegido: puede haber aparecido, cambiado o desaparecido.
fn reapply_theme(cx: &mut App) {
    if let Some(ui) = cx
        .try_global::<CurrentUi>()
        .map(|current| current.0.clone())
    {
        apply_theme(&ui, None, cx);
    }
}

/// Carga los temas incrustados y vigila la carpeta de los del usuario. Un fallo no impide arrancar: lo dice en el
/// registro.
pub(crate) fn watch_themes(dir: PathBuf, cx: &mut App) {
    if let Err(error) = fs::create_dir_all(&dir).and_then(|()| remove_extracted_themes(&dir)) {
        log::warn!("temas: no se pudo preparar {}: {error}", dir.display());
    }
    let before: Vec<SharedString> = ThemeRegistry::global(cx).themes().keys().cloned().collect();
    load_embedded_themes(cx);
    let embedded = ThemeRegistry::global(cx)
        .themes()
        .keys()
        .filter(|name| !before.contains(name))
        .cloned()
        .collect();
    cx.set_global(EmbeddedThemes(embedded));
    // Cada recarga de la carpeta vacía el registro, así que hay que reponerlos. Comprobar antes evita que esta
    // misma reposición vuelva a avisar sin fin.
    cx.observe_global::<ThemeRegistry>(|cx| {
        if embedded_themes_missing(cx) {
            load_embedded_themes(cx);
            reapply_theme(cx);
        }
    })
    .detach();

    let shown = dir.display().to_string();
    let watching = ThemeRegistry::watch_dir(dir, cx, |cx| {
        // Se llama tras la primera carga, antes de que corra el observador.
        load_embedded_themes(cx);
        reapply_theme(cx);
    });
    if let Err(error) = watching {
        log::warn!("temas: no se pudo vigilar {shown}: {error}");
    }
}

/// Aplica el tema, el idioma y el segundo plano de `ui` y redibuja las ventanas.
pub(crate) fn apply(ui: &UiSettings, window: Option<&mut Window>, cx: &mut App) {
    let language = Language::from_setting(&ui.language);
    set_language(language);
    // Los textos propios de los componentes (como el buscador de Ajustes) siguen el mismo idioma.
    gpui_kit::component::set_locale(language.id());
    cx.set_global(KeepInBackground(ui.keep_in_background));
    cx.set_global(CurrentUi(ui.clone()));
    apply_theme(ui, window, cx);
    // La librería la oculta según el ajuste de Windows, y sin rueda no habría forma de que apareciera.
    Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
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
    fn solo_se_borran_las_copias_sin_editar() {
        let dir = temp_dir("themes-cleanup");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, content) in DEFAULT_THEMES {
            fs::write(dir.join(name), content).unwrap();
        }
        fs::write(dir.join("catppuccin.json"), "editado").unwrap();

        // Sin la marca, los archivos son del usuario aunque coincidan.
        remove_extracted_themes(&dir).unwrap();
        assert!(dir.join("gruvbox.json").exists());

        fs::write(dir.join(INSTALLED), "").unwrap();
        remove_extracted_themes(&dir).unwrap();
        assert!(!dir.join("gruvbox.json").exists());
        assert!(!dir.join(INSTALLED).exists());
        assert!(dir.join("catppuccin.json").exists());
        let _ = fs::remove_dir_all(&dir);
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
