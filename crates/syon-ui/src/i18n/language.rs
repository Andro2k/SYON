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
    pub(super) fn sources(self) -> &'static [(&'static str, &'static str)] {
        generated::sources(self.id())
    }
}
