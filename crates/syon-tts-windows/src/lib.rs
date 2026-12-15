//! Voces instaladas en Windows ([diseño 022](../../../docs/designs/022-voces-de-windows.md)).

use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use syon_app::{
    AudioClip, SharedVoiceChoice, SpeechText, SynthFuture, SystemVoice, TtsEngine, TtsError,
};

#[cfg(windows)]
mod winrt;

#[cfg(not(windows))]
mod winrt {
    //! Fuera de Windows no hay voces del sistema.

    use syon_app::{SystemVoice, TtsError};

    pub(crate) fn voices() -> Result<Vec<SystemVoice>, TtsError> {
        Err(TtsError::NotAvailable)
    }

    pub(crate) fn render(_text: &str, _voice: &str, _speed: f32) -> Result<Vec<u8>, TtsError> {
        Err(TtsError::NotAvailable)
    }
}

/// Plazo por frase si no se indica otro.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

/// Motor de voz del sistema.
pub struct WindowsEngine {
    choice: SharedVoiceChoice,
    timeout: Duration,
}

impl WindowsEngine {
    /// Crea el motor; la voz y la velocidad salen de `choice` en cada frase.
    #[must_use]
    pub fn new(choice: SharedVoiceChoice) -> Self {
        Self {
            choice,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Fija el plazo de cada frase.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    async fn speak_as(
        &self,
        voice: String,
        text: &SpeechText,
        out_dir: &Path,
    ) -> Result<AudioClip, TtsError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let speed = self.choice.get().speed;
        let owned = text.as_str().replace('\0', " ");
        let (characters, started) = (owned.chars().count(), Instant::now());
        // Las llamadas a WinRT bloquean: van en un hilo aparte.
        let task = tokio::task::spawn_blocking(move || winrt::render(&owned, &voice, speed));
        let audio = tokio::time::timeout(self.timeout, task)
            .await
            .map_err(|_| TtsError::Failed("la voz de Windows no respondió a tiempo".into()))?
            .map_err(|_| TtsError::Failed("la síntesis terminó sin respuesta".into()))??;
        log::info!(
            "tts: {characters} caracteres en {} ms con Windows",
            started.elapsed().as_millis()
        );
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = out_dir.join(format!("windows-{}-{n}.wav", std::process::id()));
        let write = async {
            tokio::fs::create_dir_all(out_dir).await?;
            tokio::fs::write(&path, &audio).await
        };
        write
            .await
            .map_err(|_| TtsError::Failed("no se pudo guardar el audio".into()))?;
        Ok(AudioClip { path })
    }
}

impl TtsEngine for WindowsEngine {
    fn synthesize<'a>(&'a self, text: &'a SpeechText, out_dir: &'a Path) -> SynthFuture<'a> {
        Box::pin(self.speak_as(self.choice.get().voice, text, out_dir))
    }

    fn synthesize_with_voice<'a>(
        &'a self,
        voice: &str,
        text: &'a SpeechText,
        out_dir: &'a Path,
    ) -> SynthFuture<'a> {
        Box::pin(self.speak_as(voice.to_owned(), text, out_dir))
    }
}

/// Las voces instaladas. Bloquea lo que tarde Windows en listarlas.
pub fn voices() -> Result<Vec<SystemVoice>, TtsError> {
    winrt::voices()
}
