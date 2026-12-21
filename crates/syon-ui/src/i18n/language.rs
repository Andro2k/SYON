//! Idiomas que trae la interfaz: el español, que es el de origen y respalda a los demás, y el inglés. Añadir otro es
//! añadir una variante aquí y la carpeta `assets/i18n/<id>/` con los mismos archivos.

use syon_app::UiSettings;
use unic_langid::LanguageIdentifier;

mod generated {
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

/// Un idioma de la interfaz. El número de la variante indexa los paquetes de textos, así que el orden de `ALL` y el de
/// las variantes tienen que coincidir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Language {
    Spanish,
    English,
}

impl Language {
    /// Idioma en que se escribe la interfaz y que respalda a los demás.
    pub(crate) const DEFAULT: Self = Self::Spanish;
    /// Todos los idiomas, en el orden de las variantes.
    pub(crate) const ALL: [Self; 2] = [Self::Spanish, Self::English];

    /// Nombre de su carpeta en `assets/i18n/`.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// Etiqueta de idioma para las reglas de plurales y de formato de números.
    pub(crate) fn tag(self) -> LanguageIdentifier {
        match self {
            Self::Spanish => "es".parse().expect("«es» es una etiqueta de idioma válida"),
            Self::English => "en".parse().expect("«en» es una etiqueta de idioma válida"),
        }
    }

    /// Nombre del idioma en el propio idioma, para el selector de Ajustes.
    pub(crate) const fn native_name(self) -> &'static str {
        match self {
            Self::Spanish => "Español",
            Self::English => "English",
        }
    }

    /// El idioma que pide `[ui] language`: el código de uno de los que trae la aplicación, o «system» para seguir al
    /// idioma del sistema operativo. Un código desconocido o vacío da el idioma por defecto.
    pub(crate) fn from_setting(value: &str) -> Self {
        Self::resolve(value, sys_locale::get_locale)
    }

    /// Como `from_setting`, con la configuración regional del sistema como argumento para poder probarla. Solo se
    /// consulta si el ajuste es «system».
    fn resolve(value: &str, system_locale: impl FnOnce() -> Option<String>) -> Self {
        let value = value.trim();
        if value.eq_ignore_ascii_case(UiSettings::SYSTEM) {
            return system_locale()
                .as_deref()
                .and_then(Self::from_locale)
                .unwrap_or(Self::DEFAULT);
        }
        Self::ALL
            .into_iter()
            .find(|language| language.id().eq_ignore_ascii_case(value))
            .unwrap_or(Self::DEFAULT)
    }

    /// Idioma de una configuración regional del sistema (`en-US`, `en_GB.UTF-8`, `es_EC`): el que coincide con su código
    /// de idioma, que es lo que va antes del primer separador. Sin coincidencia (`fr-FR`, `C`) no hay idioma.
    fn from_locale(locale: &str) -> Option<Self> {
        let code = locale.split(['-', '_', '.', '@']).next()?;
        Self::ALL
            .into_iter()
            .find(|language| language.id().eq_ignore_ascii_case(code))
    }

    /// Archivos `.ftl` del idioma, como `(nombre, texto)`.
    pub(super) fn sources(self) -> &'static [(&'static str, &'static str)] {
        generated::sources(self.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ajuste_elige_un_idioma_que_trae_la_aplicacion() {
        assert_eq!(Language::from_setting("es"), Language::Spanish);
        assert_eq!(Language::from_setting(" ES "), Language::Spanish);
        assert_eq!(Language::from_setting("en"), Language::English);
        assert_eq!(Language::from_setting(" EN "), Language::English);
    }

    #[test]
    fn un_idioma_desconocido_o_vacio_da_el_idioma_por_defecto() {
        assert_eq!(Language::from_setting("klingon"), Language::DEFAULT);
        assert_eq!(Language::from_setting(""), Language::DEFAULT);
    }

    #[test]
    fn sistema_sigue_a_la_configuracion_regional_del_sistema() {
        for (locale, expected) in [
            ("en-US", Language::English),
            ("en_GB.UTF-8", Language::English),
            ("EN", Language::English),
            ("es_EC", Language::Spanish),
            ("es-419", Language::Spanish),
        ] {
            let found = Language::resolve("system", || Some(locale.to_owned()));
            assert_eq!(found, expected, "configuración regional {locale}");
        }
        assert_eq!(
            Language::resolve(" SYSTEM ", || Some("en-US".to_owned())),
            Language::English
        );
    }

    #[test]
    fn sistema_sin_un_idioma_que_traiga_la_aplicacion_da_el_idioma_por_defecto() {
        for locale in [Some("fr-FR"), Some("C"), Some("POSIX"), Some(""), None] {
            let found = Language::resolve("system", || locale.map(str::to_owned));
            assert_eq!(
                found,
                Language::DEFAULT,
                "configuración regional {locale:?}"
            );
        }
    }

    #[test]
    fn un_idioma_elegido_no_consulta_al_sistema() {
        let found = Language::resolve("es", || unreachable!("no se consulta el sistema"));
        assert_eq!(found, Language::Spanish);
        let found = Language::resolve("en", || unreachable!("no se consulta el sistema"));
        assert_eq!(found, Language::English);
    }

    #[test]
    fn el_orden_de_all_sigue_al_de_las_variantes() {
        for (index, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(language as usize, index);
        }
    }

    #[test]
    fn cada_idioma_tiene_su_carpeta_en_assets() {
        for language in Language::ALL {
            assert!(
                !language.sources().is_empty(),
                "assets/i18n/{}/ no tiene archivos .ftl",
                language.id()
            );
        }
    }

    #[test]
    fn cada_idioma_tiene_nombre_propio() {
        for language in Language::ALL {
            assert!(!language.native_name().is_empty());
        }
    }
}
