//! Adaptador de reproducción de música de SYON: suena AAC en MP4, que es lo que sirve YouTube, desde
//! memoria con `rodio` y `symphonia`
//! ([ADR-0031](../../../docs/adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md) y
//! [diseño 011](../../../docs/designs/011-musica-y-playlists.md)). Implementa el puerto `MusicPlayer` de
//! `syon-app`. Con `syon-tts-rodio`, es el único crate que conoce `rodio`.

#![warn(missing_docs)]

#[cfg(test)]
mod fixtures;
mod player;

pub use player::RodioMusicPlayer;
