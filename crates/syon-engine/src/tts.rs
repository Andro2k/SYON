//! La voz del engine: una cola acotada de frases y un único trabajador que las sintetiza y las
//! reproduce de una en una (diseño 006, sección 6).
//!
//! El bus nunca espera al motor: quien tiene una frase solo llama a [`TtsHandle::speak`], que
//! encola sin esperar, y la síntesis y el sonido ocurren en la tarea del trabajador.

use std::{
    collections::VecDeque,
    future::{Future, poll_fn},
    path::{Path, PathBuf},
    pin::pin,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    task::Poll,
    time::{Duration, Instant},
};
use syon_app::{AudioClip, AudioPlayer, PlayError, SpeechText, TtsEngine, TtsError, TtsSettings};
use syon_tts_kokoro::KokoroEngine;
use syon_tts_rodio::RodioPlayer;
use tokio::{
    runtime::Handle,
    sync::{Notify, watch},
    task::JoinHandle,
};

/// Intervalo mínimo entre dos avisos de frases descartadas por la cola llena.
const DROP_WARNING_INTERVAL: Duration = Duration::from_secs(1);
/// Intervalo mínimo entre dos avisos de fallo del motor o del reproductor. Es más largo porque un
/// motor sin instalar fallaría con cada mensaje del chat.
const FAILURE_WARNING_INTERVAL: Duration = Duration::from_secs(10);

/// Limita un aviso repetido: deja pasar el primero y después uno por intervalo, contando los que
/// calló entre medias.
struct Throttle {
    interval: Duration,
    last: Option<Instant>,
    suppressed: u64,
}

impl Throttle {
    fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
            suppressed: 0,
        }
    }

    /// `Some(n)` si toca escribir el aviso, con los `n` que se callaron desde el anterior; `None` si
    /// este se calla.
    fn allow(&mut self, now: Instant) -> Option<u64> {
        match self.last {
            Some(last) if now.saturating_duration_since(last) < self.interval => {
                self.suppressed = self.suppressed.saturating_add(1);
                None
            }
            _ => {
                self.last = Some(now);
                Some(std::mem::take(&mut self.suppressed))
            }
        }
    }
}

/// Estado que comparten el manejador y el trabajador.
struct Shared {
    queue: Mutex<VecDeque<SpeechText>>,
    capacity: usize,
    /// Despierta al trabajador cuando llega una frase; guarda un aviso si no estaba esperando.
    wake: Notify,
    /// Cada `stop` suma uno: el trabajador corta la frase en curso si el valor cambió desde que la
    /// tomó. Un `watch` no pierde el aviso aunque el trabajador no esté esperando en ese instante.
    stop: watch::Sender<u64>,
    dropped: AtomicU64,
    drop_warning: Mutex<Throttle>,
}

impl Shared {
    fn pop(&self) -> Option<SpeechText> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
    }
}

/// Manejador de la voz. Es barato de clonar: las copias comparten la misma cola y el mismo
/// trabajador.
#[derive(Clone)]
pub struct TtsHandle {
    shared: Arc<Shared>,
}

impl TtsHandle {
    /// Valida `text` con [`SpeechText::new`] y lo encola sin esperar. Con la cola llena descarta la
    /// frase **más antigua**, porque una frase de chat vieja ya no importa, y la cuenta; el contador
    /// se anota en el registro como `tts: N frases descartadas`, sin el texto.
    ///
    /// Devuelve el error de validación si el texto queda vacío o es demasiado largo.
    pub fn speak(&self, text: &str) -> Result<(), TtsError> {
        let text = SpeechText::new(text)?;
        let displaced = {
            let mut queue = self
                .shared
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let displaced = queue.len() >= self.shared.capacity;
            if displaced {
                queue.pop_front();
            }
            queue.push_back(text);
            displaced
        };
        self.shared.wake.notify_one();
        if displaced {
            self.count_dropped();
        }
        Ok(())
    }

    /// Vacía la cola y corta la frase en curso: el proceso del motor se mata y el sonido se
    /// detiene. Lo que se diga después suena con normalidad.
    pub fn stop(&self) {
        self.shared
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.shared.stop.send_modify(|count| *count += 1);
    }

    /// Frases que esperan turno, sin contar la que suena.
    pub fn queued(&self) -> usize {
        self.shared
            .queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Frases descartadas desde el arranque por tener la cola llena.
    pub fn dropped(&self) -> u64 {
        self.shared.dropped.load(Ordering::Relaxed)
    }

    fn count_dropped(&self) {
        let total = self.shared.dropped.fetch_add(1, Ordering::Relaxed) + 1;
        let due = self
            .shared
            .drop_warning
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow(Instant::now())
            .is_some();
        // El aviso se escribe con el cerrojo ya soltado.
        if due {
            log::warn!("tts: {total} frases descartadas");
        }
    }
}

/// La voz en marcha: el manejador y las tareas que la sirven. Al soltarla, corta lo que suene y
/// detiene las tareas.
pub(crate) struct TtsService {
    handle: TtsHandle,
    tasks: Vec<JoinHandle<()>>,
}

impl TtsService {
    /// Lanza el trabajador en `runtime`. `capacity` es el número de frases en espera (como mínimo
    /// una) y `out_dir` la carpeta donde el motor deja el audio.
    pub(crate) fn start(
        runtime: &Handle,
        capacity: usize,
        engine: Arc<dyn TtsEngine>,
        player: Arc<dyn AudioPlayer>,
        out_dir: PathBuf,
    ) -> Self {
        let (stop, _) = watch::channel(0);
        let shared = Arc::new(Shared {
            queue: Mutex::new(VecDeque::new()),
            capacity: capacity.max(1),
            wake: Notify::new(),
            stop,
            dropped: AtomicU64::new(0),
            drop_warning: Mutex::new(Throttle::new(DROP_WARNING_INTERVAL)),
        });
        let worker = runtime.spawn(run_worker(Arc::clone(&shared), engine, player, out_dir));
        Self {
            handle: TtsHandle { shared },
            tasks: vec![worker],
        }
    }

    /// Arranca la voz con Kokoro como motor y `rodio` como reproductor, según `[tts]`. Ninguno
    /// toca el disco ni el dispositivo hasta la primera frase: un programa o un modelo que falte
    /// se nota entonces, como un fallo de esa frase.
    pub(crate) fn with_adapters(
        runtime: &Handle,
        settings: &TtsSettings,
        cache_dir: &Path,
    ) -> Self {
        let engine = Arc::new(KokoroEngine::new(
            &settings.kokoro,
            Duration::from_secs(settings.timeout_seconds),
        ));
        let player = Arc::new(RodioPlayer::new(&settings.audio));
        Self::start(
            runtime,
            settings.queue_size,
            engine,
            player,
            cache_dir.join("tts"),
        )
    }

    pub(crate) fn handle(&self) -> TtsHandle {
        self.handle.clone()
    }
}

impl Drop for TtsService {
    fn drop(&mut self) {
        self.handle.stop();
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// Por qué no sonó una frase.
enum Failure {
    Synthesis(TtsError),
    Playback(PlayError),
}

impl Failure {
    /// Texto para el registro. Nunca lleva la frase: ni el motor ni el reproductor la reciben en
    /// sus errores, y aquí tampoco se pasa.
    fn message(&self) -> String {
        match self {
            Self::Synthesis(error) => error.to_string(),
            Self::Playback(error) => format!("no se pudo reproducir la voz: {error}"),
        }
    }
}

/// El WAV de una frase, que se borra al soltarlo: al terminar, al fallar y al cortar la frase.
struct ClipFile(AudioClip);

impl Drop for ClipFile {
    fn drop(&mut self) {
        // Si ya no existe, no hay nada que borrar.
        let _ = std::fs::remove_file(&self.0.path);
    }
}

async fn run_worker(
    shared: Arc<Shared>,
    engine: Arc<dyn TtsEngine>,
    player: Arc<dyn AudioPlayer>,
    out_dir: PathBuf,
) {
    let mut stop = shared.stop.subscribe();
    let mut failures = Throttle::new(FAILURE_WARNING_INTERVAL);
    loop {
        // Se marca lo visto antes de tomar la frase: un `stop` posterior corta esta frase y uno
        // anterior ya vació la cola.
        drop(stop.borrow_and_update());
        let Some(phrase) = shared.pop() else {
            shared.wake.notified().await;
            continue;
        };
        let work = speak_one(engine.as_ref(), player.as_ref(), &phrase, &out_dir);
        match until_stopped(work, stop.changed()).await {
            Some(Ok(())) => {}
            Some(Err(failure)) => report(&mut failures, &failure),
            None => log::debug!("tts: frase cortada"),
        }
    }
}

/// Espera a `work` y devuelve su resultado, o `None` si `stopped` termina antes; en ese caso `work`
/// se suelta, lo que mata el proceso del motor y corta el sonido. Si ambos están listos gana
/// `work`. Se escribe a mano para no depender de la función `macros` de `tokio` (`select!`).
async fn until_stopped<T>(work: impl Future<Output = T>, stopped: impl Future) -> Option<T> {
    let mut work = pin!(work);
    let mut stopped = pin!(stopped);
    poll_fn(|cx| {
        if let Poll::Ready(result) = work.as_mut().poll(cx) {
            return Poll::Ready(Some(result));
        }
        if stopped.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}

/// Sintetiza y reproduce una frase. El archivo se borra al salir, también si se corta a medias.
async fn speak_one(
    engine: &dyn TtsEngine,
    player: &dyn AudioPlayer,
    phrase: &SpeechText,
    out_dir: &Path,
) -> Result<(), Failure> {
    let clip = engine
        .synthesize(phrase, out_dir)
        .await
        .map_err(Failure::Synthesis)?;
    let clip = ClipFile(clip);
    player.play(&clip.0).await.map_err(Failure::Playback)
}

fn report(failures: &mut Throttle, failure: &Failure) {
    if let Some(silenced) = failures.allow(Instant::now()) {
        if silenced == 0 {
            log::warn!("tts: {}", failure.message());
        } else {
            log::warn!(
                "tts: {} ({silenced} avisos más callados)",
                failure.message()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::atomic::AtomicBool};
    use syon_app::{PlayFuture, SynthFuture};
    use tokio::runtime::{Builder, Runtime};

    /// Marca que se soltó el futuro del motor, es decir, que se cortó la síntesis.
    struct CutFlag(Arc<AtomicBool>);

    impl Drop for CutFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Motor falso: escribe un archivo de verdad, anota cada texto y puede fallar o esperar.
    #[derive(Default)]
    struct FakeEngine {
        texts: Mutex<Vec<String>>,
        fail_first: AtomicBool,
        /// Con `true`, la síntesis se queda esperando hasta que se abra.
        gate: Mutex<Option<Arc<Notify>>>,
        cut: Arc<AtomicBool>,
        counter: AtomicU64,
    }

    impl TtsEngine for FakeEngine {
        fn synthesize<'a>(&'a self, text: &'a SpeechText, out_dir: &'a Path) -> SynthFuture<'a> {
            Box::pin(async move {
                self.texts.lock().unwrap().push(text.as_str().to_owned());
                let _cut = CutFlag(Arc::clone(&self.cut));
                let gate = self.gate.lock().unwrap().clone();
                if let Some(gate) = gate {
                    gate.notified().await;
                }
                if self.fail_first.swap(false, Ordering::SeqCst) {
                    return Err(TtsError::Failed("el programa terminó con error".into()));
                }
                fs::create_dir_all(out_dir).unwrap();
                let n = self.counter.fetch_add(1, Ordering::SeqCst);
                let path = out_dir.join(format!("clip-{n}.wav"));
                fs::write(&path, b"RIFF").unwrap();
                // Un clip entregado ya no se considera cortado.
                std::mem::forget(_cut);
                Ok(AudioClip { path })
            })
        }
    }

    /// Reproductor falso: anota qué sonó (y que el archivo existía) y puede fallar.
    #[derive(Default)]
    struct FakePlayer {
        played: Mutex<Vec<bool>>,
        fail: AtomicBool,
    }

    impl AudioPlayer for FakePlayer {
        fn play<'a>(&'a self, clip: &'a AudioClip) -> PlayFuture<'a> {
            Box::pin(async move {
                self.played.lock().unwrap().push(clip.path.is_file());
                if self.fail.load(Ordering::SeqCst) {
                    return Err(PlayError::NoDevice);
                }
                Ok(())
            })
        }
    }

    struct Fixture {
        _runtime: Runtime,
        service: TtsService,
        engine: Arc<FakeEngine>,
        player: Arc<FakePlayer>,
        dir: PathBuf,
    }

    fn fixture(name: &str, capacity: usize) -> Fixture {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let engine = Arc::new(FakeEngine::default());
        let player = Arc::new(FakePlayer::default());
        let dir = std::env::temp_dir().join(format!("syon-tts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let service = TtsService::start(
            runtime.handle(),
            capacity,
            engine.clone(),
            player.clone(),
            dir.clone(),
        );
        Fixture {
            _runtime: runtime,
            service,
            engine,
            player,
            dir,
        }
    }

    impl Fixture {
        fn texts(&self) -> Vec<String> {
            self.engine.texts.lock().unwrap().clone()
        }

        fn played(&self) -> usize {
            self.player.played.lock().unwrap().len()
        }

        fn files(&self) -> usize {
            fs::read_dir(&self.dir).map_or(0, |entries| entries.count())
        }

        /// Espera hasta 5 s a que se cumpla `condition`.
        fn eventually(&self, what: &str, condition: impl Fn(&Self) -> bool) {
            for _ in 0..1000 {
                if condition(self) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("no se cumplió a tiempo: {what}");
        }

        fn close_gate(&self) -> Arc<Notify> {
            let gate = Arc::new(Notify::new());
            *self.engine.gate.lock().unwrap() = Some(Arc::clone(&gate));
            gate
        }

        fn open_gate(&self) {
            *self.engine.gate.lock().unwrap() = None;
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn speak_valida_el_texto_y_encola_una_frase_recortada() {
        let f = fixture("valida", 4);
        let handle = f.service.handle();
        assert_eq!(handle.speak("   "), Err(TtsError::Empty));
        let long = "a".repeat(syon_app::MAX_SPEECH_CHARS + 1);
        assert_eq!(
            handle.speak(&long),
            Err(TtsError::TooLong {
                max: syon_app::MAX_SPEECH_CHARS
            })
        );
        handle.speak("  hola  ").unwrap();
        f.eventually("suena la frase", |f| f.played() == 1);
        assert_eq!(f.texts(), vec!["hola".to_owned()]);
    }

    #[test]
    fn con_la_cola_llena_se_descarta_lo_mas_antiguo_y_se_cuenta_sin_bloquear() {
        let f = fixture("llena", 2);
        let gate = f.close_gate();
        let handle = f.service.handle();
        handle.speak("A").unwrap();
        f.eventually("el trabajador toma A", |f| f.texts().len() == 1);
        // A está en curso; la cola admite dos frases más.
        for text in ["B", "C", "D", "E"] {
            handle.speak(text).unwrap();
        }
        assert_eq!(handle.queued(), 2);
        assert_eq!(handle.dropped(), 2);
        f.open_gate();
        gate.notify_one();
        f.eventually("suenan A, D y E", |f| f.played() == 3);
        assert_eq!(f.texts(), ["A", "D", "E"]);
    }

    #[test]
    fn un_fallo_del_motor_descarta_la_frase_y_sigue_con_la_siguiente() {
        let f = fixture("fallo", 4);
        f.engine.fail_first.store(true, Ordering::SeqCst);
        let handle = f.service.handle();
        handle.speak("A").unwrap();
        handle.speak("B").unwrap();
        f.eventually("el motor ve las dos frases", |f| f.texts().len() == 2);
        f.eventually("suena B", |f| f.played() == 1);
        assert_eq!(f.texts(), ["A", "B"]);
    }

    #[test]
    fn el_archivo_se_borra_al_sonar_y_tambien_si_falla_la_reproduccion() {
        let f = fixture("borrado", 4);
        let handle = f.service.handle();
        handle.speak("A").unwrap();
        f.eventually("suena A", |f| f.played() == 1);
        f.eventually("se borra el archivo de A", |f| f.files() == 0);
        f.player.fail.store(true, Ordering::SeqCst);
        handle.speak("B").unwrap();
        f.eventually("falla B", |f| f.played() == 2);
        f.eventually("se borra el archivo de B", |f| f.files() == 0);
        assert_eq!(*f.player.played.lock().unwrap(), [true, true]);
    }

    #[test]
    fn stop_vacia_la_cola_y_corta_la_frase_en_curso() {
        let f = fixture("stop", 8);
        let _gate = f.close_gate();
        let handle = f.service.handle();
        handle.speak("A").unwrap();
        f.eventually("el trabajador toma A", |f| f.texts().len() == 1);
        handle.speak("B").unwrap();
        handle.speak("C").unwrap();
        assert_eq!(handle.queued(), 2);
        handle.stop();
        assert_eq!(handle.queued(), 0);
        f.eventually("se corta la síntesis de A", |f| {
            f.engine.cut.load(Ordering::SeqCst)
        });
        // Lo que se diga después suena, y B y C no vuelven.
        f.open_gate();
        handle.speak("D").unwrap();
        f.eventually("suena D", |f| f.played() == 1);
        assert_eq!(f.texts(), ["A", "D"]);
    }

    #[test]
    fn el_mensaje_de_fallo_no_lleva_la_frase() {
        let synthesis = Failure::Synthesis(TtsError::Failed("salida 1".into())).message();
        assert_eq!(synthesis, "no se pudo sintetizar la voz: salida 1");
        let playback = Failure::Playback(PlayError::NoDevice).message();
        assert!(
            playback.starts_with("no se pudo reproducir la voz"),
            "{playback}"
        );
    }

    #[test]
    fn el_aviso_repetido_deja_pasar_el_primero_y_cuenta_los_callados() {
        let mut throttle = Throttle::new(Duration::from_secs(10));
        let start = Instant::now();
        assert_eq!(throttle.allow(start), Some(0));
        assert_eq!(throttle.allow(start + Duration::from_secs(1)), None);
        assert_eq!(throttle.allow(start + Duration::from_secs(2)), None);
        assert_eq!(throttle.allow(start + Duration::from_secs(11)), Some(2));
        assert_eq!(throttle.allow(start + Duration::from_secs(12)), None);
    }
}
