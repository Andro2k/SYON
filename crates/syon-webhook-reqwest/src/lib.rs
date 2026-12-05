//! Adaptador de los webhooks salientes ([diseño 014](../../../docs/designs/014-webhooks-salientes.md),
//! [ADR-0035](../../../docs/adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)).
//!
//! Implementa el puerto `WebhookSender` de `syon-app`: da formato a la carga (el sobre genérico
//! de SYON o la inserción de Discord), la firma con HMAC-SHA256 y hace el `POST`. No reintenta ni
//! espera entre intentos: eso es política del engine. Es el único lugar que sabe qué es Discord.
//!
//! Nada de lo que devuelve incluye la dirección, el secreto ni el cuerpo.

#![warn(missing_docs)]

mod payload;
mod sender;
mod signature;

#[cfg(test)]
mod test_support;

pub use sender::{CONNECT_TIMEOUT, REQUEST_TIMEOUT, ReqwestWebhookSender, USER_AGENT};
