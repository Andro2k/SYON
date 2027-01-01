//! Servidor local de overlays de SYON (F6, diseño 009): páginas incrustadas, medios de las recompensas y un
//! WebSocket por tema, solo en `127.0.0.1` y protegido por un token.
//!
//! Es un adaptador de `syon-app`: implementa [`OverlayPublisher`](syon_app::OverlayPublisher) y no conoce al
//! engine ni a otros adaptadores. Recibe un `Handle` de `tokio` y un puerto (ADR-0011, ADR-0026).

#![warn(missing_docs)]

mod badges;
mod hub;
mod json;
mod media;
mod pages;
mod server;

pub use server::{OverlayServer, OverlayServerError};
