//! Interfaz gráfica de SYON con GPUI Kit ([ADR-0036](../../../docs/adr/0036-gpui-kit-para-la-interfaz.md)).
//!
//! Es otra forma de usar el mismo engine que la TUI del binario: recibe un [`Engine`] ya arrancado y abre la
//! ventana. Por ahora solo está el arranque; el puente con el bus, los modelos y las vistas llegan en los parches
//! siguientes del [diseño 016](../../../docs/designs/016-interfaz-gpui-kit.md).

#![warn(missing_docs)]

mod app;
mod router;
mod shell;
mod spike;

pub use app::run;
