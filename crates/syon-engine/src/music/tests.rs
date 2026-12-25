use super::*;
use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, AtomicU8},
};
use syon_app::{
    HistoryEntry, MusicPlayFuture, MusicStoreError, OverlayError, Playlist, PlaylistSummary,
};
use syon_domain::{MessageId, User};
use tokio::runtime::{Builder, Runtime};

const A: &str = "AAAAAAAAAAA";
const B: &str = "BBBBBBBBBBB";
const C: &str = "CCCCCCCCCCC";

fn track(id: &str, seconds: u64) -> Track {
    Track {
        id: VideoId::parse(id).unwrap(),
        title: format!("Canción {}", &id[..1]),
        artist: "Artista".into(),
        duration: Duration::from_secs(seconds),
        thumbnail: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
    }
}

fn user(name: &str) -> Requester {
    Requester {
        platform: Platform::Twitch,
        // «ana» es quien escribe en los eventos de chat de estas pruebas, con el id 42.
        author_id: Some(if name == "ana" { "42" } else { name }.to_owned()),
        name: name.to_owned(),
    }
}

fn settings() -> MusicSettings {
    MusicSettings {
        enabled: true,
        user_cooldown_seconds: 0,
        max_queue_size: 20,
        max_user_songs: 20,
        max_song_duration_minutes: 5,
        ..MusicSettings::default()
    }
}

/// Fuente falsa: conoce unas pistas por búsqueda o identificador y anota lo que le piden.
#[derive(Default)]
struct FakeSource {
    tracks: Mutex<HashMap<String, Track>>,
    failing_open: Mutex<HashSet<String>>,
    searches: AtomicUsize,
    opened: Mutex<Vec<String>>,
}

impl FakeSource {
    fn know(&self, key: &str, track: Track) {
        self.tracks.lock().unwrap().insert(key.to_owned(), track);
    }
}

impl TrackSource for FakeSource {
    fn search<'a>(&'a self, query: &'a str) -> TrackSourceFuture<'a, Track> {
        Box::pin(async move {
            self.searches.fetch_add(1, Ordering::SeqCst);
            self.tracks
                .lock()
                .unwrap()
                .get(&query.to_lowercase())
                .cloned()
                .ok_or(TrackSourceError::NotFound)
        })
    }

    fn lookup<'a>(&'a self, id: &'a VideoId) -> TrackSourceFuture<'a, Track> {
        Box::pin(async move {
            self.tracks
                .lock()
                .unwrap()
                .get(id.as_str())
                .cloned()
                .ok_or(TrackSourceError::NotFound)
        })
    }

    fn open<'a>(&'a self, track: &'a Track, _max_bytes: u64) -> TrackSourceFuture<'a, TrackAudio> {
        Box::pin(async move {
            self.opened
                .lock()
                .unwrap()
                .push(track.id.as_str().to_owned());
            if self
                .failing_open
                .lock()
                .unwrap()
                .contains(track.id.as_str())
            {
                return Err(TrackSourceError::Unavailable("sin audio".into()));
            }
            Ok(TrackAudio::new(vec![1, 2, 3]))
        })
    }
}

/// Reproductor falso: cada pista suena hasta que la prueba llama a `finish`.
#[derive(Default)]
struct FakePlayer {
    finish: Notify,
    played: Mutex<Vec<u8>>,
    paused: AtomicBool,
    volume: AtomicU8,
    fail_next: AtomicBool,
}

impl FakePlayer {
    fn finish(&self) {
        self.finish.notify_one();
    }

    fn plays(&self) -> usize {
        self.played.lock().unwrap().len()
    }
}

impl MusicPlayer for FakePlayer {
    fn play<'a>(&'a self, _audio: &'a TrackAudio, volume: u8) -> MusicPlayFuture<'a> {
        Box::pin(async move {
            self.played.lock().unwrap().push(volume);
            if self.fail_next.swap(false, Ordering::SeqCst) {
                return Err(MusicPlayerError::Decode);
            }
            self.finish.notified().await;
            Ok(())
        })
    }

    fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }

    fn set_volume(&self, volume: u8) {
        self.volume.store(volume, Ordering::SeqCst);
    }

    fn position(&self) -> Option<Duration> {
        Some(Duration::from_secs(5))
    }

    fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
}

/// Almacén en memoria.
#[derive(Default)]
struct FakeStore {
    state: Mutex<MusicState>,
    history: Mutex<Vec<HistoryEntry>>,
    cache: Mutex<HashMap<String, Track>>,
    playlists: Mutex<HashMap<String, Playlist>>,
}

impl MusicStore for FakeStore {
    fn load_state(&self) -> Result<MusicState, MusicStoreError> {
        Ok(self.state.lock().unwrap().clone())
    }

    fn save_state(&self, state: &MusicState) -> Result<(), MusicStoreError> {
        *self.state.lock().unwrap() = state.clone();
        Ok(())
    }

    fn record_history(&self, entry: &HistoryEntry) -> Result<(), MusicStoreError> {
        self.history.lock().unwrap().push(entry.clone());
        Ok(())
    }

    fn recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, MusicStoreError> {
        Ok(self
            .history
            .lock()
            .unwrap()
            .iter()
            .take(limit)
            .cloned()
            .collect())
    }

    fn list_playlists(&self) -> Result<Vec<PlaylistSummary>, MusicStoreError> {
        let mut all: Vec<PlaylistSummary> = self
            .playlists
            .lock()
            .unwrap()
            .values()
            .map(|playlist| PlaylistSummary {
                name: playlist.name().to_owned(),
                tracks: playlist.tracks.len(),
            })
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }

    fn load_playlist(&self, name: &str) -> Result<Option<Playlist>, MusicStoreError> {
        Ok(self
            .playlists
            .lock()
            .unwrap()
            .get(&name.trim().to_lowercase())
            .cloned())
    }

    fn save_playlist(&self, playlist: &Playlist) -> Result<(), MusicStoreError> {
        self.playlists
            .lock()
            .unwrap()
            .insert(playlist.name().to_lowercase(), playlist.clone());
        Ok(())
    }

    fn delete_playlist(&self, name: &str) -> Result<bool, MusicStoreError> {
        Ok(self
            .playlists
            .lock()
            .unwrap()
            .remove(&name.trim().to_lowercase())
            .is_some())
    }

    fn cached_search(
        &self,
        query: &str,
        _newer_than: Timestamp,
    ) -> Result<Option<Track>, MusicStoreError> {
        Ok(self
            .cache
            .lock()
            .unwrap()
            .get(&query.to_lowercase())
            .cloned())
    }

    fn cache_search(
        &self,
        query: &str,
        track: &Track,
        _now: Timestamp,
    ) -> Result<(), MusicStoreError> {
        self.cache
            .lock()
            .unwrap()
            .insert(query.to_lowercase(), track.clone());
        Ok(())
    }
}

/// Overlay que anota lo publicado.
#[derive(Default)]
struct Recorder {
    seen: Mutex<Vec<Option<NowPlaying>>>,
}

impl Recorder {
    fn last(&self) -> Option<Option<NowPlaying>> {
        self.seen.lock().unwrap().last().cloned()
    }
}

impl OverlayPublisher for Recorder {
    fn publish(&self, event: OverlayEvent) -> Result<usize, OverlayError> {
        if let OverlayEvent::Music(playing) = event {
            self.seen.lock().unwrap().push(playing);
        }
        Ok(1)
    }
}

struct Fixture {
    runtime: Runtime,
    service: MusicService,
    handle: MusicHandle,
    source: Arc<FakeSource>,
    player: Arc<FakePlayer>,
    store: Arc<FakeStore>,
    overlay: Arc<Recorder>,
    announced: Arc<Mutex<Vec<(Platform, String)>>>,
}

impl Fixture {
    fn new(settings: &MusicSettings) -> Self {
        Self::with_store(settings, Arc::new(FakeStore::default()))
    }

    fn with_store(settings: &MusicSettings, store: Arc<FakeStore>) -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let source = Arc::new(FakeSource::default());
        source.know("mi cancion", track(A, 120));
        source.know("otra cancion", track(B, 120));
        source.know("tercera", track(C, 120));
        source.know("larga", track("LLLLLLLLLLL", 3600));
        let player = Arc::new(FakePlayer::default());
        let overlay = Arc::new(Recorder::default());
        let announced = Arc::new(Mutex::new(Vec::new()));
        let announcer: Announcer = {
            let announced = Arc::clone(&announced);
            Arc::new(move |platform, text| announced.lock().unwrap().push((platform, text)))
        };
        let service = MusicService::start_with(
            runtime.handle(),
            settings,
            MusicPorts {
                source: Arc::clone(&source) as Arc<dyn TrackSource>,
                player: Arc::clone(&player) as Arc<dyn MusicPlayer>,
                store: Arc::clone(&store) as Arc<dyn MusicStore>,
                overlay: Some(Arc::clone(&overlay) as Arc<dyn OverlayPublisher>),
                media: None,
                announce: Some(announcer),
            },
            Duration::from_millis(10),
        );
        Self {
            runtime,
            handle: service.handle(),
            service,
            source,
            player,
            store,
            overlay,
            announced,
        }
    }

    fn request(&self, text: &str, who: Option<&str>) -> Result<Requested, MusicError> {
        self.runtime
            .block_on(self.handle.request(text, who.map(user)))
    }

    /// Espera a que se cumpla una condición, hasta 3 segundos.
    fn wait(&self, what: &str, condition: impl Fn() -> bool) {
        self.runtime.block_on(async {
            for _ in 0..600 {
                if condition() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("no se cumplió a tiempo: {what}");
        });
    }

    fn outcomes(&self) -> Vec<PlayOutcome> {
        self.store
            .history
            .lock()
            .unwrap()
            .iter()
            .map(|history| history.outcome)
            .collect()
    }
}

#[test]
fn una_peticion_suena_se_publica_y_al_terminar_queda_en_el_historial() {
    let f = Fixture::new(&settings());
    let requested = f.request("mi cancion", Some("ana")).unwrap();
    assert_eq!((requested.position, requested.starts_now), (1, true));
    f.wait("empieza a sonar", || f.player.plays() == 1);

    let playing = f.overlay.last().unwrap().unwrap();
    assert_eq!(playing.title, "Canción A");
    assert_eq!(playing.requester.as_deref(), Some("ana"));
    assert!(!playing.paused);
    assert_eq!(playing.duration_ms, 120_000);
    assert_eq!(playing.position_ms, 5_000);
    assert_eq!(
        f.player.played.lock().unwrap()[0],
        50,
        "suena con el volumen de los ajustes"
    );

    f.player.finish();
    f.wait("queda en el historial", || {
        f.outcomes() == [PlayOutcome::Finished]
    });
    f.wait("el overlay se vacía", || f.overlay.last() == Some(None));
    assert!(f.store.state.lock().unwrap().queue.is_empty());
}

#[test]
fn la_segunda_pista_espera_su_turno_y_empieza_al_terminar_la_primera() {
    let f = Fixture::new(&settings());
    f.request("mi cancion", Some("ana")).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);
    let second = f.request("otra cancion", Some("luis")).unwrap();
    assert_eq!((second.position, second.starts_now), (1, false));
    assert_eq!(f.handle.upcoming_len(), 1);

    f.player.finish();
    f.wait("suena la segunda", || f.player.plays() == 2);
    assert_eq!(
        f.handle.now_playing().unwrap().entry.track.title,
        "Canción B"
    );
}

#[test]
fn saltar_corta_la_pista_y_pasa_a_la_siguiente() {
    let f = Fixture::new(&settings());
    assert!(!f.handle.skip(), "sin nada sonando no hay qué saltar");
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);

    assert!(f.handle.skip());
    f.wait("suena la segunda", || f.player.plays() == 2);
    assert_eq!(f.outcomes(), [PlayOutcome::Skipped]);
}

#[test]
fn pausar_y_reanudar_llaman_al_reproductor_y_publican_la_pausa() {
    let f = Fixture::new(&settings());
    assert!(!f.handle.pause(), "sin nada sonando no hay qué pausar");
    f.request("mi cancion", None).unwrap();
    f.wait("suena", || f.player.plays() == 1);

    assert!(f.handle.pause());
    assert!(f.player.is_paused());
    assert!(f.overlay.last().unwrap().unwrap().paused);
    assert!(f.handle.now_playing().unwrap().paused);

    assert!(f.handle.resume());
    assert!(!f.player.is_paused());
    assert!(!f.overlay.last().unwrap().unwrap().paused);
}

#[test]
fn una_pista_que_no_se_puede_abrir_se_salta_y_avisa_a_quien_la_pidio() {
    let f = Fixture::new(&settings());
    f.source.failing_open.lock().unwrap().insert(A.to_owned());
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();

    f.wait("suena la segunda", || f.player.plays() == 1);
    f.wait("queda como fallida", || {
        f.outcomes() == [PlayOutcome::Failed]
    });
    let announced = f.announced.lock().unwrap();
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, Platform::Twitch);
    assert!(announced[0].1.starts_with("No pude reproducir «Canción A»"));
    assert!(announced[0].1.contains("sin audio"));
}

#[test]
fn el_motivo_del_ultimo_fallo_queda_hasta_que_empieza_otra_pista() {
    let f = Fixture::new(&settings());
    assert_eq!(f.handle.last_failure(), None);
    f.source.failing_open.lock().unwrap().insert(A.to_owned());
    f.request("mi cancion", None).unwrap();
    f.wait("queda como fallida", || {
        f.outcomes() == [PlayOutcome::Failed]
    });
    assert_eq!(
        f.handle.last_failure().as_deref(),
        Some("el audio de la pista no está disponible: sin audio")
    );

    f.request("otra cancion", None).unwrap();
    f.wait("suena la segunda", || f.player.plays() == 1);
    assert_eq!(f.handle.last_failure(), None, "la nueva pista lo borra");
}

#[test]
fn un_error_del_reproductor_cuenta_como_fallo_y_sigue_con_lo_que_haya() {
    let f = Fixture::new(&settings());
    f.player.fail_next.store(true, Ordering::SeqCst);
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();
    f.wait("suena la segunda", || f.player.plays() == 2);
    assert_eq!(f.outcomes(), [PlayOutcome::Failed]);
}

#[test]
fn la_siguiente_pista_se_abre_por_adelantado_y_no_se_abre_dos_veces() {
    let f = Fixture::new(&settings());
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();
    f.wait("la siguiente se abre con la actual sonando", || {
        f.source.opened.lock().unwrap().len() == 2
    });
    assert_eq!(f.player.plays(), 1, "la primera sigue sonando");

    f.player.finish();
    f.wait("suena la segunda", || f.player.plays() == 2);
    assert_eq!(
        *f.source.opened.lock().unwrap(),
        [A, B],
        "la segunda no se abrió otra vez"
    );
}

#[test]
fn los_limites_de_la_cola_se_comprueban_antes_de_buscar() {
    let mut limited = settings();
    limited.max_user_songs = 1;
    let f = Fixture::new(&limited);
    f.request("mi cancion", Some("ana")).unwrap();
    let error = f.request("otra cancion", Some("ana")).unwrap_err();
    assert!(matches!(
        error,
        MusicError::Enqueue(EnqueueError::UserLimit { max: 1 })
    ));
    assert_eq!(
        f.source.searches.load(Ordering::SeqCst),
        1,
        "la segunda petición no llegó a la red"
    );
}

#[test]
fn el_enfriamiento_no_se_gasta_si_la_busqueda_falla() {
    let mut limited = settings();
    limited.user_cooldown_seconds = 60;
    let f = Fixture::new(&limited);
    let missing = f.request("no existe", Some("ana")).unwrap_err();
    assert_eq!(missing, MusicError::Source(TrackSourceError::NotFound));
    f.request("mi cancion", Some("ana")).unwrap();
    let again = f.request("otra cancion", Some("ana")).unwrap_err();
    assert!(matches!(
        again,
        MusicError::Enqueue(EnqueueError::Cooldown { .. })
    ));
}

#[test]
fn una_pista_demasiado_larga_o_una_peticion_vacia_se_rechazan() {
    let f = Fixture::new(&settings());
    assert!(matches!(
        f.request("larga", Some("ana")).unwrap_err(),
        MusicError::Enqueue(EnqueueError::TooLong { .. })
    ));
    assert_eq!(
        f.request("   ", Some("ana")).unwrap_err(),
        MusicError::Query(QueryError::Empty)
    );
}

#[test]
fn una_busqueda_repetida_sale_de_la_cache() {
    let f = Fixture::new(&settings());
    f.request("Mi Cancion", None).unwrap();
    f.request("mi cancion", None).unwrap();
    assert_eq!(f.source.searches.load(Ordering::SeqCst), 1);
}

#[test]
fn un_enlace_se_consulta_por_su_identificador() {
    let f = Fixture::new(&settings());
    f.source.know(A, track(A, 120));
    let requested = f
        .request(&format!("https://youtu.be/{A}"), Some("ana"))
        .unwrap();
    assert_eq!(requested.track.id.as_str(), A);
    assert_eq!(f.source.searches.load(Ordering::SeqCst), 0);
}

#[test]
fn la_cola_y_el_volumen_se_guardan_y_se_recuperan_al_arrancar() {
    let first = Fixture::new(&settings());
    first.request("mi cancion", Some("ana")).unwrap();
    first.request("otra cancion", Some("luis")).unwrap();
    first.wait("suena la primera", || first.player.plays() == 1);
    assert_eq!(first.handle.set_volume(70), 70);
    assert_eq!(first.player.volume.load(Ordering::SeqCst), 70);
    let store = Arc::clone(&first.store);
    drop(first);

    let second = Fixture::with_store(&settings(), store);
    second.wait("vuelve a sonar la primera", || second.player.plays() == 1);
    assert_eq!(second.handle.volume(), 70);
    assert_eq!(second.player.played.lock().unwrap()[0], 70);
    let playing = second.handle.now_playing().unwrap();
    assert_eq!(playing.entry.track.title, "Canción A");
    assert_eq!(
        playing.entry.requester.map(|requester| requester.name),
        Some("ana".to_owned())
    );
    assert_eq!(second.handle.upcoming_len(), 1);
}

#[test]
fn sin_persistencia_no_se_guarda_ni_se_recupera_la_cola() {
    let mut volatile = settings();
    volatile.persist_queue = false;
    let first = Fixture::new(&volatile);
    first.request("mi cancion", None).unwrap();
    first.wait("suena", || first.player.plays() == 1);
    assert_eq!(*first.store.state.lock().unwrap(), MusicState::default());
}

#[test]
fn mientras_habla_la_voz_la_musica_baja_y_despues_recupera_su_volumen() {
    let mut f = Fixture::new(&settings());
    let (speaking, receiver) = watch::channel(false);
    f.service
        .duck_with(f.runtime.handle(), receiver, Duration::from_millis(40));
    f.request("mi cancion", None).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    assert_eq!(f.player.volume.load(Ordering::SeqCst), 50);

    speaking.send_replace(true);
    f.wait("la música baja al 30 %", || {
        f.player.volume.load(Ordering::SeqCst) == 15
    });
    assert_eq!(f.handle.volume(), 50, "el volumen elegido no cambia");

    // Un cambio de volumen mientras habla la voz se aplica también al 30 %.
    f.handle.set_volume(80);
    assert_eq!(f.player.volume.load(Ordering::SeqCst), 24);
    assert_eq!(f.handle.volume(), 80);

    speaking.send_replace(false);
    f.wait("la música recupera el volumen", || {
        f.player.volume.load(Ordering::SeqCst) == 80
    });
}

#[test]
fn entre_dos_frases_seguidas_la_musica_no_sube_y_baja() {
    let mut f = Fixture::new(&settings());
    let (speaking, receiver) = watch::channel(false);
    f.service
        .duck_with(f.runtime.handle(), receiver, Duration::from_millis(150));
    speaking.send_replace(true);
    f.wait("baja", || f.player.volume.load(Ordering::SeqCst) == 15);
    speaking.send_replace(false);
    std::thread::sleep(Duration::from_millis(30));
    speaking.send_replace(true);
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(
        f.player.volume.load(Ordering::SeqCst),
        15,
        "sigue baja: la voz volvió antes de la liberación"
    );
}

#[test]
fn una_pista_que_empieza_mientras_habla_la_voz_suena_baja() {
    let mut f = Fixture::new(&settings());
    let (speaking, receiver) = watch::channel(false);
    f.service
        .duck_with(f.runtime.handle(), receiver, Duration::from_millis(40));
    speaking.send_replace(true);
    f.wait("baja", || f.player.volume.load(Ordering::SeqCst) == 15);
    f.request("mi cancion", None).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    assert_eq!(f.player.played.lock().unwrap()[0], 15);
}

#[test]
fn el_volumen_se_lleva_a_cien_como_maximo() {
    let f = Fixture::new(&settings());
    assert_eq!(f.handle.set_volume(250), 100);
    assert_eq!(f.handle.volume(), 100);
}

// --- Comandos del chat ---

fn chat_event(text: &str, roles: ChatRoles) -> Event {
    Event {
        platform: Platform::Twitch,
        received_at: Timestamp::from_unix_ms(1),
        kind: EventKind::Chat(syon_domain::ChatMessage {
            id: MessageId::new("m1"),
            author: User::new("ana"),
            author_id: Some("42".into()),
            roles,
            is_self: Some(false),
            text: text.into(),
            emotes: Vec::new(),
            color: None,
        }),
    }
}

fn chat() -> ChatSettings {
    ChatSettings {
        prefix: "!".into(),
        ..ChatSettings::default()
    }
}

fn action(text: &str) -> Option<ChatMusic> {
    music_action(
        &settings(),
        &chat(),
        &chat_event(text, ChatRoles::default()),
    )
}

#[test]
fn cada_comando_de_musica_se_reconoce_con_su_nombre_y_sin_distinguir_mayusculas() {
    let request = action("!SR mi cancion").unwrap();
    assert_eq!(request.command, MusicCommand::Request("mi cancion".into()));
    assert_eq!(request.requester.name, "ana");
    assert_eq!(request.requester.author_id.as_deref(), Some("42"));
    assert_eq!(request.platform, Platform::Twitch);
    assert_eq!(action("!skip").unwrap().command, MusicCommand::Skip);
    assert_eq!(action("!song").unwrap().command, MusicCommand::Song);
    assert_eq!(action("!pause").unwrap().command, MusicCommand::Pause);
    assert_eq!(action("!resume").unwrap().command, MusicCommand::Resume);
    assert_eq!(
        action("!playlist 2").unwrap().command,
        MusicCommand::Playlist("2".into())
    );
    assert_eq!(
        action("!volume 30").unwrap().command,
        MusicCommand::Volume("30".into())
    );
}

#[test]
fn lo_que_no_es_un_comando_de_musica_no_se_atiende() {
    assert!(action("hola").is_none());
    assert!(action("!otra cosa").is_none());
    assert!(action("sr mi cancion").is_none(), "sin prefijo");

    let mut disabled = settings();
    disabled.enabled = false;
    assert!(
        music_action(
            &disabled,
            &chat(),
            &chat_event("!sr x", ChatRoles::default())
        )
        .is_none()
    );

    let mut renamed = settings();
    renamed.commands.request = "cancion".into();
    assert!(
        music_action(
            &renamed,
            &chat(),
            &chat_event("!sr x", ChatRoles::default())
        )
        .is_none()
    );
    assert!(
        music_action(
            &renamed,
            &chat(),
            &chat_event("!cancion x", ChatRoles::default())
        )
        .is_some()
    );
}

#[test]
fn el_streamer_usa_la_musica_y_el_origen_dudoso_nunca_se_atiende() {
    let mut own = chat_event("!sr x", ChatRoles::default());
    let mut own_text = chat_event("sr x", ChatRoles::default());
    let mut unknown = chat_event("!sr x", ChatRoles::default());
    let mut anonymous = chat_event("!sr x", ChatRoles::default());
    for event in [&mut own, &mut own_text] {
        if let EventKind::Chat(message) = &mut event.kind {
            message.is_self = Some(true);
        }
    }
    if let EventKind::Chat(message) = &mut unknown.kind {
        message.is_self = None;
    }
    if let EventKind::Chat(message) = &mut anonymous.kind {
        message.author_id = None;
    }
    assert!(music_action(&settings(), &chat(), &own).is_some());
    for event in [own_text, unknown, anonymous] {
        assert!(music_action(&settings(), &chat(), &event).is_none());
    }
}

#[test]
fn los_filtros_del_chat_tambien_valen_para_la_musica() {
    let mut blocked = chat();
    blocked.blocked_phrases = vec!["spam".into()];
    assert!(
        music_action(
            &settings(),
            &blocked,
            &chat_event("!sr spam total", ChatRoles::default())
        )
        .is_none()
    );
    let mut required = chat();
    required.required_phrases = vec!["pedido".into()];
    assert!(
        music_action(
            &settings(),
            &required,
            &chat_event("!sr x", ChatRoles::default())
        )
        .is_none()
    );
    let mut ignored = chat();
    ignored.ignored_users = vec![syon_app::ChatUserFilter {
        author_id: Some("42".into()),
        name: None,
    }];
    assert!(
        music_action(
            &settings(),
            &ignored,
            &chat_event("!sr x", ChatRoles::default())
        )
        .is_none()
    );
}

#[test]
fn el_nombre_del_solicitante_se_limpia_de_saltos_de_linea() {
    let mut event = chat_event("!sr x", ChatRoles::default());
    if let EventKind::Chat(message) = &mut event.kind {
        message.author = User::new("an\na\t  b");
    }
    assert_eq!(
        music_action(&settings(), &chat(), &event)
            .unwrap()
            .requester
            .name,
        "an a b"
    );
}

#[test]
fn el_mismo_comando_repetido_dentro_de_la_ventana_se_descarta() {
    let event = chat_event("!sr mi cancion", ChatRoles::default());
    let request = music_action(&settings(), &chat(), &event).unwrap();
    let mut recent = Recent::default();
    assert!(!recent.duplicate(&request, &event, 30));
    assert!(recent.duplicate(&request, &event, 30));
    let other = chat_event("!sr otra cancion", ChatRoles::default());
    assert!(
        !recent.duplicate(&request, &other, 30),
        "otro texto no es repetido"
    );
    assert!(
        !Recent::default().duplicate(&request, &event, 0),
        "ventana 0: nunca"
    );
}

// --- Respuestas ---

fn said(f: &Fixture, text: &str, roles: ChatRoles) -> Vec<String> {
    let request = music_action(&settings(), &chat(), &chat_event(text, roles)).unwrap();
    f.runtime
        .block_on(respond(&f.handle, &settings(), "!", &request))
}

fn moderator() -> ChatRoles {
    ChatRoles {
        moderator: true,
        ..ChatRoles::default()
    }
}

#[test]
fn pedir_una_pista_responde_si_suena_o_en_que_posicion_entra() {
    let f = Fixture::new(&settings());
    assert_eq!(
        said(&f, "!sr mi cancion", ChatRoles::default()),
        ["ana, suena «Canción A»."]
    );
    f.wait("suena", || f.player.plays() == 1);
    assert_eq!(
        said(&f, "!sr otra cancion", ChatRoles::default()),
        ["ana, «Canción B» entra a la cola en la posición 1."]
    );
}

#[test]
fn los_errores_de_una_peticion_se_explican_sin_datos_internos() {
    let f = Fixture::new(&settings());
    assert_eq!(
        said(&f, "!sr", ChatRoles::default()),
        ["Uso: !sr <canción o enlace de YouTube>"]
    );
    assert_eq!(
        said(&f, "!sr no existe", ChatRoles::default()),
        ["ana, no encontré esa pista."]
    );
    let long = said(&f, "!sr larga", ChatRoles::default());
    assert_eq!(long.len(), 1);
    assert!(long[0].starts_with("ana, "), "{long:?}");
}

#[test]
fn saltar_pausar_y_reanudar_son_de_moderadores_y_los_demas_no_reciben_respuesta() {
    let f = Fixture::new(&settings());
    assert_eq!(said(&f, "!skip", moderator()), ["No suena nada."]);
    f.request("mi cancion", None).unwrap();
    f.wait("suena", || f.player.plays() == 1);

    for command in ["!skip", "!pause", "!resume"] {
        assert!(
            said(&f, command, ChatRoles::default()).is_empty(),
            "{command}"
        );
    }
    assert!(!f.player.is_paused(), "un espectador no pausó nada");
    assert_eq!(said(&f, "!pause", moderator()), ["Música en pausa."]);
    assert_eq!(said(&f, "!resume", moderator()), ["Música reanudada."]);
    assert_eq!(said(&f, "!skip", moderator()), ["Pista saltada."]);
}

#[test]
fn song_dice_que_suena_quien_la_pidio_y_si_esta_en_pausa() {
    let f = Fixture::new(&settings());
    assert_eq!(said(&f, "!song", ChatRoles::default()), ["No suena nada."]);
    f.request("mi cancion", Some("luis")).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    assert_eq!(
        said(&f, "!song", ChatRoles::default()),
        ["Suena «Canción A» de Artista, pedida por luis."]
    );
    f.handle.pause();
    assert_eq!(
        said(&f, "!song", ChatRoles::default()),
        ["Suena «Canción A» de Artista, pedida por luis (en pausa)."]
    );
}

#[test]
fn el_volumen_se_consulta_por_cualquiera_y_se_cambia_solo_por_moderadores() {
    let f = Fixture::new(&settings());
    assert_eq!(said(&f, "!volume", ChatRoles::default()), ["Volumen: 50%."]);
    assert!(said(&f, "!volume 80", ChatRoles::default()).is_empty());
    assert_eq!(f.handle.volume(), 50);
    assert_eq!(said(&f, "!volume 80", moderator()), ["Volumen: 80%."]);
    assert_eq!(f.handle.volume(), 80);
    assert_eq!(
        said(&f, "!volume 300", moderator()),
        ["Uso: !volume [0-100]"]
    );
    assert_eq!(
        said(&f, "!volume mucho", moderator()),
        ["Uso: !volume [0-100]"]
    );
    assert_eq!(f.handle.volume(), 80);
}

#[test]
fn el_volumen_responde_a_regla_propia_y_al_streamer_sin_insignia() {
    let f = Fixture::new(&settings());
    let mut own = chat_event("!volumen 54", ChatRoles::default());
    if let EventKind::Chat(message) = &mut own.kind {
        message.is_self = Some(true);
    }
    let request = music_action(&settings(), &chat(), &own).unwrap();
    let replies = f
        .runtime
        .block_on(respond(&f.handle, &settings(), "!", &request));
    assert_eq!(replies, ["Volumen: 54%."]);
    assert_eq!(f.handle.volume(), 54);

    let mut custom_chat = chat();
    custom_chat.builtins.insert(
        syon_app::BuiltinCommand::Volume,
        syon_app::BuiltinRule {
            enabled: true,
            aliases: Vec::new(),
            allowed_roles: Vec::new(),
            platforms: Vec::new(),
            cooldown_seconds: 0,
        },
    );
    let viewer = chat_event("!volumen 32", ChatRoles::default());
    let request = music_action(&settings(), &custom_chat, &viewer).unwrap();
    let replies = f
        .runtime
        .block_on(respond(&f.handle, &settings(), "!", &request));
    assert_eq!(replies, ["Volumen: 32%."]);
    assert_eq!(f.handle.volume(), 32);
}

#[test]
fn playlist_lista_las_pistas_de_quien_pregunta_en_mensajes_de_ocho() {
    let f = Fixture::new(&settings());
    assert_eq!(
        said(&f, "!playlist", ChatRoles::default()),
        ["No tienes pistas en la cola."]
    );
    f.request("mi cancion", Some("luis")).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);
    for _ in 0..10 {
        f.request("otra cancion", Some("ana")).unwrap();
    }
    let replies = said(&f, "!playlist", ChatRoles::default());
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert!(replies[0].starts_with("Tus pistas en la cola: 1: «Canción B» · 2:"));
    assert!(replies[1].contains("9: «Canción B» · 10: «Canción B»"));
}

#[test]
fn playlist_con_un_numero_dice_que_hay_en_esa_posicion() {
    let f = Fixture::new(&settings());
    f.request("mi cancion", Some("luis")).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    f.request("otra cancion", Some("ana")).unwrap();
    assert_eq!(
        said(&f, "!playlist 1", ChatRoles::default()),
        ["Posición 1: «Canción B», pedida por ana."]
    );
    assert_eq!(
        said(&f, "!playlist 9", ChatRoles::default()),
        ["No hay nada en la posición 9."]
    );
}

#[test]
fn los_titulos_se_acotan_y_no_llevan_saltos_de_linea_en_las_respuestas() {
    let long = format!("a\nb {}", "x".repeat(200));
    let text = shorten(&long);
    assert!(!text.contains('\n'));
    assert_eq!(text.chars().count(), MAX_REPLY_TEXT_CHARS);
    assert!(text.starts_with("a b xxx"));
}

// --- Playlists ---

fn add(f: &Fixture, name: &str, query: &str) -> Result<Track, PlaylistError> {
    f.runtime.block_on(f.handle.add_to_playlist(name, query))
}

#[test]
fn una_playlist_se_crea_se_llena_se_lista_y_se_vacia_por_posicion() {
    let f = Fixture::new(&settings());
    assert_eq!(f.handle.playlists().unwrap(), []);
    f.handle.create_playlist("  Mis Favoritas ").unwrap();
    assert_eq!(
        f.handle.create_playlist("mis favoritas").unwrap_err(),
        PlaylistError::AlreadyExists,
        "sin distinguir mayúsculas"
    );
    assert_eq!(
        add(&f, "MIS FAVORITAS", "mi cancion").unwrap().title,
        "Canción A"
    );
    add(&f, "mis favoritas", "otra cancion").unwrap();
    assert_eq!(
        f.handle.playlists().unwrap(),
        [PlaylistSummary {
            name: "Mis Favoritas".into(),
            tracks: 2
        }]
    );
    let titles: Vec<String> = f
        .handle
        .playlist_tracks("mis favoritas")
        .unwrap()
        .into_iter()
        .map(|track| track.title)
        .collect();
    assert_eq!(titles, ["Canción A", "Canción B"]);

    assert_eq!(
        f.handle
            .remove_from_playlist("mis favoritas", 1)
            .unwrap()
            .title,
        "Canción A"
    );
    assert_eq!(
        f.handle
            .remove_from_playlist("mis favoritas", 5)
            .unwrap_err(),
        PlaylistError::NoSuchPosition
    );
    assert_eq!(
        f.handle
            .remove_from_playlist("mis favoritas", 0)
            .unwrap_err(),
        PlaylistError::NoSuchPosition
    );
    assert_eq!(f.handle.playlist_tracks("mis favoritas").unwrap().len(), 1);
}

#[test]
fn las_playlists_rechazan_nombres_malos_y_las_que_no_existen() {
    let f = Fixture::new(&settings());
    assert!(matches!(
        f.handle.create_playlist("   ").unwrap_err(),
        PlaylistError::Name(_)
    ));
    assert_eq!(
        f.handle.playlist_tracks("nada").unwrap_err(),
        PlaylistError::NotFound
    );
    assert_eq!(
        add(&f, "nada", "mi cancion").unwrap_err(),
        PlaylistError::NotFound
    );
    assert_eq!(
        f.handle.play_playlist("nada", false).unwrap_err(),
        PlaylistError::NotFound
    );
}

#[test]
fn una_pista_que_no_se_encuentra_no_se_anade_a_la_playlist() {
    let f = Fixture::new(&settings());
    f.handle.create_playlist("lista").unwrap();
    assert_eq!(
        add(&f, "lista", "no existe").unwrap_err(),
        PlaylistError::Source(TrackSourceError::NotFound)
    );
    assert_eq!(
        add(&f, "lista", "  ").unwrap_err(),
        PlaylistError::Query(QueryError::Empty)
    );
    assert!(f.handle.playlist_tracks("lista").unwrap().is_empty());
}

#[test]
fn reproducir_una_playlist_la_encola_detras_como_pistas_del_streamer() {
    let f = Fixture::new(&settings());
    f.handle.create_playlist("lista").unwrap();
    add(&f, "lista", "mi cancion").unwrap();
    add(&f, "lista", "otra cancion").unwrap();
    f.request("tercera", Some("ana")).unwrap();
    f.wait("suena la tercera", || f.player.plays() == 1);

    let played = f.handle.play_playlist("lista", false).unwrap();
    assert_eq!(
        played,
        PlaylistPlay {
            queued: 2,
            skipped: 0
        }
    );
    assert_eq!(f.handle.upcoming_len(), 2);
    assert!(f.handle.entry_at(1).unwrap().requester.is_none());

    f.player.finish();
    f.wait("suena la primera de la playlist", || f.player.plays() == 2);
    assert_eq!(
        f.handle.now_playing().unwrap().entry.track.title,
        "Canción A"
    );
}

#[test]
fn reproducir_una_playlist_por_delante_suena_antes_que_lo_que_espera() {
    let f = Fixture::new(&settings());
    f.handle.create_playlist("lista").unwrap();
    add(&f, "lista", "mi cancion").unwrap();
    f.request("tercera", Some("ana")).unwrap();
    f.wait("suena la tercera", || f.player.plays() == 1);
    f.request("otra cancion", Some("ana")).unwrap();

    f.handle.play_playlist("lista", true).unwrap();
    assert_eq!(f.handle.entry_at(1).unwrap().track.title, "Canción A");
    assert_eq!(f.handle.entry_at(2).unwrap().track.title, "Canción B");
}

#[test]
fn reproducir_una_playlist_respeta_el_tamano_de_la_cola_y_salta_lo_que_no_cabe() {
    let mut small = settings();
    small.max_queue_size = 2;
    let f = Fixture::new(&small);
    f.handle.create_playlist("lista").unwrap();
    add(&f, "lista", "mi cancion").unwrap();
    add(&f, "lista", "otra cancion").unwrap();
    add(&f, "lista", "tercera").unwrap();
    f.request("mi cancion", None).unwrap();
    f.wait("suena", || f.player.plays() == 1);

    let played = f.handle.play_playlist("lista", false).unwrap();
    assert_eq!(
        played,
        PlaylistPlay {
            queued: 2,
            skipped: 1
        }
    );
    assert_eq!(f.handle.upcoming_len(), 2);
}

#[test]
fn las_playlists_sobreviven_a_un_reinicio_del_servicio() {
    let first = Fixture::new(&settings());
    first.handle.create_playlist("lista").unwrap();
    add(&first, "lista", "mi cancion").unwrap();
    let store = Arc::clone(&first.store);
    drop(first);

    let second = Fixture::with_store(&settings(), store);
    assert_eq!(second.handle.playlist_tracks("lista").unwrap().len(), 1);
}

#[test]
fn anterior_vuelve_a_la_pista_que_sono_antes_y_la_que_se_deja_no_entra_al_historial() {
    let f = Fixture::new(&settings());
    assert!(!f.handle.previous(), "sin historial no hay a dónde volver");
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);
    f.player.finish();
    f.wait("suena la segunda", || f.player.plays() == 2);

    assert!(f.handle.previous());
    f.wait("vuelve a sonar la primera", || f.player.plays() == 3);
    assert_eq!(
        f.handle.now_playing().unwrap().entry.track.title,
        "Canción A"
    );
    assert_eq!(
        f.outcomes(),
        [PlayOutcome::Finished],
        "la segunda se dejó con «anterior» y no consta como saltada"
    );
}

#[test]
fn anterior_con_la_cola_parada_pone_la_ultima_que_sono() {
    let f = Fixture::new(&settings());
    f.request("mi cancion", Some("ana")).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    f.player.finish();
    f.wait("queda en el historial", || {
        f.outcomes() == [PlayOutcome::Finished]
    });
    f.wait("no suena nada", || f.handle.now_playing().is_none());

    assert!(f.handle.previous());
    f.wait("vuelve a sonar", || f.player.plays() == 2);
    assert_eq!(
        f.handle.now_playing().unwrap().entry.track.title,
        "Canción A"
    );
}

#[test]
fn repetir_una_hace_sonar_otra_vez_la_pista_hasta_que_se_apaga() {
    let f = Fixture::new(&settings());
    f.handle.set_repeat(RepeatMode::One);
    assert_eq!(f.handle.repeat(), RepeatMode::One);
    f.request("mi cancion", Some("ana")).unwrap();
    f.wait("suena", || f.player.plays() == 1);
    f.player.finish();
    f.wait("suena otra vez", || f.player.plays() == 2);
    assert_eq!(
        f.handle.now_playing().unwrap().entry.track.title,
        "Canción A"
    );

    f.handle.set_repeat(RepeatMode::Off);
    f.player.finish();
    f.wait("queda en el historial las dos veces", || {
        f.outcomes() == [PlayOutcome::Finished, PlayOutcome::Finished]
    });
    f.wait("ya no suena nada", || f.handle.now_playing().is_none());
    assert_eq!(f.player.plays(), 2);
}

#[test]
fn repetir_la_cola_manda_la_pista_terminada_al_final() {
    let f = Fixture::new(&settings());
    f.handle.set_repeat(RepeatMode::All);
    f.request("mi cancion", Some("ana")).unwrap();
    f.request("otra cancion", Some("luis")).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);
    f.player.finish();
    f.wait("suena la segunda", || f.player.plays() == 2);
    assert_eq!(f.handle.upcoming_len(), 1, "la primera espera al final");
    assert_eq!(f.handle.entry_at(1).unwrap().track.title, "Canción A");
}

#[test]
fn el_aleatorio_se_recuerda_y_no_pierde_pistas() {
    let f = Fixture::new(&settings());
    assert!(!f.handle.shuffle());
    assert_eq!(f.handle.repeat(), RepeatMode::Off);
    f.request("mi cancion", None).unwrap();
    f.request("otra cancion", None).unwrap();
    f.request("tercera", None).unwrap();
    f.wait("suena la primera", || f.player.plays() == 1);

    f.handle.set_shuffle(true);
    assert!(f.handle.shuffle());
    assert_eq!(f.handle.upcoming_len(), 2);
    f.handle.set_shuffle(false);
    assert!(!f.handle.shuffle());
    assert_eq!(f.handle.upcoming_len(), 2);
}
