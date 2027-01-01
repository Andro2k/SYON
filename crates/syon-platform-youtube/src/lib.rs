//! Lectura del chat de un directo de YouTube (ADR-0060), sin cuenta ni clave de API.
//!
//! Usa la interfaz interna de la web, que no está documentada y puede cambiar sin aviso.

#![warn(missing_docs)]

mod avatars;
mod client;
mod connector;
mod error;
mod parse;

pub use avatars::YouTubeAvatars;
pub use client::LiveChat;
pub use connector::YouTubeConnector;
pub use error::ChatError;
pub use parse::{ChatMessage, video_id};
