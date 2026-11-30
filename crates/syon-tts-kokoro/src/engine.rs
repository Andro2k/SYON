use std::{
    ffi::OsString,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use syon_app::{AudioClip, SpeechText, SynthFuture, TtsEngine, TtsError, TtsKokoroSettings};
use tokio::{
    fs,
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

/// Nombre del programa que se busca en `PATH` cuando los ajustes no dan una ruta.
const DEFAULT_PROGRAM: &str = "sherpa-onnx-offline-tts";
/// Archivos que debe traer la carpeta del modelo.
const MODEL_FILE: &str = "model.onnx";
const VOICES_FILE: &str = "voices.bin";
const TOKENS_FILE: &str = "tokens.txt";
/// Carpeta de datos de `espeak-ng` dentro del paquete del modelo; solo se pasa si existe.
const DATA_DIR: &str = "espeak-ng-data";
/// Máximo de caracteres de la última línea de `stderr` que se conserva en un error.
const MAX_DETAIL_CHARS: usize = 200;
/// Máximo de bytes de `stderr` que se guardan en memoria: los últimos. El resto se lee y se descarta,
/// para que el programa no se bloquee con la tubería llena.
const MAX_STDERR_BYTES: usize = 8 * 1024;
/// Indicador de creación de procesos de Windows: el programa no abre una ventana de consola.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Motor de voz de Kokoro. Cada frase lanza el programa una vez y escribe un WAV.
///
/// La voz y la velocidad son fijas desde que se construye. Que falte el programa o el modelo se
/// comprueba en cada llamada y da [`TtsError::NotAvailable`]; el motor nunca entra en pánico.
#[derive(Debug, Clone)]
pub struct KokoroEngine {
    program: OsString,
    model_dir: Option<PathBuf>,
    lexicon: String,
    dict_dir: String,
    voice: u32,
    speed: f32,
    timeout: Duration,
}

impl KokoroEngine {
    /// Crea el motor con los ajustes de `[tts.kokoro]` y el plazo por frase. No toca el disco ni
    /// lanza nada.
    pub fn new(settings: &TtsKokoroSettings, timeout: Duration) -> Self {
        let program = match settings.executable.trim() {
            "" => OsString::from(DEFAULT_PROGRAM),
            path => OsString::from(path),
        };
        let model_dir = match settings.model_dir.trim() {
            "" => None,
            dir => Some(PathBuf::from(dir)),
        };
        Self {
            program,
            model_dir,
            lexicon: settings.lexicon.trim().to_owned(),
            dict_dir: settings.dict_dir.trim().to_owned(),
            voice: settings.voice,
            speed: settings.speed,
            timeout,
        }
    }

    /// Carpeta del modelo si trae los archivos que el programa necesita.
    async fn model_dir(&self) -> Result<&Path, TtsError> {
        let dir = self.model_dir.as_deref().ok_or(TtsError::NotAvailable)?;
        for file in [MODEL_FILE, VOICES_FILE, TOKENS_FILE] {
            if !is_file(&dir.join(file)).await {
                return Err(TtsError::NotAvailable);
            }
        }
        Ok(dir)
    }

    /// Argumentos del programa. El texto va al final y no puede empezar por `-`, así que nunca se
    /// lee como una opción; no hay intérprete de órdenes de por medio. `data_dir` es la carpeta de
    /// `espeak-ng` si existe: la comprueba quien llama, para que esta función no toque el disco.
    fn args(
        &self,
        model_dir: &Path,
        data_dir: Option<&Path>,
        text: &str,
        output: &Path,
    ) -> Vec<OsString> {
        let option = |name: &str, value: &OsString| {
            let mut arg = OsString::from(format!("--{name}="));
            arg.push(value);
            arg
        };
        let mut args = vec![
            option("kokoro-model", &model_dir.join(MODEL_FILE).into_os_string()),
            option(
                "kokoro-voices",
                &model_dir.join(VOICES_FILE).into_os_string(),
            ),
            option(
                "kokoro-tokens",
                &model_dir.join(TOKENS_FILE).into_os_string(),
            ),
        ];
        if let Some(data_dir) = data_dir {
            args.push(option("kokoro-data-dir", &data_dir.as_os_str().to_owned()));
        }
        if !self.lexicon.is_empty() {
            args.push(option("kokoro-lexicon", &OsString::from(&self.lexicon)));
        }
        if !self.dict_dir.is_empty() {
            args.push(option("kokoro-dict-dir", &OsString::from(&self.dict_dir)));
        }
        if self.speed > 0.0 && (self.speed - 1.0).abs() > f32::EPSILON {
            let length_scale = format!("{:.3}", 1.0 / self.speed);
            args.push(option("kokoro-length-scale", &OsString::from(length_scale)));
        }
        args.push(OsString::from(format!("--sid={}", self.voice)));
        args.push(option("output-filename", &output.as_os_str().to_owned()));
        args.push(OsString::from(text));
        args
    }

    async fn run(&self, text: &SpeechText, out_dir: &Path) -> Result<AudioClip, TtsError> {
        let model_dir = self.model_dir().await?;
        let spoken = spoken_text(text.as_str())?;
        fs::create_dir_all(out_dir)
            .await
            .map_err(|_| TtsError::Failed("no se pudo crear la carpeta de audio".into()))?;
        let data_dir = model_dir.join(DATA_DIR);
        let data_dir = is_dir(&data_dir).await.then_some(data_dir);
        let output = out_dir.join(unique_name());
        // Desde aquí el archivo se borra al salir, salvo que la síntesis termine bien.
        let mut wav = PartialWav::new(output.clone());
        let mut command = Command::new(&self.program);
        command
            .args(self.args(model_dir, data_dir.as_deref(), &spoken, &output))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let mut child = command.spawn().map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::PermissionDenied => {
                log::debug!("tts: no se pudo lanzar el programa: {}", error.kind());
                TtsError::NotAvailable
            }
            kind => TtsError::Failed(format!("no se pudo lanzar el programa: {kind}")),
        })?;
        let stderr = child.stderr.take();
        let work = async {
            let tail = async {
                match stderr {
                    Some(stderr) => read_tail(stderr).await,
                    None => Vec::new(),
                }
            };
            tokio::join!(child.wait(), tail)
        };
        let outcome = tokio::time::timeout(self.timeout, work).await;
        let (status, tail) = match outcome {
            Ok(done) => done,
            Err(_) => {
                // Se espera a que el proceso muera antes de borrar el WAV: en Windows no se puede
                // borrar un archivo que sigue abierto.
                let _ = child.kill().await;
                return Err(TtsError::Timeout);
            }
        };
        let status = status.map_err(|error| TtsError::Failed(format!("{}", error.kind())))?;
        if !status.success() {
            let code = match status.code() {
                Some(code) => format!("código {code}"),
                None => "terminado por una señal".to_owned(),
            };
            let detail = last_line(&tail, &spoken);
            return Err(TtsError::Failed(match detail {
                Some(line) => format!("{code}: {line}"),
                None => code,
            }));
        }
        if !is_file(&output).await {
            return Err(TtsError::Failed("el programa no generó audio".into()));
        }
        wav.keep();
        Ok(AudioClip { path: output })
    }
}

impl TtsEngine for KokoroEngine {
    fn synthesize<'a>(&'a self, text: &'a SpeechText, out_dir: &'a Path) -> SynthFuture<'a> {
        Box::pin(self.run(text, out_dir))
    }
}

/// Texto que se pasa al programa: sin guiones ni espacios al inicio, para que nunca parezca una
/// opción. Se quitan juntos: quitar solo los guiones dejaría pasar `- --opción`, que tras recortar el
/// espacio empezaría por `--`.
fn spoken_text(text: &str) -> Result<String, TtsError> {
    let spoken = text
        .trim_start_matches(|c: char| c == '-' || c.is_whitespace())
        .trim_end();
    if spoken.is_empty() {
        Err(TtsError::Empty)
    } else {
        Ok(spoken.to_owned())
    }
}

/// Nombre único para el WAV de esta frase dentro de la carpeta de audio.
fn unique_name() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("tts-{}-{nanos:x}-{count}.wav", std::process::id())
}

/// Última línea no vacía de `stderr`, recortada, y sin el texto leído si el programa lo repite.
fn last_line(stderr: &[u8], spoken: &str) -> Option<String> {
    let text = String::from_utf8_lossy(stderr);
    let line = text.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    let scrubbed = line.replace(spoken, "[texto]");
    Some(scrubbed.chars().take(MAX_DETAIL_CHARS).collect())
}

async fn is_file(path: &Path) -> bool {
    fs::metadata(path).await.is_ok_and(|meta| meta.is_file())
}

async fn is_dir(path: &Path) -> bool {
    fs::metadata(path).await.is_ok_and(|meta| meta.is_dir())
}

/// Lee `reader` hasta el final y conserva solo las últimas líneas completas que caben en
/// `MAX_STDERR_BYTES`; lo demás se descarta sobre la marcha, así que la memoria no depende de lo que
/// escriba el programa. Si hubo que descartar, el primer fragmento puede estar cortado: se quita hasta
/// el primer salto de línea y, si no hay ninguno (una sola línea enorme), no queda nada.
async fn read_tail<R: AsyncRead + Unpin>(mut reader: R) -> Vec<u8> {
    let mut tail: Vec<u8> = Vec::new();
    let mut chunk = [0_u8; 4096];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                tail.extend_from_slice(&chunk[..read]);
                if tail.len() > MAX_STDERR_BYTES {
                    tail.drain(..tail.len() - MAX_STDERR_BYTES);
                    truncated = true;
                }
            }
        }
    }
    if truncated {
        match tail.iter().position(|byte| *byte == b'\n') {
            Some(newline) => {
                tail.drain(..=newline);
            }
            None => tail.clear(),
        }
    }
    tail
}

/// Borra el WAV al soltarse, salvo que se llame a `keep`. Cubre que el programa falle, que venza el
/// plazo, que la espera dé error y que quien llama suelte el futuro antes de que termine. Es un solo
/// `unlink` dentro de `Drop`, que no puede ser asíncrono.
struct PartialWav {
    path: PathBuf,
    keep: bool,
}

impl PartialWav {
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    fn keep(&mut self) {
        self.keep = true;
    }
}

impl Drop for PartialWav {
    fn drop(&mut self) {
        if !self.keep {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Carpeta temporal única que se borra al soltarla.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("syon-kokoro-{}-{n}-{name}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Carpeta de modelo con los tres archivos que el motor exige.
    fn model_dir(root: &TempDir) -> PathBuf {
        let dir = root.path().join("modelo");
        fs::create_dir_all(&dir).unwrap();
        for file in [MODEL_FILE, VOICES_FILE, TOKENS_FILE] {
            fs::write(dir.join(file), b"x").unwrap();
        }
        dir
    }

    fn settings(executable: &Path, model_dir: &Path) -> TtsKokoroSettings {
        TtsKokoroSettings {
            executable: executable.to_string_lossy().into_owned(),
            model_dir: model_dir.to_string_lossy().into_owned(),
            ..TtsKokoroSettings::default()
        }
    }

    fn engine(settings: &TtsKokoroSettings) -> KokoroEngine {
        KokoroEngine::new(settings, Duration::from_secs(10))
    }

    fn speech(text: &str) -> SpeechText {
        SpeechText::new(text).unwrap()
    }

    #[test]
    fn el_texto_va_al_final_y_nunca_empieza_por_un_guion() {
        let root = TempDir::new("args");
        let dir = model_dir(&root);
        let engine = engine(&settings(Path::new("programa"), &dir));
        for hostile in [
            "--help",
            "-x -y --sid=99",
            "--output-filename=/tmp/pwned.wav hola",
            "- --help",
            "-  --output-filename=/tmp/pwned.wav hola",
            "- - --sid=99",
            "\"; rm -rf /; \"",
            "$(touch pwned) `id`",
            "línea uno\nlínea dos",
            &"a".repeat(500),
        ] {
            let spoken = spoken_text(hostile).unwrap();
            assert!(!spoken.starts_with('-'));
            let args = engine.args(&dir, None, &spoken, Path::new("salida.wav"));
            assert_eq!(args.last().unwrap(), &OsString::from(&spoken));
            // Sin el texto, los argumentos son siempre los mismos: el texto no añade opciones.
            let fixed = engine.args(&dir, None, "x", Path::new("salida.wav"));
            assert_eq!(args.len(), fixed.len());
            assert_eq!(args[..args.len() - 1], fixed[..fixed.len() - 1]);
        }
    }

    #[test]
    fn un_texto_de_solo_guiones_queda_vacio() {
        assert_eq!(spoken_text("---"), Err(TtsError::Empty));
        assert_eq!(spoken_text("- - "), Err(TtsError::Empty));
        assert_eq!(spoken_text(" \n - \t-"), Err(TtsError::Empty));
    }

    #[test]
    fn los_guiones_con_espacios_no_dejan_pasar_una_opcion() {
        assert_eq!(spoken_text("- --help").unwrap(), "help");
        assert_eq!(
            spoken_text("-  --output-filename=/tmp/x.wav hola").unwrap(),
            "output-filename=/tmp/x.wav hola"
        );
        assert_eq!(spoken_text("- - --sid=9").unwrap(), "sid=9");
        assert_eq!(spoken_text("-\n--sid=9").unwrap(), "sid=9");
        // Lo que no está al inicio se conserva.
        assert_eq!(spoken_text("- hola - mundo --").unwrap(), "hola - mundo --");
    }

    #[test]
    fn los_argumentos_incluyen_lo_que_los_ajustes_piden() {
        let root = TempDir::new("opciones");
        let dir = model_dir(&root);
        let mut config = settings(Path::new("programa"), &dir);
        config.lexicon = "a.txt,b.txt".into();
        config.dict_dir = "diccionarios".into();
        config.voice = 7;
        config.speed = 2.0;
        let args: Vec<String> = engine(&config)
            .args(&dir, Some(&dir.join(DATA_DIR)), "hola", Path::new("s.wav"))
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let has = |prefix: &str| args.iter().any(|arg| arg.starts_with(prefix));
        assert!(has("--kokoro-model="));
        assert!(has("--kokoro-voices="));
        assert!(has("--kokoro-tokens="));
        assert!(has("--kokoro-data-dir="));
        assert!(args.contains(&"--kokoro-lexicon=a.txt,b.txt".to_owned()));
        assert!(args.contains(&"--kokoro-dict-dir=diccionarios".to_owned()));
        assert!(args.contains(&"--kokoro-length-scale=0.500".to_owned()));
        assert!(args.contains(&"--sid=7".to_owned()));
        assert!(args.contains(&"--output-filename=s.wav".to_owned()));
    }

    #[test]
    fn con_los_ajustes_por_defecto_no_se_pasan_opciones_opcionales() {
        let root = TempDir::new("defecto");
        let dir = model_dir(&root);
        let args: Vec<String> = engine(&settings(Path::new("programa"), &dir))
            .args(&dir, None, "hola", Path::new("s.wav"))
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        for absent in ["lexicon", "dict-dir", "length-scale", "data-dir"] {
            assert!(!args.iter().any(|arg| arg.contains(absent)), "{absent}");
        }
    }

    #[tokio::test]
    async fn sin_carpeta_de_modelo_el_motor_no_esta_disponible() {
        let root = TempDir::new("sin-modelo");
        let engine = engine(&TtsKokoroSettings::default());
        let result = engine.synthesize(&speech("hola"), root.path()).await;
        assert_eq!(result, Err(TtsError::NotAvailable));
    }

    #[tokio::test]
    async fn con_el_modelo_incompleto_el_motor_no_esta_disponible() {
        let root = TempDir::new("incompleto");
        let dir = model_dir(&root);
        fs::remove_file(dir.join(VOICES_FILE)).unwrap();
        let engine = engine(&settings(Path::new("programa"), &dir));
        let result = engine.synthesize(&speech("hola"), root.path()).await;
        assert_eq!(result, Err(TtsError::NotAvailable));
    }

    #[tokio::test]
    async fn sin_programa_el_motor_no_esta_disponible() {
        let root = TempDir::new("sin-programa");
        let dir = model_dir(&root);
        let missing = root.path().join("no existe").join("sherpa");
        let engine = engine(&settings(&missing, &dir));
        let result = engine.synthesize(&speech("hola"), root.path()).await;
        assert_eq!(result, Err(TtsError::NotAvailable));
    }

    #[tokio::test]
    async fn un_texto_de_solo_guiones_no_lanza_nada() {
        let root = TempDir::new("guiones");
        let dir = model_dir(&root);
        let missing = root.path().join("no existe");
        let engine = engine(&settings(&missing, &dir));
        let result = engine.synthesize(&speech("--"), root.path()).await;
        assert_eq!(result, Err(TtsError::Empty));
    }

    #[tokio::test]
    async fn read_tail_conserva_todo_si_cabe() {
        assert_eq!(read_tail(&b"uno\ndos\n"[..]).await, b"uno\ndos\n");
        assert!(read_tail(&b""[..]).await.is_empty());
    }

    #[tokio::test]
    async fn read_tail_conserva_solo_las_ultimas_lineas_completas() {
        let input: String = (0..3000).map(|i| format!("línea {i:05}\n")).collect();
        let tail = read_tail(input.as_bytes()).await;
        assert!(tail.len() <= MAX_STDERR_BYTES);
        let text = String::from_utf8(tail).unwrap();
        assert!(text.ends_with("línea 02999\n"));
        // Ninguna línea queda cortada por el principio.
        assert!(
            text.lines()
                .all(|l| l.starts_with("línea 0") && l.chars().count() == 11)
        );
        assert!(text.lines().count() > 100);
    }

    #[tokio::test]
    async fn read_tail_no_conserva_una_sola_linea_mas_larga_que_el_limite() {
        let input = vec![b'x'; MAX_STDERR_BYTES * 3];
        assert!(read_tail(&input[..]).await.is_empty());
    }

    /// Pruebas con un programa falso: un script de `sh`. En Windows no se ejecutan; allí el
    /// contraste lo hace el autor con el programa real.
    #[cfg(unix)]
    mod con_programa_falso {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use tokio::sync::Mutex;

        /// Una prueba a la vez: escribir un ejecutable mientras otro hilo lanza un proceso puede
        /// dar «Text file busy».
        static SERIAL: Mutex<()> = Mutex::const_new(());

        /// Cuerpo común: lee `--output-filename=` y anota los argumentos junto al script.
        const PRELUDE: &str = r#"#!/bin/sh
dir=$(dirname "$0")
out=""
for a in "$@"; do
  case "$a" in --output-filename=*) out="${a#--output-filename=}";; esac
done
printf '%s\n' "$@" > "$dir/args.txt"
"#;

        fn script(root: &TempDir, body: &str) -> PathBuf {
            let path = root.path().join("programa falso ñ.sh");
            fs::write(&path, format!("{PRELUDE}{body}")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        #[tokio::test]
        async fn sintetiza_un_wav_en_la_carpeta_pedida_con_rutas_con_espacios_y_acentos() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("éxito");
            let dir = model_dir(&root);
            let program = script(&root, "printf 'RIFF' > \"$out\"\n");
            let out_dir = root.path().join("caché con espacios").join("tts");
            let clip = engine(&settings(&program, &dir))
                .synthesize(&speech("hola mundo"), &out_dir)
                .await
                .unwrap();
            assert!(clip.path.starts_with(&out_dir));
            assert_eq!(clip.path.extension().unwrap(), "wav");
            assert_eq!(fs::read(&clip.path).unwrap(), b"RIFF");
            let args = fs::read_to_string(root.path().join("args.txt")).unwrap();
            assert_eq!(args.lines().last(), Some("hola mundo"));
        }

        #[tokio::test]
        async fn un_texto_hostil_llega_como_un_solo_argumento_y_no_ejecuta_nada() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("hostil");
            let dir = model_dir(&root);
            let program = script(&root, "printf 'RIFF' > \"$out\"\n");
            let hostile = "--sid=99 $(touch pwned) ; touch pwned2 `touch pwned3`";
            let out_dir = root.path().join("audio");
            let clip = engine(&settings(&program, &dir))
                .synthesize(&speech(hostile), &out_dir)
                .await
                .unwrap();
            assert!(clip.path.is_file());
            let args = fs::read_to_string(root.path().join("args.txt")).unwrap();
            assert_eq!(
                args.lines().last(),
                Some("sid=99 $(touch pwned) ; touch pwned2 `touch pwned3`")
            );
            assert_eq!(args.lines().filter(|l| l.starts_with("--sid=")).count(), 1);
            for created in ["pwned", "pwned2", "pwned3"] {
                assert!(!root.path().join(created).exists());
            }
        }

        #[tokio::test]
        async fn un_guion_con_espacio_antes_de_una_opcion_no_cambia_el_archivo_de_salida() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("guion-opcion");
            let dir = model_dir(&root);
            let program = script(&root, "printf 'RIFF' > \"$out\"\n");
            let evil = root.path().join("evil.wav");
            let hostile = format!("- --output-filename={} hola", evil.display());
            let out_dir = root.path().join("audio");
            let clip = engine(&settings(&program, &dir))
                .synthesize(&speech(&hostile), &out_dir)
                .await
                .unwrap();
            assert!(clip.path.starts_with(&out_dir));
            assert!(!evil.exists());
            let args = fs::read_to_string(root.path().join("args.txt")).unwrap();
            assert_eq!(
                args.lines()
                    .filter(|l| l.starts_with("--output-filename="))
                    .count(),
                1,
                "{args}"
            );
            assert!(args.lines().all(|l| !l.starts_with("--output-filename=")
                || l.contains(&out_dir.display().to_string())));
        }

        #[tokio::test]
        async fn una_salida_distinta_de_cero_es_failed_sin_el_texto_leido() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("fallo");
            let dir = model_dir(&root);
            let program = script(
                &root,
                "printf 'cargando\\nfallo leyendo secreto-del-chat\\n' >&2\nprintf 'RIFF' > \"$out\"\nexit 3\n",
            );
            let out_dir = root.path().join("audio");
            let error = engine(&settings(&program, &dir))
                .synthesize(&speech("secreto-del-chat"), &out_dir)
                .await
                .unwrap_err();
            let TtsError::Failed(detail) = error else {
                panic!("se esperaba Failed");
            };
            assert!(detail.starts_with("código 3"), "{detail}");
            assert!(!detail.contains("secreto-del-chat"), "{detail}");
            // El archivo parcial se borra.
            assert_eq!(fs::read_dir(&out_dir).unwrap().count(), 0);
        }

        #[tokio::test]
        async fn el_detalle_del_error_se_recorta() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("largo");
            let dir = model_dir(&root);
            let program = script(&root, "printf '%0500d\\n' 7 >&2\nexit 1\n");
            let error = engine(&settings(&program, &dir))
                .synthesize(&speech("hola"), &root.path().join("audio"))
                .await
                .unwrap_err();
            let TtsError::Failed(detail) = error else {
                panic!("se esperaba Failed");
            };
            assert!(detail.chars().count() <= "código 1: ".len() + MAX_DETAIL_CHARS);
        }

        #[tokio::test]
        async fn si_el_programa_no_termina_a_tiempo_es_timeout_y_se_mata() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("plazo");
            let dir = model_dir(&root);
            let program = script(
                &root,
                "echo $$ > \"$dir/pid.txt\"\nprintf 'RIFF' > \"$out\"\nexec sleep 30\n",
            );
            let engine = KokoroEngine::new(&settings(&program, &dir), Duration::from_millis(500));
            let out_dir = root.path().join("audio");
            let result = engine.synthesize(&speech("hola"), &out_dir).await;
            assert_eq!(result, Err(TtsError::Timeout));
            assert_eq!(fs::read_dir(&out_dir).unwrap().count(), 0);
            // `kill_on_drop` mata al proceso; tokio lo recoge en segundo plano, así que se espera un
            // momento a que desaparezca de /proc. Sin /proc la comprobación no aplica.
            let pid = fs::read_to_string(root.path().join("pid.txt")).unwrap();
            let proc_entry = Path::new("/proc").join(pid.trim());
            if Path::new("/proc/self").exists() {
                let mut alive = true;
                for _ in 0..40 {
                    alive = proc_entry.exists();
                    if !alive {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                assert!(!alive, "el proceso sigue vivo");
            }
        }

        #[tokio::test]
        async fn un_stderr_enorme_no_impide_leer_la_ultima_linea() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("stderr-enorme");
            let dir = model_dir(&root);
            let program = script(
                &root,
                "head -c 2000000 /dev/zero | tr '\\0' 'x' >&2\nprintf '\\nultima linea\\n' >&2\nexit 3\n",
            );
            let error = engine(&settings(&program, &dir))
                .synthesize(&speech("hola"), &root.path().join("audio"))
                .await
                .unwrap_err();
            assert_eq!(error, TtsError::Failed("código 3: ultima linea".into()));
        }

        #[tokio::test]
        async fn una_linea_de_stderr_enorme_y_sin_salto_no_da_detalle() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("linea-enorme");
            let dir = model_dir(&root);
            let program = script(
                &root,
                "head -c 2000000 /dev/zero | tr '\\0' 'x' >&2\nexit 4\n",
            );
            let error = engine(&settings(&program, &dir))
                .synthesize(&speech("hola"), &root.path().join("audio"))
                .await
                .unwrap_err();
            assert_eq!(error, TtsError::Failed("código 4".into()));
        }

        #[tokio::test]
        async fn si_se_suelta_el_futuro_se_borra_el_wav_parcial() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("suelto");
            let dir = model_dir(&root);
            let program = script(&root, "printf 'RIFF' > \"$out\"\nexec sleep 30\n");
            let engine = KokoroEngine::new(&settings(&program, &dir), Duration::from_secs(30));
            let out_dir = root.path().join("audio");
            let abandoned = tokio::time::timeout(
                Duration::from_millis(500),
                engine.synthesize(&speech("hola"), &out_dir),
            )
            .await;
            assert!(abandoned.is_err(), "el futuro debía seguir pendiente");
            assert_eq!(fs::read_dir(&out_dir).unwrap().count(), 0);
        }

        #[tokio::test]
        async fn la_carpeta_de_datos_de_espeak_se_pasa_si_existe() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("espeak");
            let dir = model_dir(&root);
            fs::create_dir_all(dir.join(DATA_DIR)).unwrap();
            let program = script(&root, "printf 'RIFF' > \"$out\"\n");
            engine(&settings(&program, &dir))
                .synthesize(&speech("hola"), &root.path().join("audio"))
                .await
                .unwrap();
            let args = fs::read_to_string(root.path().join("args.txt")).unwrap();
            let expected = format!("--kokoro-data-dir={}", dir.join(DATA_DIR).display());
            assert!(args.lines().any(|l| l == expected), "{args}");
        }

        #[tokio::test]
        async fn si_el_programa_termina_sin_audio_es_failed() {
            let _guard = SERIAL.lock().await;
            let root = TempDir::new("sin-audio");
            let dir = model_dir(&root);
            let program = script(&root, "exit 0\n");
            let error = engine(&settings(&program, &dir))
                .synthesize(&speech("hola"), &root.path().join("audio"))
                .await
                .unwrap_err();
            assert_eq!(
                error,
                TtsError::Failed("el programa no generó audio".into())
            );
        }
    }
}
