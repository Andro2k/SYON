//! Las credenciales de la aplicación se incrustan al compilar con `option_env!` (ADR-0018). Sin
//! esto, Cargo reutilizaría un binario compilado con otro valor de estas variables.

fn main() {
    for name in [
        "SYON_KICK_CLIENT_ID",
        "SYON_KICK_CLIENT_SECRET",
        "SYON_TWITCH_CLIENT_ID",
        "SYON_TWITCH_CLIENT_SECRET",
        "SYON_REPORT_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    embed_icon();
}

/// Incrusta `assets/icons/syon.ico` como recurso 1 del ejecutable: es el que GPUI usa para el icono de la ventana y de la
/// barra de tareas, y el que Windows enseña en el Explorador. Solo hace algo al compilar en Windows.
#[cfg(windows)]
fn embed_icon() {
    println!("cargo:rerun-if-changed=../../assets/icons/syon.ico");
    println!("cargo:rerun-if-changed=syon.rc");
    embed_resource::compile("syon.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("no se pudo incrustar el icono del ejecutable");
}

#[cfg(not(windows))]
fn embed_icon() {}
