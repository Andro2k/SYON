//! Adaptador de [`CredentialStore`](syon_app::CredentialStore) sobre un archivo `credentials.toml`
//! (ADR-0012) y de [`WebhookEndpointStore`](syon_app::WebhookEndpointStore) sobre un archivo
//! `webhooks.toml` (ADR-0035). Los tokens, las direcciones y los secretos de firma son secretos:
//! ningún tipo ni error de este crate los imprime.

#![warn(missing_docs)]

mod format;
mod giphy;
mod store;
mod webhooks;
mod webhooks_format;

pub use giphy::load_giphy_config;
pub use store::TomlCredentialStore;
pub use webhooks::TomlWebhookStore;
