//! Adaptador de síntesis de voz de SYON: ejecuta Kokoro con `sherpa-onnx-offline-tts` como
//! proceso externo ([ADR-0021](../../../docs/adr/0021-motores-de-tts-como-procesos-externos.md)).
//! Implementa el puerto `TtsEngine` de `syon-app`; no reproduce el audio.

#![warn(missing_docs)]

mod engine;

pub use engine::KokoroEngine;
