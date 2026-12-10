//! Idiomas que trae la interfaz. Hoy solo el español (D5 del diseño 016); añadir otro es añadir una variante aquí y
//! la carpeta `assets/i18n/<id>/`.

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
}

impl Language {
    /// Idioma en que se escribe la interfaz y que respalda a los demás.
    pub(crate) const DEFAULT: Self = Self::Spanish;
    /// Todos los idiomas, en el orden de las variantes.
    pub(crate) const ALL: [Self; 1] = [Self::Spanish];

    /// Nombre de su carpeta en `assets/i18n/`.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Spanish => "es",
        }
    }

    /// Etiqueta de idioma para las reglas de plurales y de formato de números.
    pub(crate) fn tag(self) -> LanguageIdentifier {
        match self {
            Self::Spanish => "es".parse().expect("«es» es una etiqueta de idioma válida"),
        }
    }

    /// Archivos `.ftl` del idioma, como `(nombre, texto)`.
    /// Nombre del idioma en el propio idioma, para el selector de Ajustes.
    pub(crate) const fn native_name(self) -> &'static str {
        match self {
            Self::Spanish => "Español",
        }
    }

    /// El idioma que pide `[ui] language`: el código de uno de los que trae la aplicación. «system», un código
    /// desconocido o vacío dan el idioma por defecto, porque hoy no hay otro que detectar del sistema.
    pub(crate) fn from_setting(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|language| language.id().eq_ignore_ascii_case(value.trim()))
            .unwrap_or(Self::DEFAULT)
    }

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
    }

    #[test]
    fn sistema_o_un_idioma_desconocido_dan_el_idioma_por_defecto() {
        assert_eq!(Language::from_setting("system"), Language::DEFAULT);
        assert_eq!(Language::from_setting("klingon"), Language::DEFAULT);
        assert_eq!(Language::from_setting(""), Language::DEFAULT);
    }

    #[test]
    fn cada_idioma_tiene_nombre_propio() {
        for language in Language::ALL {
            assert!(!language.native_name().is_empty());
        }
    }
}
