//! Interfaz gráfica de SYON con GPUI Kit ([ADR-0036](../../../docs/adr/0036-gpui-kit-para-la-interfaz.md)).
//!
//! Es otra forma de usar el mismo engine que la TUI del binario: recibe un [`Engine`] ya arrancado y abre la
//! ventana. Están el arranque, el puente con el engine ([`bridge`]) y los modelos que dibujarán las vistas
//! ([`models`]) con los avisos de los eventos ([`toasts`]); las vistas llegan en los parches siguientes del
//! [diseño 016](../../../docs/designs/016-interfaz-gpui-kit.md).

#![warn(missing_docs)]

mod app;
mod appearance;
mod assets;
mod badge;
pub mod bridge;
mod confirm;
mod i18n;
mod import_edit;
pub mod models;
pub mod notification_log;
mod press;
mod router;
mod scroll;
mod shell;
mod status;
mod timer_edit;
pub mod toasts;
mod tray;
mod update_button;
mod views;
pub mod webhook_admin;

pub use app::run;
