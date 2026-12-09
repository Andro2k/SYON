//! Registra los archivos `.ftl` de `assets/i18n/<idioma>/` para incrustarlos en el binario (ADR-0040 y ADR-0041). Genera
//! `locales.rs` con, para cada idioma, la lista de `(nombre del archivo, texto)`; añadir un archivo o un idioma no pide
//! tocar código. Es la misma idea que el crate `i18n` de Sonora.

use std::{env, fmt::Write as _, fs, path::PathBuf};

/// Carpeta de los textos, relativa al directorio de este crate.
const I18N_DIR: &str = "../../assets/i18n";

fn main() {
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("Cargo da el directorio del crate"));
    let locales = manifest.join(I18N_DIR);
    println!("cargo:rerun-if-changed={I18N_DIR}");

    let mut arms = String::new();
    for folder in sorted(&locales, |path| path.is_dir()) {
        let id = name(&folder);
        let mut rows = String::new();
        for file in sorted(&folder, |path| {
            path.extension().is_some_and(|ext| ext == "ftl")
        }) {
            let stem = file
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("nombre de archivo en UTF-8");
            println!("cargo:rerun-if-changed={I18N_DIR}/{id}/{stem}.ftl");
            writeln!(
                rows,
                "            ({stem:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{I18N_DIR}/{id}/{stem}.ftl\"))),"
            )
            .expect("escribir en un String no falla");
        }
        writeln!(arms, "        {id:?} => &[\n{rows}        ],")
            .expect("escribir en un String no falla");
    }

    let source = format!(
        "pub(super) fn sources(id: &str) -> &'static [(&'static str, &'static str)] {{\n    match id {{\n{arms}        _ => &[],\n    }}\n}}\n"
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("Cargo da el directorio de salida"))
        .join("locales.rs");
    fs::write(out, source).expect("no se pudo escribir el registro de idiomas");
}

/// Entradas de `dir` que cumplen `keep`, en orden, para que lo generado no cambie de una compilación a otra.
fn sorted(dir: &std::path::Path, keep: impl Fn(&std::path::Path) -> bool) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("no se pudo leer {}: {error}", dir.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| keep(path))
        .collect();
    paths.sort();
    paths
}

fn name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .expect("nombre de carpeta en UTF-8")
        .to_owned()
}
