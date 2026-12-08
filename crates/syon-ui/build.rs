//! `rust_i18n::i18n!` lee `locales/` al expandirse y no avisa a Cargo de esos archivos (ADR-0039). Sin esto, cambiar un
//! texto de un `.yml` no recompilaría el crate y la ventana seguiría con el texto anterior.

fn main() {
    println!("cargo:rerun-if-changed=locales");
}
