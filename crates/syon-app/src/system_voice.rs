//! Voces que se eligen por nombre (las de Windows y las de Edge).

use crate::TtsVoiceChoice;
use std::sync::{Arc, PoisonError, RwLock};

/// Una voz que ofrece un motor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemVoice {
    /// Con lo que se pide.
    pub id: String,
    /// Cómo se muestra.
    pub name: String,
    /// Idioma, como `es-MX`.
    pub language: String,
}

/// La voz y la velocidad puestas. Las copias comparten el valor, así que el motor en marcha se entera de un
/// cambio sin reiniciarse.
#[derive(Debug, Clone)]
pub struct SharedVoiceChoice(Arc<RwLock<TtsVoiceChoice>>);

impl SharedVoiceChoice {
    /// Empieza con `choice`.
    pub fn new(choice: TtsVoiceChoice) -> Self {
        Self(Arc::new(RwLock::new(choice)))
    }

    /// Cambia la elección a partir de la frase siguiente.
    pub fn set(&self, choice: TtsVoiceChoice) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = choice;
    }

    /// La elección actual.
    pub fn get(&self) -> TtsVoiceChoice {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
