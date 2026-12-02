use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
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
    timeout: Duration,
}

/// Plazo por defecto de una síntesis, igual al de `[tts] timeout_seconds`.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

/// Avisa a la tarea de síntesis de que nadie espera su resultado: se activa al soltar el future
/// (la cola corta la frase) o al vencer el plazo.
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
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
                    model: Some(model_dir.join(MODEL_FILE).to_string_lossy().into_owned()),
                    voices: Some(model_dir.join(VOICES_FILE).to_string_lossy().into_owned()),
                    tokens: Some(model_dir.join(TOKENS_FILE).to_string_lossy().into_owned()),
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
            timeout: DEFAULT_TIMEOUT,
        })
    }

    /// Fija el plazo máximo de una síntesis (`[tts] timeout_seconds`).
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

impl TtsEngine for KokoroEngine {
    fn synthesize<'a>(&'a self, text: &'a SpeechText, out_dir: &'a Path) -> SynthFuture<'a> {
        Box::pin(async move {
            // El motor nativo no admite bytes nulos en el texto.
            let text = text.as_str().replace('\0', " ");
            let out_dir = out_dir.to_path_buf();
            let tts = Arc::clone(&self.tts);
            let (voice, speed) = (self.voice, self.speed);
            let cancel = Arc::new(AtomicBool::new(false));
            // Si este future se suelta o vence el plazo, la tarea nativa se detiene en la
            // siguiente frase generada y borra lo que hubiera escrito.
            let _guard = CancelOnDrop(Arc::clone(&cancel));
            let task = tokio::task::spawn_blocking(move || {
                render(&tts, &text, &out_dir, voice, speed, &cancel)
            });
            match tokio::time::timeout(self.timeout, task).await {
                Ok(joined) => joined.map_err(|_| {
                    TtsError::Failed("la tarea de síntesis terminó sin respuesta".into())
                })?,
                Err(_) => Err(TtsError::Timeout),
            }
        })
    }
}

/// Genera el audio y lo deja como WAV en `out_dir`. Escribe en un archivo `.part` y lo renombra al
/// final, de modo que nadie ve un WAV a medias; si se cancela, no deja nada.
fn render(
    tts: &OfflineTts,
    text: &str,
    out_dir: &Path,
    voice: i32,
    speed: f32,
    cancel: &Arc<AtomicBool>,
) -> Result<AudioClip, TtsError> {
    fs::create_dir_all(out_dir)
        .map_err(|_| TtsError::Failed("no se pudo crear la carpeta de audio".into()))?;
    let config = GenerationConfig {
        sid: voice,
        speed,
        silence_scale: 0.2,
        ..Default::default()
    };
    let flag = Arc::clone(cancel);
    let audio = tts.generate_with_config(
        text,
        &config,
        Some(move |_samples: &[f32], _progress: f32| !flag.load(Ordering::Relaxed)),
    );
    if cancel.load(Ordering::Relaxed) {
        return Err(TtsError::Failed("síntesis cancelada".into()));
    }
    let audio = audio.ok_or_else(|| TtsError::Failed("la síntesis no produjo audio".into()))?;
    let output = out_dir.join(unique_name());
    let part = output.with_extension("wav.part");
    if !audio.save(part.to_string_lossy().as_ref()) {
        let _ = fs::remove_file(&part);
        return Err(TtsError::Failed("no se pudo guardar el audio".into()));
    }
    commit(&part, &output, cancel)?;
    Ok(AudioClip { path: output })
}

/// Publica el archivo terminado, salvo que ya nadie lo espere.
fn commit(part: &Path, output: &Path, cancel: &AtomicBool) -> Result<(), TtsError> {
    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(part);
        return Err(TtsError::Failed("síntesis cancelada".into()));
    }
    fs::rename(part, output).map_err(|_| {
        let _ = fs::remove_file(part);
        TtsError::Failed("no se pudo guardar el audio".into())
    })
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
    fn cancel_on_drop_avisa_al_soltarse() {
        let flag = Arc::new(AtomicBool::new(false));
        drop(CancelOnDrop(Arc::clone(&flag)));
        assert!(flag.load(Ordering::Relaxed));
    }

    #[test]
    fn commit_publica_el_wav_y_quita_el_parcial() {
        let root = TempDir::new("commit");
        let part = root.path.join("a.wav.part");
        let output = root.path.join("a.wav");
        fs::write(&part, b"wav").unwrap();
        commit(&part, &output, &AtomicBool::new(false)).unwrap();
        assert!(output.is_file());
        assert!(!part.exists());
    }

    #[test]
    fn commit_cancelado_no_deja_archivos() {
        let root = TempDir::new("commit-cancelado");
        let part = root.path.join("a.wav.part");
        let output = root.path.join("a.wav");
        fs::write(&part, b"wav").unwrap();
        let result = commit(&part, &output, &AtomicBool::new(true));
        assert!(matches!(result, Err(TtsError::Failed(_))));
        assert!(!part.exists());
        assert!(!output.exists());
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

    /// Prueba con el modelo real: `SYON_KOKORO_MODEL_DIR=<carpeta> cargo test -p syon-tts-kokoro
    /// -- --ignored`. No comprueba la calidad de la voz, solo el ciclo de archivos.
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "necesita el modelo Kokoro real"]
    async fn modelo_real_sintetiza_y_cancela_sin_dejar_archivos() {
        let Some(model) = std::env::var_os("SYON_KOKORO_MODEL_DIR") else {
            return;
        };
        let root = TempDir::new("modelo-real");
        let engine = KokoroEngine::new(&TtsKokoroSettings::default(), Path::new(&model)).unwrap();
        let text = SpeechText::new("Hola, esta es una prueba de voz.").unwrap();

        let clip = engine.synthesize(&text, &root.path).await.unwrap();
        assert!(clip.path.is_file());
        let leftovers = |ext: &str| {
            fs::read_dir(&root.path)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().to_string_lossy().ends_with(ext))
                .count()
        };
        assert_eq!(leftovers(".part"), 0);
        fs::remove_file(&clip.path).unwrap();

        // Un plazo imposible: devuelve Timeout y la tarea no deja ningún archivo al terminar.
        let engine = engine.with_timeout(Duration::from_millis(1));
        let result = engine.synthesize(&text, &root.path).await;
        assert!(matches!(result, Err(TtsError::Timeout)));
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert_eq!(leftovers(".wav"), 0);
        assert_eq!(leftovers(".part"), 0);
    }
}
