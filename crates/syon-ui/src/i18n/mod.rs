//! Textos de la interfaz con Fluent (ADR-0040), con la misma forma que el crate `i18n` de Sonora: los textos viven en
//! `assets/i18n/<idioma>/<pantalla>.ftl`, se incrustan al compilar, y `t!` (la clave y, si hace falta, argumentos con nombre) busca la clave en el
//! idioma activo y, si falta, en el español. Los plurales y los números los resuelve Fluent con selectores
//! (`{ $count -> [one] ... *[other] ... }`).
//!
//! Regla heredada de Sonora: no se llama a `t!` en un constructor; se guarda la clave y se resuelve al dibujar, para que
//! un cambio de idioma se vea sin reabrir la ventana.

mod language;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentResource, FluentValue};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub(crate) use fluent_bundle::FluentArgs;
pub(crate) use language::Language;

/// Paquete de textos de un idioma, compartible entre hilos.
type Bundle = FluentBundle<FluentResource>;

/// Idioma activo, como índice en `Language::ALL`.
static ACTIVE: AtomicUsize = AtomicUsize::new(Language::DEFAULT as usize);
/// Un paquete por idioma, que se lee la primera vez que una búsqueda lo necesita.
static BUNDLES: [OnceLock<Bundle>; Language::ALL.len()] =
    [const { OnceLock::new() }; Language::ALL.len()];
/// Claves ya avisadas como ausentes, para que una clave que se dibuja en cada fotograma avise una sola vez.
static UNKNOWN: Mutex<BTreeSet<Box<str>>> = Mutex::new(BTreeSet::new());

/// Convierte en valor de Fluent los tipos que `t!` acepta como argumento.
pub(crate) trait Value<'a> {
    fn value(self) -> FluentValue<'a>;
}

macro_rules! values {
    ($($type:ty),* $(,)?) => {
        $(
            impl<'a> Value<'a> for $type {
                fn value(self) -> FluentValue<'a> {
                    FluentValue::from(self)
                }
            }
        )*
    };
}

values![
    i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64, String
];

impl<'a> Value<'a> for &'a str {
    fn value(self) -> FluentValue<'a> {
        FluentValue::from(self)
    }
}

impl<'a> Value<'a> for &'a String {
    fn value(self) -> FluentValue<'a> {
        FluentValue::from(self.as_str())
    }
}

/// Texto de una clave, con argumentos con nombre: `t!("chat-count", count = 3)`. Devuelve un `String`.
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::lookup($key, ::std::option::Option::None)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = $crate::i18n::FluentArgs::new();
        $(
            args.set(stringify!($name), $crate::i18n::Value::value($value));
        )+
        $crate::i18n::lookup($key, ::std::option::Option::Some(&args))
    }};
}
pub(crate) use t;

/// Idioma activo.
pub(crate) fn language() -> Language {
    Language::ALL[ACTIVE.load(Ordering::Relaxed)]
}

/// Cambia el idioma activo.
pub(crate) fn set(language: Language) {
    ACTIVE.store(language as usize, Ordering::Relaxed);
}

/// Fija el idioma con el que arranca la interfaz. `gpui_kit::init` no toca el idioma de este módulo, pero se llama
/// después de él para dejar claro quién manda.
pub(crate) fn init() {
    set(Language::DEFAULT);
}

/// Busca `key` en el idioma activo y, si falta, en el español. Si tampoco está, avisa una vez en el registro y devuelve
/// la propia clave, para que un texto que falta se vea en pantalla en vez de salir vacío.
pub(crate) fn lookup(key: &str, args: Option<&FluentArgs>) -> String {
    let active = language();
    if let Some(text) = format(active, key, args) {
        return text;
    }
    if active != Language::DEFAULT
        && let Some(text) = format(Language::DEFAULT, key, args)
    {
        return text;
    }
    warn_unknown(key);
    key.to_owned()
}

/// Avisa de una clave que falta, solo la primera vez.
fn warn_unknown(key: &str) {
    let Ok(mut unknown) = UNKNOWN.lock() else {
        return;
    };
    if unknown.contains(key) {
        return;
    }
    unknown.insert(key.into());
    log::warn!("i18n: la clave {key} no está en {}", Language::DEFAULT.id());
}

fn format(language: Language, key: &str, args: Option<&FluentArgs>) -> Option<String> {
    let bundle = BUNDLES
        .get(language as usize)?
        .get_or_init(|| bundle(language));
    let pattern = bundle.get_message(key)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    for error in &errors {
        log::warn!("i18n: no se pudo dar formato a {key}: {error}");
    }
    Some(text.into_owned())
}

fn bundle(language: Language) -> Bundle {
    let mut bundle = FluentBundle::new_concurrent(vec![language.tag()]);
    // Sin las marcas Unicode de aislamiento que Fluent pone alrededor de los argumentos: GPUI las dibuja como cuadros.
    bundle.set_use_isolating(false);
    for (name, source) in language.sources() {
        match FluentResource::try_new((*source).to_owned()) {
            Ok(resource) => {
                if let Err(errors) = bundle.add_resource(resource) {
                    for error in errors {
                        log::error!(
                            "i18n: no se pudo cargar {}/{name}.ftl: {error}",
                            language.id()
                        );
                    }
                }
            }
            Err((resource, errors)) => {
                for error in errors {
                    log::error!(
                        "i18n: no se pudo leer {}/{name}.ftl: {error}",
                        language.id()
                    );
                }
                bundle.add_resource_overriding(resource);
            }
        }
    }
    bundle
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
    };

    /// Identificador del mensaje que define `line`, si lo define: al principio de línea, un identificador y un `=`.
    fn message_id(line: &'static str) -> Option<&'static str> {
        let end = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(line.len());
        let (id, rest) = line.split_at(end);
        let named = id.starts_with(|c: char| c.is_ascii_alphabetic());
        (named && rest.trim_start_matches(' ').starts_with('=')).then_some(id)
    }

    /// Identificadores de mensaje que definen los `.ftl` de `language`.
    fn ids(language: Language) -> Vec<&'static str> {
        language
            .sources()
            .iter()
            .flat_map(|&(_, source)| source.lines())
            .filter_map(message_id)
            .collect()
    }

    /// Variables (`$nombre`) que usa cada mensaje de `language`. Un mensaje abarca desde la línea que lo define hasta la
    /// del siguiente, así que cuenta también las líneas de sus selectores; los comentarios no cuentan.
    fn variables(language: Language) -> BTreeMap<&'static str, BTreeSet<&'static str>> {
        let mut found: BTreeMap<&'static str, BTreeSet<&'static str>> = BTreeMap::new();
        for &(_, source) in language.sources() {
            let mut current = None;
            for line in source.lines().filter(|line| !line.starts_with('#')) {
                if let Some(id) = message_id(line) {
                    current = Some(id);
                    found.entry(id).or_default();
                }
                let Some(id) = current else {
                    continue;
                };
                for part in line.split('$').skip(1) {
                    let end = part
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                        .unwrap_or(part.len());
                    if end > 0 {
                        found.entry(id).or_default().insert(&part[..end]);
                    }
                }
            }
        }
        found
    }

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

    /// Claves de las llamadas a `t!` que hay en `text`, también las que `rustfmt` parte en varias líneas. El inicio de
    /// la llamada se arma en dos trozos para que este mismo archivo no cuente como una llamada.
    fn keys_in(text: &str) -> Vec<String> {
        let needle = ["t", "!("].concat();
        let mut keys = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(&needle) {
            let before = rest[..at].chars().next_back();
            let after = &rest[at + needle.len()..];
            let standalone = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            if standalone && let Some(literal) = after.trim_start().strip_prefix('"') {
                let key = literal.split('"').next().unwrap_or_default();
                let looks_like_key = !key.is_empty()
                    && key.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
                    });
                if looks_like_key {
                    keys.push(key.to_owned());
                }
            }
            rest = after;
        }
        keys
    }

    #[test]
    fn el_idioma_por_defecto_trae_textos() {
        assert!(ids(Language::DEFAULT).len() > 50);
    }

    #[test]
    fn los_archivos_ftl_se_leen_sin_errores_ni_ids_repetidos() {
        for language in Language::ALL {
            let mut bundle = FluentBundle::new_concurrent(vec![language.tag()]);
            for (name, source) in language.sources() {
                let resource =
                    FluentResource::try_new((*source).to_owned()).unwrap_or_else(|(_, errors)| {
                        panic!("{}/{name}.ftl: {errors:?}", language.id())
                    });
                bundle
                    .add_resource(resource)
                    .unwrap_or_else(|errors| panic!("{}/{name}.ftl: {errors:?}", language.id()));
            }
        }
    }

    #[test]
    fn cada_mensaje_tiene_valor() {
        for language in Language::ALL {
            let bundle = bundle(language);
            for id in ids(language) {
                assert!(
                    bundle.get_message(id).and_then(|m| m.value()).is_some(),
                    "{id} no tiene valor"
                );
            }
        }
    }

    /// Claves de todas las llamadas a `t!` del código de este crate, con el archivo donde está cada una.
    fn used_keys() -> Vec<(String, PathBuf)> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        let mut used = Vec::new();
        for file in files {
            let text = fs::read_to_string(&file).expect("se puede leer el archivo");
            used.extend(keys_in(&text).into_iter().map(|key| (key, file.clone())));
        }
        assert!(
            !used.is_empty(),
            "no se encontró ninguna clave: la búsqueda falla"
        );
        used
    }

    #[test]
    fn cada_clave_usada_existe_en_el_idioma_por_defecto() {
        let defined = ids(Language::DEFAULT);
        let missing: Vec<String> = used_keys()
            .into_iter()
            .filter(|(key, _)| !defined.contains(&key.as_str()))
            .map(|(key, file)| format!("{key} ({})", file.display()))
            .collect();
        assert!(missing.is_empty(), "claves sin texto: {missing:#?}");
    }

    /// Una clave que solo se arma en tiempo de ejecución no se encuentra aquí: para elegir entre varias, cada una se
    /// escribe literal en su propia llamada a `t!`.
    #[test]
    fn cada_clave_del_idioma_por_defecto_se_usa_en_el_codigo() {
        let used: BTreeSet<String> = used_keys().into_iter().map(|(key, _)| key).collect();
        let unused: Vec<&str> = ids(Language::DEFAULT)
            .into_iter()
            .filter(|id| !used.contains(*id))
            .collect();
        assert!(
            unused.is_empty(),
            "claves que ningún `t!` usa (úsalas o bórralas de los .ftl): {unused:#?}"
        );
    }

    #[test]
    fn cada_idioma_tiene_las_mismas_claves_que_el_idioma_por_defecto() {
        let base: BTreeSet<&str> = ids(Language::DEFAULT).into_iter().collect();
        for language in Language::ALL {
            let own: BTreeSet<&str> = ids(language).into_iter().collect();
            let missing: Vec<_> = base.difference(&own).collect();
            let extra: Vec<_> = own.difference(&base).collect();
            assert!(
                missing.is_empty(),
                "{} no traduce estas claves: {missing:#?}",
                language.id()
            );
            assert!(
                extra.is_empty(),
                "{} tiene claves que {} no tiene: {extra:#?}",
                language.id(),
                Language::DEFAULT.id()
            );
        }
    }

    #[test]
    fn cada_mensaje_usa_las_mismas_variables_en_todos_los_idiomas() {
        let base = variables(Language::DEFAULT);
        for language in Language::ALL {
            let own = variables(language);
            let different: Vec<String> = base
                .iter()
                .filter_map(|(id, expected)| {
                    let found = own.get(id)?;
                    (found != expected).then(|| {
                        format!(
                            "{id}: {} usa {expected:?} y {} usa {found:?}",
                            Language::DEFAULT.id(),
                            language.id()
                        )
                    })
                })
                .collect();
            assert!(different.is_empty(), "variables distintas: {different:#?}");
        }
    }

    #[test]
    fn el_buscador_de_claves_ignora_otras_macros() {
        let sample = ["format", "!(\"hola\") y ", "t", "!(\"nav-chat\")"].concat();
        assert_eq!(keys_in(&sample), ["nav-chat"]);
    }

    #[test]
    fn el_buscador_de_claves_encuentra_las_llamadas_partidas_en_varias_lineas() {
        let sample = ["t", "!(\n    \"status-platform\",\n    platform = name\n)"].concat();
        assert_eq!(keys_in(&sample), ["status-platform"]);
    }

    #[test]
    fn los_plurales_eligen_la_categoria_correcta() {
        for (count, text) in [
            (0, "0 mensajes"),
            (1, "1 mensaje"),
            (2, "2 mensajes"),
            (5, "5 mensajes"),
        ] {
            assert_eq!(t!("chat-count", count = count), text);
        }
    }

    #[test]
    fn el_contador_con_descartados_concuerda_cada_numero() {
        assert_eq!(
            t!("chat-count-with-evicted", shown = 1, evicted = 2),
            "1 mensaje · 2 antiguos descartados"
        );
        assert_eq!(
            t!("chat-count-with-evicted", shown = 10, evicted = 1),
            "10 mensajes · 1 antiguo descartado"
        );
    }

    /// Texto de `key` en inglés con argumentos numéricos. Pide el idioma a `format` en vez de cambiar el activo, porque el
    /// activo es global y las pruebas corren en paralelo.
    fn english(key: &str, args: &[(&str, i64)]) -> String {
        let mut fluent_args = FluentArgs::new();
        for &(name, value) in args {
            fluent_args.set(name, value);
        }
        format(Language::English, key, Some(&fluent_args)).expect("la clave existe en inglés")
    }

    #[test]
    fn los_plurales_en_ingles_eligen_la_categoria_correcta() {
        for (count, text) in [(0, "0 messages"), (1, "1 message"), (2, "2 messages")] {
            assert_eq!(english("chat-count", &[("count", count)]), text);
        }
        for (days, text) in [(1, "1 day"), (7, "7 days")] {
            assert_eq!(english("settings-log-days-option", &[("days", days)]), text);
        }
    }

    #[test]
    fn el_contador_en_ingles_concuerda_cada_numero() {
        assert_eq!(
            english("chat-count-with-evicted", &[("shown", 1), ("evicted", 2)]),
            "1 message · 2 old ones discarded"
        );
        assert_eq!(
            english("chat-count-with-evicted", &[("shown", 10), ("evicted", 1)]),
            "10 messages · 1 old one discarded"
        );
    }

    #[test]
    fn los_argumentos_con_texto_se_insertan_sin_marcas_de_aislamiento() {
        assert_eq!(t!("chat-target-one", platform = "Kick"), "Enviar a: Kick");
    }

    #[test]
    fn una_clave_que_falta_se_devuelve_a_si_misma() {
        assert_eq!(lookup("clave-que-no-existe", None), "clave-que-no-existe");
    }
}
