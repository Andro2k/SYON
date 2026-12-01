use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig,
    OfflineTtsModelConfig,
};
use syon_app::{AudioClip, SpeechText, SynthFuture, TtsEngine, TtsError, TtsKokoroSettings};

const MODEL_FILE: &str = "model.onnx";
const VOICES_FILE: &str = "voices.bin";
const TOKENS_FILE: &str = "tokens.txt";
const SPANISH_SPEAKER: i32 = 53;
const NORMAL_SPEED: f32 = 1.0;

/// Motor Kokoro integrado mediante Sherpa-ONNX.
///
/// Carga el modelo una sola vez al construir el adaptador y mantiene el motor disponible para todas
/// las frases. No usa un programa externo ni rutas descubiertas en `PATH`.
pub struct KokoroEngine {
    tts: Arc<OfflineTts>,
    voice: i32,
    speed: f32,
}

impl KokoroEngine {
    /// Crea el motor en la carpeta de modelo administrada por SYON.
    pub fn new(settings: &TtsKokoroSettings, model_dir: &Path) -> Result<Self, TtsError> {
        for file in [MODEL_FILE, VOICES_FILE, TOKENS_FILE] {
            if !model_dir.join(file).is_file() {
                return Err(TtsError::NotAvailable);
            }
        }

        let lexicon = [
            model_dir.join("lexicon-us-en.txt"),
            model_dir.join("lexicon-gb-en.txt"),
        ]
        .into_iter()
        .filter(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
        let lexicon = if lexicon.is_empty() {
            None
        } else {
            Some(lexicon.join(","))
        };
        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                kokoro: OfflineTtsKokoroModelConfig {
                    model: Some(
                        model_dir
                            .join(MODEL_FILE)
                            .to_string_lossy()
                            .into_owned()
                            .into(),
                    ),
                    voices: Some(
                        model_dir
                            .join(VOICES_FILE)
                            .to_string_lossy()
                            .into_owned()
                            .into(),
                    ),
                    tokens: Some(
                        model_dir
                            .join(TOKENS_FILE)
                            .to_string_lossy()
                            .into_owned()
                            .into(),
                    ),
                    lexicon,
                    lang: Some("es".to_owned()),
                    length_scale: NORMAL_SPEED,
                    ..Default::default()
                },
                num_threads: 2,
                debug: false,
                provider: Some("cpu".to_owned()),
                ..Default::default()
            },
            ..Default::default()
        };
        let tts = OfflineTts::create(&config).ok_or(TtsError::NotAvailable)?;
        Ok(Self {
            tts: Arc::new(tts),
            voice: i32::try_from(settings.voice).unwrap_or(SPANISH_SPEAKER),
            speed: if settings.speed.is_finite() && (0.5..=2.0).contains(&settings.speed) {
                settings.speed
            } else {
                NORMAL_SPEED
            },
        })
    }
}

impl TtsEngine for KokoroEngine {
    fn synthesize<'a>(&'a self, text: &'a SpeechText, out_dir: &'a Path) -> SynthFuture<'a> {
        Box::pin(async move {
            let text = text.as_str().to_owned();
            let out_dir = out_dir.to_path_buf();
            let tts = Arc::clone(&self.tts);
            let voice = self.voice;
            let speed = self.speed;
            tokio::task::spawn_blocking(move || {
                fs::create_dir_all(&out_dir)
                    .map_err(|_| TtsError::Failed("no se pudo crear la carpeta de audio".into()))?;
                let output = out_dir.join(unique_name());
                let config = GenerationConfig {
                    sid: voice,
                    speed,
                    silence_scale: 0.2,
                    ..Default::default()
                };
                let audio = tts
                    .generate_with_config(&text, &config, None::<fn(&[f32], f32) -> bool>)
                    .ok_or_else(|| TtsError::Failed("la síntesis no produjo audio".into()))?;
                if !audio.save(output.to_string_lossy().as_ref()) {
                    return Err(TtsError::Failed("no se pudo guardar el audio".into()));
                }
                Ok::<AudioClip, TtsError>(AudioClip { path: output })
            })
            .await
            .map_err(|_| TtsError::Failed("la tarea de síntesis terminó sin respuesta".into()))?
        })
    }
}

fn unique_name() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("tts-{}-{nanos:x}-{count}.wav", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir {
        path: std::path::PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let count = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "syon-kokoro-integrado-{}-{count}-{name}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn model_dir(root: &TempDir) -> std::path::PathBuf {
        let dir = root.path.join("modelo");
        fs::create_dir_all(&dir).unwrap();
        for file in [MODEL_FILE, VOICES_FILE, TOKENS_FILE] {
            fs::write(dir.join(file), b"integrado").unwrap();
        }
        dir
    }

    #[test]
    fn constructor_rechaza_un_modelo_no_instalado() {
        let root = TempDir::new("modelo-no-instalado");
        let result = KokoroEngine::new(&TtsKokoroSettings::default(), &root.path.join("ausente"));
        assert!(matches!(result, Err(TtsError::NotAvailable)));
    }

    #[test]
    fn constructor_rechaza_modelo_incompleto() {
        let root = TempDir::new("modelo-incompleto");
        let dir = model_dir(&root);
        fs::remove_file(dir.join(TOKENS_FILE)).unwrap();
        assert!(matches!(
            KokoroEngine::new(&TtsKokoroSettings::default(), &dir),
            Err(TtsError::NotAvailable)
        ));
    }

    #[test]
    fn unique_name_genera_wav_en_la_carpeta() {
        let root = TempDir::new("nombre");
        let name = unique_name();
        assert!(name.starts_with("tts-"));
        assert_eq!(
            Path::new(&name).extension().and_then(|v| v.to_str()),
            Some("wav")
        );
        assert!(root.path.is_dir());
    }
}
