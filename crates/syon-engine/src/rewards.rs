//! Las recompensas del engine: un consumidor del bus que, al canjearse una recompensa con medio
//! asociado, manda la alerta al overlay (diseño 008, sección 5).
//!
//! El bus nunca espera a este consumidor: lee de su propia cola y el overlay recibe la alerta sin que
//! nadie espere a que termine de mostrarse.

use crate::EventBus;
use std::{
    path::PathBuf,
    sync::{Arc, PoisonError, RwLock},
};
use syon_app::{AlertOverlay, OverlayError, RewardAlert, RewardBook, RewardKey, RewardStore};
use syon_domain::{Event, EventKind};
use tokio::{runtime::Handle, task::JoinHandle};

/// Capacidad de la cola de eventos de este consumidor.
const QUEUE_CAPACITY: usize = 256;

/// Quien quiera saber qué se hizo con cada evento (la consola de `syon run`). Se llama desde la tarea
/// del servicio, con el evento y su resultado, y debe volver pronto: mientras tarda, no se atienden más
/// canjes. Recibe también los eventos que no son canjes, con [`RewardOutcome::Ignored`].
pub type RewardObserver = Arc<dyn Fn(&Event, &RewardOutcome) + Send + Sync>;

/// Qué hizo el servicio con un evento. Sirve para el registro, para el observador y para las pruebas.
#[derive(Debug, PartialEq)]
pub enum RewardOutcome {
    /// No era un canje de recompensa.
    Ignored,
    /// El canje no traía título.
    BlankTitle,
    /// La recompensa no tiene medio asociado: es lo normal en la mayoría.
    NoMapping,
    /// Tiene medio, pero el archivo no existe o no es un archivo.
    MissingFile(PathBuf),
    /// La alerta llegó al overlay.
    Shown,
    /// El overlay no pudo recibirla.
    OverlayFailed(OverlayError),
}

/// Busca la alerta de un evento. No toca el disco ni el overlay. El texto que escribió quien canjeó
/// (`input`) no se usa: es dato de terceros y la alerta no lo lleva.
fn lookup(book: &RewardBook, event: &Event) -> Result<RewardAlert, RewardOutcome> {
    let EventKind::RewardRedeemed { title, .. } = &event.kind else {
        return Err(RewardOutcome::Ignored);
    };
    let Ok(key) = RewardKey::new(event.platform, title) else {
        return Err(RewardOutcome::BlankTitle);
    };
    book.find(&key)
        .map(syon_app::RewardMapping::alert)
        .ok_or(RewardOutcome::NoMapping)
}

/// Atiende un evento: busca la asociación, comprueba el archivo fuera del hilo del runtime y llama al
/// overlay. Nada de esto falla hacia fuera: el resultado dice qué pasó.
async fn process(
    book: &RwLock<RewardBook>,
    overlay: &Arc<dyn AlertOverlay>,
    event: &Event,
) -> RewardOutcome {
    // El cerrojo se suelta antes de esperar nada.
    let found = lookup(&book.read().unwrap_or_else(PoisonError::into_inner), event);
    let alert = match found {
        Ok(alert) => alert,
        Err(outcome) => return outcome,
    };
    let path = alert.media.clone();
    let exists = {
        let path = path.clone();
        tokio::task::spawn_blocking(move || path.is_file())
            .await
            .unwrap_or(false)
    };
    if !exists {
        return RewardOutcome::MissingFile(path);
    }
    match overlay.show(&alert) {
        Ok(()) => RewardOutcome::Shown,
        Err(error) => RewardOutcome::OverlayFailed(error),
    }
}

/// Lee las asociaciones del almacén para arrancar el servicio y deja en el registro lo que descartó. Nunca
/// falla hacia fuera: si el almacén no se puede leer arranca sin asociaciones y lo avisa, sin escribir nada
/// en él, de modo que un archivo ilegible no se pierde. Con una clave repetida gana la primera.
pub(crate) fn load_book(store: &dyn RewardStore) -> RewardBook {
    let load = match store.load() {
        Ok(load) => load,
        Err(error) => {
            log::warn!("recompensas: no se pudieron cargar, se arranca sin asociaciones: {error}");
            return RewardBook::default();
        }
    };
    for warning in &load.warnings {
        log::warn!("recompensas: se descartó una asociación: {warning}");
    }
    let (book, repeated) = RewardBook::from_mappings(load.mappings);
    for key in &repeated {
        log::warn!(
            "recompensas: {:?} de {:?} está repetida; gana la primera",
            key.title(),
            key.platform()
        );
    }
    log::info!(
        "recompensas: {} asociaciones cargadas, {} descartadas",
        book.len(),
        load.warnings.len() + repeated.len()
    );
    book
}

/// El servicio de recompensas en marcha. Al soltarlo, detiene su tarea.
pub struct RewardService {
    book: Arc<RwLock<RewardBook>>,
    observer: Arc<RwLock<Option<RewardObserver>>>,
    task: JoinHandle<()>,
}

impl RewardService {
    /// Suscribe el consumidor `rewards` al bus y lo lanza en `runtime`, con las asociaciones de `book`.
    pub fn start(
        runtime: &Handle,
        bus: &EventBus,
        book: RewardBook,
        overlay: Arc<dyn AlertOverlay>,
    ) -> Self {
        let book = Arc::new(RwLock::new(book));
        let mut receiver = bus.subscribe("rewards", QUEUE_CAPACITY);
        let observer: Arc<RwLock<Option<RewardObserver>>> = Arc::default();
        let shared = Arc::clone(&book);
        let watcher = Arc::clone(&observer);
        let task = runtime.spawn(async move {
            while let Some(event) = receiver.recv().await {
                let outcome = process(&shared, &overlay, &event).await;
                log_outcome(&event, &outcome);
                // Se clona antes de llamar para no tener el cerrojo tomado durante el aviso.
                let current = watcher
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                if let Some(observe) = current {
                    observe(&event, &outcome);
                }
            }
        });
        Self {
            book,
            observer,
            task,
        }
    }

    /// Fija quién se entera del resultado de cada evento; sustituye al anterior. Los eventos que ya se
    /// estaban atendiendo avisan al anterior.
    pub fn set_observer(&self, observer: RewardObserver) {
        *self
            .observer
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(observer);
    }

    /// Sustituye las asociaciones por otras, sin parar el servicio. Los canjes que ya se estaban
    /// atendiendo usan las anteriores.
    pub fn reload(&self, book: RewardBook) {
        *self.book.write().unwrap_or_else(PoisonError::into_inner) = book;
    }
}

impl Drop for RewardService {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn log_outcome(event: &Event, outcome: &RewardOutcome) {
    let title = match &event.kind {
        EventKind::RewardRedeemed { title, .. } => title.as_str(),
        _ => return,
    };
    match outcome {
        RewardOutcome::Ignored => {}
        RewardOutcome::BlankTitle => log::warn!(
            "recompensas: un canje de {:?} no traía título",
            event.platform
        ),
        RewardOutcome::NoMapping => {
            log::info!(
                "recompensas: sin asociación para {title:?} en {:?}",
                event.platform
            );
        }
        RewardOutcome::MissingFile(path) => log::warn!(
            "recompensas: el archivo de {title:?} no existe: {}",
            path.display()
        ),
        RewardOutcome::Shown => log::info!("recompensas: {title:?} enviada al overlay"),
        RewardOutcome::OverlayFailed(error) => {
            log::warn!("recompensas: {title:?} no se pudo mostrar: {error}");
        }
    }
}

/// Overlay que solo registra la alerta en el log. Sirve hasta que el servidor de overlays (F6) exista:
/// permite contrastar los canjes sin ver nada en pantalla.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogOverlay;

impl AlertOverlay for LogOverlay {
    fn show(&self, alert: &RewardAlert) -> Result<(), OverlayError> {
        log::info!(
            "recompensas: alerta {:?} ({:?}) con {}",
            alert.title,
            alert.kind,
            alert.media.display()
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::Path,
        sync::{
            Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread,
        time::Duration,
    };
    use syon_app::{RewardDisplay, RewardMapping};
    use syon_domain::{EventKind as Kind, Platform, Timestamp, User};
    use tokio::runtime::{Builder, Runtime};

    #[derive(Default)]
    struct FakeOverlay {
        alerts: Mutex<Vec<RewardAlert>>,
        fail_next: AtomicBool,
    }

    impl AlertOverlay for FakeOverlay {
        fn show(&self, alert: &RewardAlert) -> Result<(), OverlayError> {
            if self.fail_next.swap(false, Ordering::SeqCst) {
                return Err(OverlayError::Unavailable);
            }
            self.alerts.lock().unwrap().push(alert.clone());
            Ok(())
        }
    }

    impl FakeOverlay {
        fn shown(&self) -> Vec<RewardAlert> {
            self.alerts.lock().unwrap().clone()
        }
    }

    fn redeemed(platform: Platform, title: &str) -> Event {
        Event {
            platform,
            received_at: Timestamp::from_unix_ms(1),
            kind: Kind::RewardRedeemed {
                user: User::new("persona"),
                title: title.to_owned(),
                input: Some("texto de un tercero".to_owned()),
            },
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("syon-rewards-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn book_with(title: &str, media: &Path) -> RewardBook {
        let key = RewardKey::new(Platform::Kick, title).unwrap();
        let mapping =
            RewardMapping::new(key, media.to_path_buf(), RewardDisplay::default()).unwrap();
        RewardBook::from_mappings(vec![mapping]).0
    }

    fn runtime() -> Runtime {
        Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap()
    }

    fn run(book: RewardBook, overlay: &Arc<FakeOverlay>, event: &Event) -> RewardOutcome {
        let book = RwLock::new(book);
        let overlay: Arc<dyn AlertOverlay> = overlay.clone();
        runtime().block_on(process(&book, &overlay, event))
    }

    fn eventually(what: &str, condition: impl Fn() -> bool) {
        for _ in 0..1000 {
            if condition() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no se cumplió a tiempo: {what}");
    }

    #[test]
    fn un_canje_con_asociacion_y_archivo_llega_al_overlay_una_vez() {
        let dir = scratch("llega");
        let file = dir.join("baile.mp4");
        fs::write(&file, b"x").unwrap();
        let overlay = Arc::new(FakeOverlay::default());
        let outcome = run(
            book_with("Baile", &file),
            &overlay,
            &redeemed(Platform::Kick, "  baile "),
        );
        assert_eq!(outcome, RewardOutcome::Shown);
        let shown = overlay.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].title, "Baile");
        assert_eq!(shown[0].media, file);
    }

    #[test]
    fn sin_asociacion_en_esa_plataforma_o_con_titulo_en_blanco_no_llama() {
        let dir = scratch("sin");
        let file = dir.join("a.png");
        fs::write(&file, b"x").unwrap();
        let overlay = Arc::new(FakeOverlay::default());
        let book = book_with("Baile", &file);
        assert_eq!(
            run(book.clone(), &overlay, &redeemed(Platform::Kick, "Otra")),
            RewardOutcome::NoMapping
        );
        // Misma recompensa, otra plataforma: no coincide.
        assert_eq!(
            run(book.clone(), &overlay, &redeemed(Platform::Twitch, "Baile")),
            RewardOutcome::NoMapping
        );
        assert_eq!(
            run(book, &overlay, &redeemed(Platform::Kick, "   ")),
            RewardOutcome::BlankTitle
        );
        assert!(overlay.shown().is_empty());
    }

    #[test]
    fn con_el_archivo_ausente_no_llama_y_dice_la_ruta() {
        let dir = scratch("ausente");
        let missing = dir.join("no-existe.mp4");
        let overlay = Arc::new(FakeOverlay::default());
        let outcome = run(
            book_with("Baile", &missing),
            &overlay,
            &redeemed(Platform::Kick, "Baile"),
        );
        assert_eq!(outcome, RewardOutcome::MissingFile(missing));
        assert!(overlay.shown().is_empty());
    }

    #[test]
    fn una_carpeta_con_el_nombre_del_archivo_cuenta_como_ausente() {
        let dir = scratch("carpeta");
        let folder = dir.join("clip.mp4");
        fs::create_dir_all(&folder).unwrap();
        let overlay = Arc::new(FakeOverlay::default());
        let outcome = run(
            book_with("Baile", &folder),
            &overlay,
            &redeemed(Platform::Kick, "Baile"),
        );
        assert_eq!(outcome, RewardOutcome::MissingFile(folder));
    }

    #[test]
    fn lo_que_no_es_un_canje_se_ignora() {
        let overlay = Arc::new(FakeOverlay::default());
        let other = Event {
            platform: Platform::Kick,
            received_at: Timestamp::from_unix_ms(1),
            kind: Kind::Unknown {
                name: "otra cosa".to_owned(),
            },
        };
        assert_eq!(
            run(RewardBook::default(), &overlay, &other),
            RewardOutcome::Ignored
        );
    }

    #[test]
    fn la_alerta_no_lleva_el_texto_ni_el_usuario_del_canje() {
        let dir = scratch("privado");
        let file = dir.join("a.png");
        fs::write(&file, b"x").unwrap();
        let alert = lookup(
            &book_with("Baile", &file),
            &redeemed(Platform::Kick, "Baile"),
        )
        .unwrap();
        let text = format!("{alert:?}");
        assert!(!text.contains("tercero"), "{text}");
        assert!(!text.contains("persona"), "{text}");
    }

    #[test]
    fn el_servicio_atiende_el_bus_y_un_fallo_del_overlay_no_lo_detiene() {
        use syon_app::EventSink;
        let dir = scratch("servicio");
        let file = dir.join("a.png");
        fs::write(&file, b"x").unwrap();
        let runtime = runtime();
        let bus = EventBus::new();
        let overlay = Arc::new(FakeOverlay::default());
        overlay.fail_next.store(true, Ordering::SeqCst);
        let service = RewardService::start(
            runtime.handle(),
            &bus,
            book_with("Baile", &file),
            overlay.clone(),
        );

        // El primero falla en el overlay; el segundo debe llegar igualmente.
        bus.publish(redeemed(Platform::Kick, "Baile"));
        bus.publish(redeemed(Platform::Kick, "Baile"));
        eventually("el segundo canje llega", || overlay.shown().len() == 1);

        // Sustituir las asociaciones afecta a los canjes siguientes: «Baile» ya no tiene medio y
        // «Risa» sí. Los canjes se atienden en orden, así que cuando llega «Risa» «Baile» ya pasó.
        let key = RewardKey::new(Platform::Kick, "Risa").unwrap();
        let risa = RewardMapping::new(key, file.clone(), RewardDisplay::default()).unwrap();
        service.reload(RewardBook::from_mappings(vec![risa]).0);
        bus.publish(redeemed(Platform::Kick, "Baile"));
        bus.publish(redeemed(Platform::Kick, "Risa"));
        eventually("llega el canje de la recompensa nueva", || {
            overlay.shown().len() == 2
        });
        let titles: Vec<_> = overlay.shown().into_iter().map(|a| a.title).collect();
        assert_eq!(titles, ["Baile", "Risa"]);
    }

    #[test]
    fn el_observador_recibe_el_resultado_de_cada_canje() {
        use syon_app::EventSink;
        let dir = scratch("observador");
        let file = dir.join("a.png");
        fs::write(&file, b"x").unwrap();
        let runtime = runtime();
        let bus = EventBus::new();
        let overlay = Arc::new(FakeOverlay::default());
        let service = RewardService::start(
            runtime.handle(),
            &bus,
            book_with("Baile", &file),
            overlay.clone(),
        );
        let seen: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
        let sink = Arc::clone(&seen);
        service.set_observer(Arc::new(move |event, outcome| {
            if let EventKind::RewardRedeemed { title, .. } = &event.kind {
                sink.lock()
                    .unwrap()
                    .push((title.clone(), *outcome == RewardOutcome::Shown));
            }
        }));

        bus.publish(redeemed(Platform::Kick, "Baile"));
        bus.publish(redeemed(Platform::Kick, "Otra"));
        eventually("el observador recibe los dos canjes", || {
            seen.lock().unwrap().len() == 2
        });
        assert_eq!(
            *seen.lock().unwrap(),
            [("Baile".to_owned(), true), ("Otra".to_owned(), false)]
        );
    }

    #[test]
    fn el_overlay_de_registro_acepta_cualquier_alerta() {
        let dir = scratch("log");
        let file = dir.join("a.png");
        fs::write(&file, b"x").unwrap();
        let alert = lookup(
            &book_with("Baile", &file),
            &redeemed(Platform::Kick, "Baile"),
        )
        .unwrap();
        assert_eq!(LogOverlay.show(&alert), Ok(()));
    }

    use std::sync::atomic::AtomicUsize;
    use syon_app::{RewardStoreError, RewardsLoad};

    /// Almacén falso: devuelve lo que se le diga y cuenta las escrituras.
    struct FakeStore {
        load: Mutex<Option<Result<RewardsLoad, RewardStoreError>>>,
        saves: AtomicUsize,
    }

    impl FakeStore {
        fn new(load: Result<RewardsLoad, RewardStoreError>) -> Self {
            Self {
                load: Mutex::new(Some(load)),
                saves: AtomicUsize::new(0),
            }
        }
    }

    impl RewardStore for FakeStore {
        fn load(&self) -> Result<RewardsLoad, RewardStoreError> {
            self.load.lock().unwrap().take().unwrap()
        }

        fn save(&self, _mappings: &[RewardMapping]) -> Result<(), RewardStoreError> {
            self.saves.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    fn mapping(title: &str, media: &str) -> RewardMapping {
        let key = RewardKey::new(Platform::Kick, title).unwrap();
        RewardMapping::new(key, PathBuf::from(media), RewardDisplay::default()).unwrap()
    }

    #[test]
    fn load_book_se_queda_con_las_validas_aunque_el_almacen_descartara_otras() {
        let store = FakeStore::new(Ok(RewardsLoad {
            mappings: vec![mapping("Una", "/m/a.png"), mapping("Dos", "/m/b.mp3")],
            warnings: vec!["recompensa 3: la plataforma es desconocida".to_owned()],
        }));
        let book = load_book(&store);
        assert_eq!(book.len(), 2);
        let key = RewardKey::new(Platform::Kick, "dos").unwrap();
        assert!(book.find(&key).is_some());
    }

    #[test]
    fn load_book_con_una_clave_repetida_gana_la_primera() {
        let store = FakeStore::new(Ok(RewardsLoad {
            mappings: vec![
                mapping("Igual", "/m/uno.png"),
                mapping("IGUAL", "/m/dos.png"),
            ],
            warnings: Vec::new(),
        }));
        let book = load_book(&store);
        assert_eq!(book.len(), 1);
        assert_eq!(book.mappings()[0].media(), Path::new("/m/uno.png"));
    }

    #[test]
    fn load_book_con_un_almacen_ilegible_arranca_vacio_y_no_escribe() {
        let store = FakeStore::new(Err(RewardStoreError::Invalid {
            path: PathBuf::from("/datos/rewards.sqlite3"),
            detail: "el archivo no es una base de datos SQLite".to_owned(),
        }));
        let book = load_book(&store);
        assert!(book.is_empty());
        assert_eq!(store.saves.load(Ordering::SeqCst), 0);
    }
}
