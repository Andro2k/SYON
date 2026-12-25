//! Adaptador de reproducción de SYON: suena un WAV con `rodio`
//! ([ADR-0022](../../../docs/adr/0022-reproduccion-de-audio-con-rodio.md)). Implementa el puerto
//! `AudioPlayer` de `syon-app`. Con `syon-music-rodio`, es el único crate que conoce `rodio`.

#![warn(missing_docs)]

mod player;

pub use player::{RodioPlayer, VoiceVolume, output_device_names};
