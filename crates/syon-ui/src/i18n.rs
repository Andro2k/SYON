//! Idioma de la interfaz (ADR-0039). Los textos están en `locales/<idioma>.yml` y se piden con `rust_i18n::t!`; este módulo
//! solo fija el idioma activo y vigila que no falte ninguna clave.

/// Idioma con el que arranca la interfaz y que respalda a los demás.
pub(crate) const DEFAULT_LOCALE: &str = "es";

/// Fija el idioma activo. `gpui_kit::init` puede haber puesto el suyo, por eso se llama justo después.
pub(crate) fn init() {
    rust_i18n::set_locale(DEFAULT_LOCALE);
}

#[cfg(test)]
mod tests {
    use super::DEFAULT_LOCALE;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("se puede leer src") {
            let path = entry.expect("entrada de directorio").path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// Claves de las llamadas al macro de textos que hay en `text`. El inicio de la llamada se arma en dos trozos para que
    /// este mismo archivo no cuente como una llamada.
    fn keys_in(text: &str) -> Vec<String> {
        let needle = ["t", "!(\""].concat();
        let mut keys = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(&needle) {
            let before = rest[..at].chars().next_back();
            let after = &rest[at + needle.len()..];
            let key = after.split('"').next().unwrap_or_default();
            let standalone = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            let looks_like_key = !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
            if standalone && looks_like_key {
                keys.push(key.to_owned());
            }
            rest = after;
        }
        keys
    }

    #[test]
    fn cada_clave_usada_existe_en_el_idioma_por_defecto() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        let mut used = 0;
        let mut missing = Vec::new();
        for file in files {
            let text = fs::read_to_string(&file).expect("se puede leer el archivo");
            for key in keys_in(&text) {
                used += 1;
                // Una clave que falta se devuelve a sí misma.
                if crate::_rust_i18n_translate(DEFAULT_LOCALE, &key) == key.as_str() {
                    missing.push(format!("{} ({})", key, file.display()));
                }
            }
        }
        assert!(used > 0, "no se encontró ninguna clave: la búsqueda falla");
        assert!(missing.is_empty(), "claves sin texto: {missing:#?}");
    }

    #[test]
    fn el_buscador_de_claves_ignora_otras_macros() {
        let sample = ["format", "!(\"hola\") y ", "t", "!(\"nav.chat\")"].concat();
        assert_eq!(keys_in(&sample), ["nav.chat"]);
    }
}
