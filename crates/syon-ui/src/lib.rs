//! Interfaz gráfica de SYON con GPUI Kit ([ADR-0036](../../../docs/adr/0036-gpui-kit-para-la-interfaz.md)).
//!
//! Es otra forma de usar el mismo engine que la TUI del binario: recibe un [`Engine`] ya arrancado y abre la
//! ventana. Están el arranque, el puente con el engine ([`bridge`]) y los modelos que dibujarán las vistas
//! ([`models`]); las vistas llegan en los parches siguientes del
//! [diseño 016](../../../docs/designs/016-interfaz-gpui-kit.md).

#![warn(missing_docs)]

mod app;
pub mod bridge;
mod i18n;
pub mod models;
mod router;
mod shell;
mod views;

pub use app::run;

// Textos de la interfaz (ADR-0039): `locales/<idioma>.yml`, con el español como respaldo. Tiene que estar en la raíz del
// crate para que `t!` lo encuentre desde cualquier módulo.
rust_i18n::i18n!("locales", fallback = "es");
