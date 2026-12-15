//! Voces en línea de Microsoft Edge ([ADR-0052](../../../docs/adr/0052-voces-en-linea-de-edge.md)).
//!
//! El texto sale del equipo. El servicio entrega MP3.

use edge_tts_rust::{EdgeTtsClient, SpeakOptions};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use syon_app::{
    AudioClip, SharedVoiceChoice, SpeechText, SynthFuture, SystemVoice, TtsEngine, TtsError,
    TtsVoiceChoice,
};

/// Plazo por frase si no se indica otro.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

/// Motor de voz en línea.
pub struct EdgeEngine {
    client: EdgeTtsClient,
    choice: SharedVoiceChoice,
    timeout: Duration,
}

impl EdgeEngine {
    /// Crea el motor; la voz y la velocidad salen de `choice` en cada frase. No abre ninguna conexión.
    pub fn new(choice: SharedVoiceChoice) -> Result<Self, TtsError> {
        Ok(Self {
            client: client()?,
            choice,
            timeout: DEFAULT_TIMEOUT,
        })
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
        let options = options(voice, self.choice.get().speed);
        let (characters, started) = (text.as_str().chars().count(), Instant::now());
        let result =
            tokio::time::timeout(self.timeout, self.client.synthesize(text.as_str(), options))
                .await
                .map_err(|_| TtsError::Failed("la voz en línea no respondió a tiempo".into()))?
                .map_err(|error| TtsError::Failed(format!("la voz en línea falló: {error}")))?;
        log::info!(
            "tts: {characters} caracteres en {} ms con Edge",
            started.elapsed().as_millis()
        );
        if result.audio.is_empty() {
            return Err(TtsError::Failed("la voz en línea no devolvió audio".into()));
        }
        let path = clip_path(out_dir);
        let write = async {
            tokio::fs::create_dir_all(out_dir).await?;
            tokio::fs::write(&path, &result.audio).await
        };
        write
            .await
            .map_err(|_| TtsError::Failed("no se pudo guardar el audio".into()))?;
        Ok(AudioClip { path })
    }
}

impl TtsEngine for EdgeEngine {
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

/// Las voces en español e inglés que ofrece el servicio, primero las españolas.
pub async fn voices() -> Result<Vec<SystemVoice>, TtsError> {
    let all = tokio::time::timeout(DEFAULT_TIMEOUT, client()?.list_voices())
        .await
        .map_err(|_| TtsError::Failed("el servicio de Edge no respondió a tiempo".into()))?
        .map_err(|error| TtsError::Failed(format!("no se pudieron listar las voces: {error}")))?;
    let mut voices: Vec<SystemVoice> = all
        .into_iter()
        .filter(|voice| voice.locale.starts_with("es-") || voice.locale.starts_with("en-"))
        .map(|voice| SystemVoice {
            name: display_name(&voice.short_name),
            language: voice.locale,
            id: voice.short_name,
        })
        .collect();
    voices.sort_by_key(|voice| (!voice.language.starts_with("es-"), voice.id.clone()));
    Ok(voices)
}

fn client() -> Result<EdgeTtsClient, TtsError> {
    EdgeTtsClient::new().map_err(|_| TtsError::NotAvailable)
}

fn options(voice: String, speed: f32) -> SpeakOptions {
    SpeakOptions {
        voice: if voice.is_empty() {
            TtsVoiceChoice::DEFAULT_EDGE_VOICE.to_owned()
        } else {
            voice
        },
        rate: rate(speed),
        output_format: "audio-24khz-48kbitrate-mono-mp3".to_owned(),
        ..SpeakOptions::default()
    }
}

/// La velocidad como porcentaje sobre la normal, que es como la pide el servicio.
fn rate(speed: f32) -> String {
    let speed = if speed.is_finite() {
        speed.clamp(0.5, 2.0)
    } else {
        1.0
    };
    format!("{:+.0}%", (speed - 1.0) * 100.0)
}

/// `es-MX-DaliaNeural` se muestra como `Dalia`.
fn display_name(id: &str) -> String {
    let last = id.rsplit('-').next().unwrap_or(id);
    last.strip_suffix("Neural").unwrap_or(last).to_owned()
}

fn clip_path(out_dir: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    out_dir.join(format!("edge-{}-{n}.mp3", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_velocidad_y_la_voz_se_piden_como_las_entiende_el_servicio() {
        assert_eq!(rate(1.0), "+0%");
        assert_eq!(rate(1.25), "+25%");
        assert_eq!(rate(0.5), "-50%");
        assert_eq!(rate(f32::NAN), "+0%");
        assert_eq!(options(String::new(), 1.0).voice, "es-MX-DaliaNeural");
        assert_eq!(display_name("es-MX-DaliaNeural"), "Dalia");
    }
}
