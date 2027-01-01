use crate::{
    AppCredentials, AppPaths, BlockingMusic, CatalogStart, CatalogStartError, ChatHandle, EventBus,
    LoggingConfig, LoggingError, LoginError, LoginOutcome, MusicHandle, PlatformCredentials,
    PlatformStart, PlatformStartError, PlatformStartWarning, TtsHandle,
    avatars::AvatarService,
    chat::SenderRegistry,
    commands::ChatAutomation,
    connectors::ConnectorRegistry,
    crypto::install_crypto_provider,
    gif::{ChatGif, GifService},
    images::ImageService,
    init_logging,
    kick_session::KickSession,
    layout::{migrate_data, migrate_logs},
    music::MusicService,
    obs::ObsService,
    overlay::{OverlayAlerts, OverlayRuntime},
    platforms::{apply_kick_identity, kick_channel},
    reports::Reports,
    reward_catalog::RewardCatalogs,
    rewards::{LogOverlay, RewardObserver, RewardService, load_book},
    settings_loading::{read_settings, recover, recover_sections},
    thumbnails,
    timers::{SharedTimers, TimerStatus, lock as lock_timers},
    tts::VoiceChoices,
    tts::{TtsService, is_model_installed},
    updates::Updates,
    voices::Voices,
    webhooks::{WebhookService, WebhookStats, WebhookTestReport, load_endpoints, send_test},
    widgets::{WidgetChannels, WidgetLive},
};
use std::{
    error::Error,
    fmt, io,
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};
use syon_app::{
    AlertOverlay, AvatarKey, BuiltinCommand, BuiltinRule, CatalogError, ChatCommand, ChatSender,
    ChatSettings, ChatTimer, ConnectionStatus, EmoteImage, GifConfig, ImageError, MinimumChatRole,
    NewReward, ObsSettings, ObsStatus, OutputSelection, OverlayEvent, OverlayPublisher,
    PlatformConnector, PlatformReward, ReportSink, Resolution, RewardCatalog, RewardStore,
    Settings, SettingsStore as _, SystemVoice, TtsEngineKind, TtsError, TtsSettings, VideoId,
    WebhookEndpoint, WebhookEndpointStore, WebhookStoreError,
};
use syon_domain::Platform;
use syon_platform_kick as kick;
use syon_platform_twitch as twitch;
use syon_platform_youtube::YouTubeConnector;
use syon_report_http::HttpReportSink;
use syon_storage_credentials::{TomlCredentialStore, TomlWebhookStore};
use syon_storage_sqlite::SqliteRewardStore;
use syon_storage_toml::TomlSettingsStore;
use syon_tts_rodio::VoiceVolume;
use syon_tts_supertonic::VoiceLibrary;
use syon_webhook_reqwest::ReqwestWebhookSender;
use tokio::{
    runtime::{Builder, Handle, Runtime},
    sync::{broadcast, watch},
    time::MissedTickBehavior,
};

/// Hilos del runtime: la red de dos plataformas no necesita más y SYON es una aplicación de escritorio.
const WORKER_THREADS: usize = 2;

/// SYON en marcha, sin interfaz: rutas, ajustes del usuario, bus de eventos, runtime asíncrono y
/// conectores de plataforma, con el registro de diagnóstico ya instalado. Es lo que un binario crea
/// al arrancar (ADR-0010 y ADR-0011).
pub struct Engine {
    paths: AppPaths,
    pub(crate) settings: Settings,
    bus: EventBus,
    connectors: ConnectorRegistry,
    chat: SenderRegistry,
    /// Presente mientras el conector de Kick esté registrado.
    pub(crate) kick_session: Option<KickSession>,
    chat_settings: watch::Sender<ChatSettings>,
    /// Ajustes de widgets que se aplican en vivo al guardar `[overlay]`.
    pub(crate) widget_settings: watch::Sender<WidgetLive>,
    tts_settings: watch::Sender<TtsSettings>,
    reward_catalogs: RewardCatalogs,
    chat_worker: Option<tokio::task::JoinHandle<()>>,
    /// Cuentas de los temporizadores de chat; las mueve el trabajador de chat y la pantalla las consulta.
    timers: SharedTimers,
    tts: Option<TtsService>,
    /// Voz que solo sirve para las pruebas cuando `[tts] enabled` está apagado: no lee el chat.
    preview_tts: Option<TtsService>,
    voice_library: VoiceLibrary,
    voice_choices: VoiceChoices,
    voice_volume: VoiceVolume,
    voice_output: OutputSelection,
    music_output: OutputSelection,
    /// El motor con el que se crearon los servicios de voz.
    tts_engine: TtsEngineKind,
    rewards: RewardService,
    music: Option<MusicService>,
    overlay: Option<OverlayRuntime>,
    obs: ObsService,
    webhooks: Option<WebhookService>,
    images: ImageService,
    gifs: Option<GifService>,
    /// A dónde se envían los reportes; `None` hasta que el binario entrega la clave con [`Engine::start_reports`].
    report_sink: Option<Arc<dyn ReportSink>>,
    avatars: AvatarService,
    /// La sesión de Twitch, para saber de quién es.
    pub(crate) twitch_tokens: Mutex<Option<Arc<twitch::TokenManager>>>,
    // Último campo: se destruye después de detener los conectores en `Drop`.
    pub(crate) runtime: Runtime,
}

/// Cada cuánto despierta el trabajador de chat para ver si algún temporizador debe enviar.
const TIMER_TICK: Duration = Duration::from_secs(5);

/// Arranca el trabajador de automatización de chat leyendo los ajustes vivos por `watch`. Además de las
/// respuestas a los comandos, cuenta las líneas del chat y envía los temporizadores que les toca.
fn spawn_chat_worker(
    runtime: &Runtime,
    bus: &EventBus,
    chat: &SenderRegistry,
    settings: watch::Receiver<ChatSettings>,
    timers: SharedTimers,
) -> tokio::task::JoinHandle<()> {
    let mut receiver = bus.subscribe("chat_automation", 256);
    let handle = ChatHandle::new(chat.clone(), runtime.handle().clone());
    runtime.spawn(async move {
        let mut automation = ChatAutomation::default();
        let mut tick = tokio::time::interval(TIMER_TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                event = receiver.recv() => {
                    let Some(event) = event else {
                        break;
                    };
                    let now = Instant::now();
                    let response = {
                        let current = settings.borrow();
                        count_chat_line(&mut automation, &current, &timers, &event, now);
                        if current.commands.is_empty() {
                            continue;
                        }
                        automation.process(&current, &event, now)
                    };
                    let Some(response) = response else {
                        continue;
                    };
                    for platform in &response.platforms {
                        automation.register_send(*platform, &response.text, Instant::now());
                    }
                    // Decisión del autor (P3, 2026-12-02): el consumidor espera cada envío antes de
                    // leer el siguiente evento. Los envíos a varias plataformas van en paralelo, pero
                    // mientras uno está en vuelo (hasta su plazo de red) no se lee la cola; si se llena,
                    // el bus descarta el evento nuevo y lo cuenta (ADR-0007). Véase el diseño 005, sección 5.
                    for result in handle.send_async(&response.platforms, &response.text).await {
                        let id = result
                            .outcome
                            .as_ref()
                            .ok()
                            .and_then(|message| message.id.as_ref());
                        automation.complete_send(
                            result.platform,
                            &response.text,
                            id,
                            result.outcome.is_ok(),
                        );
                        if result.outcome.is_err() {
                            automation.release_send_slot(result.platform, now);
                            log::warn!(
                                "engine: no se pudo enviar una respuesta automatizada a {:?}",
                                result.platform
                            );
                        }
                    }
                }
                _ = tick.tick() => {
                    let current = settings.borrow().clone();
                    send_due_timers(&handle, &mut automation, &current, &timers).await;
                }
            }
        }
    })
}

/// Anota una línea de chat de una persona en los temporizadores que envían en su plataforma. No cuenta lo
/// que SYON mismo mandó (sus respuestas y los temporizadores), que vuelve al chat como eco.
fn count_chat_line(
    automation: &mut ChatAutomation,
    chat: &ChatSettings,
    timers: &SharedTimers,
    event: &syon_domain::Event,
    now: Instant,
) {
    let syon_domain::EventKind::Chat(message) = &event.kind else {
        return;
    };
    if chat.timers.is_empty()
        || message.is_self == Some(true)
        || automation.is_own_echo(event.platform, message, now)
    {
        return;
    }
    lock_timers(timers).count_line(&chat.timers, event.platform);
}

/// Envía los temporizadores a los que les toca, uno tras otro. Cada plataforma respeta la espera mínima
/// entre mensajes propios (`chat.platform_interval_seconds`) que comparte con las respuestas de los
/// comandos: si no toca todavía, el temporizador sigue pendiente y se vuelve a probar en el siguiente
/// ciclo. Una plataforma sin conexión se salta; si el mensaje no sale por ninguna, espera para reintentar.
async fn send_due_timers(
    handle: &ChatHandle,
    automation: &mut ChatAutomation,
    chat: &ChatSettings,
    timers: &SharedTimers,
) {
    if chat.timers.is_empty() {
        lock_timers(timers).sync(&[], Instant::now());
        return;
    }
    let due = {
        let now = Instant::now();
        let mut board = lock_timers(timers);
        board.sync(&chat.timers, now);
        board.due(&chat.timers, now)
    };
    for timer in due {
        let decided_at = Instant::now();
        let platforms: Vec<Platform> = timer
            .platforms
            .iter()
            .copied()
            .filter(|platform| {
                automation.take_send_slot(*platform, chat.platform_interval_seconds, decided_at)
            })
            .collect();
        if platforms.is_empty() {
            continue;
        }
        for platform in &platforms {
            automation.register_send(*platform, &timer.text, decided_at);
        }
        let mut sent = false;
        for result in handle.send_async(&platforms, &timer.text).await {
            let id = result
                .outcome
                .as_ref()
                .ok()
                .and_then(|message| message.id.as_ref());
            automation.complete_send(result.platform, &timer.text, id, result.outcome.is_ok());
            match &result.outcome {
                Ok(_) => sent = true,
                Err(error) => {
                    automation.release_send_slot(result.platform, decided_at);
                    if matches!(
                        error,
                        syon_app::SendError::NotRunning | syon_app::SendError::NotLoggedIn
                    ) {
                        log::debug!(
                            "temporizadores: «{}» no salió a {:?}: {error}",
                            timer.name,
                            result.platform
                        );
                    } else {
                        log::warn!(
                            "temporizadores: «{}» no salió a {:?}: {error}",
                            timer.name,
                            result.platform
                        );
                    }
                }
            }
        }
        let mut board = lock_timers(timers);
        if sent {
            log::info!("temporizadores: «{}» enviado", timer.name);
            board.mark_sent(&timer.name, Instant::now());
        } else {
            board.mark_failed(&timer.name, Instant::now());
        }
    }
}

/// Crea la música con los adaptadores reales y la suscribe al chat.
#[expect(
    clippy::too_many_arguments,
    reason = "son las piezas del engine que la música necesita"
)]
fn spawn_music(
    runtime: &Handle,
    settings: &Settings,
    paths: &AppPaths,
    bus: &EventBus,
    overlay: Option<Arc<dyn OverlayPublisher>>,
    chat: &SenderRegistry,
    rules: watch::Receiver<ChatSettings>,
    output: &OutputSelection,
) -> MusicService {
    let sender = ChatHandle::new(chat.clone(), runtime.clone());
    let mut service =
        MusicService::with_adapters(runtime, &settings.music, paths, overlay, &sender, output);
    service.read_chat(runtime, bus, &settings.music, rules, sender);
    service
}

impl Engine {
    /// Arranca el engine, en este orden:
    ///
    /// 1. Lee `settings.toml` con [`TomlSettingsStore`], sin tocar el disco. Un problema con los
    ///    ajustes no impide arrancar: un valor inválido descarta solo su sección, que usa sus
    ///    valores por defecto, y un archivo ilegible entero se sustituye por los valores por defecto.
    /// 2. Instala el registro con el nivel de los ajustes y la variable `SYON_LOG`
    ///    ([`init_logging`]), con `app_version` en la marca de arranque, y crea el runtime
    ///    asíncrono (ADR-0011). Si falla alguno, `start` termina sin haber cambiado nada en el
    ///    disco por culpa de los ajustes.
    /// 3. Atiende el problema del paso 1: un archivo ilegible entero se aparta como
    ///    `settings.toml.invalid` (nunca se guardan valores por defecto encima); si solo hubo
    ///    secciones inválidas, el archivo se queda donde está y se copia como `settings.toml.invalid`.
    ///    En los dos casos se avisa en el registro. Es lo último que puede fallar, y después crea el
    ///    [`EventBus`].
    /// 4. Arranca el [`RewardService`] con las asociaciones de `syon.sqlite3` (diseño 008) y un
    ///    [`LogOverlay`], que solo registra la alerta cuando no hay servidor de overlays (paso 5). Esto no puede
    ///    hacer fallar `start`: sin archivo no se crea nada, y uno ilegible se avisa en el registro y se
    ///    arranca sin asociaciones, sin tocarlo. Las asociaciones se leen una vez, al arrancar: nadie llama a [`Engine::reload_rewards`] por ahora
    ///    (decisión del autor, P39), así que un cambio de `syon.sqlite3` lo aplica el siguiente arranque.
    /// 5. Arranca el servidor de overlays si `[overlay] enabled` es verdadero (diseño 009): lee o crea el
    ///    token, abre `127.0.0.1:<puerto>` antes de seguir y arranca el consumidor del chat y el de los
    ///    widgets (comandos, chatters del día, combo y explosión de emotes, encuesta y mensaje fijado, con su
    ///    estado duradero en `syon.sqlite3`). Un puerto
    ///    ocupado o un token ilegible se avisan en el registro y el engine sigue sin overlay, con las
    ///    plataformas funcionando. Si hay servidor, las alertas de recompensas van a él en vez de al
    ///    [`LogOverlay`] (el servicio de recompensas se arranca con el overlay ya decidido). Al soltar el
    ///    engine se detienen el servidor y sus conexiones.
    ///
    /// 6. Arranca los webhooks salientes con los destinos de `webhooks.toml` (diseño 014): un consumidor del bus
    ///    llamado `webhooks` y una tarea por destino activo. Sin archivo no hay destinos y uno ilegible se
    ///    avisa y se arranca sin ellos, sin tocarlo. Al soltar el engine se deja de aceptar trabajo y se
    ///    espera hasta 1,5 s a lo que está en vuelo.
    ///
    /// Solo puede llamarse una vez por proceso, porque el registro es global.
    pub fn start(paths: AppPaths, app_version: &str) -> Result<Self, StartError> {
        let settings_file = paths.settings_file();
        let loaded = read_settings(&TomlSettingsStore::new(&settings_file));
        let logging = LoggingConfig::from_env(&loaded.settings.logging, app_version);
        let mut notes = migrate_logs(&paths);
        init_logging(&paths, &logging).map_err(StartError::Logging)?;
        install_crypto_provider();
        notes.extend(migrate_data(&paths));
        for note in notes {
            note.log();
        }
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKER_THREADS)
            .thread_name("syon-worker")
            .enable_all()
            .build()
            .map_err(StartError::Runtime)?;
        if let Some(problem) = &loaded.problem {
            log::warn!("engine: {}", recover(problem, &settings_file));
        }
        for notice in &loaded.notices {
            log::warn!("engine: {notice}");
        }
        if !loaded.warnings.is_empty() {
            log::warn!(
                "engine: {}",
                recover_sections(&loaded.warnings, &settings_file)
            );
        }
        log::info!("engine: listo; ajustes en {}", settings_file.display());
        let bus = EventBus::new();
        let chat = SenderRegistry::default();
        let (chat_settings, _) = watch::channel(loaded.settings.chat.clone());
        let (tts_settings, _) = watch::channel(loaded.settings.tts.clone());
        let (widget_settings, _) = watch::channel::<WidgetLive>((
            loaded.settings.overlay.widgets.clone(),
            loaded.settings.overlay.emote_explosion.clone(),
        ));
        let timers = SharedTimers::default();
        let chat_worker = (!loaded.settings.chat.commands.is_empty()
            || !loaded.settings.chat.timers.is_empty())
        .then(|| {
            spawn_chat_worker(
                &runtime,
                &bus,
                &chat,
                chat_settings.subscribe(),
                SharedTimers::clone(&timers),
            )
        });
        let voice_choices = VoiceChoices::new(&loaded.settings.tts);
        let voice_volume = VoiceVolume::new(&loaded.settings.tts.audio);
        let voice_output = OutputSelection::new(&loaded.settings.tts.audio.output_device);
        let music_output = OutputSelection::new(&loaded.settings.music.output_device);
        let tts_engine = loaded.settings.tts.engine;
        let voice_library = VoiceLibrary::new(
            paths.cache_dir().join("tts").join("voices"),
            loaded.settings.tts.supertonic.voice,
        );
        let tts = loaded.settings.tts.enabled.then(|| {
            log::info!("engine: voz activada");
            let mut service = TtsService::with_adapters(
                runtime.handle(),
                &loaded.settings.tts,
                paths.cache_dir(),
                &voice_library,
                &voice_choices,
                &voice_volume,
                &voice_output,
            );
            // Siempre suscrita: la lectura se enciende y se apaga en caliente desde la interfaz.
            service.read_chat(
                runtime.handle(),
                &bus,
                tts_settings.subscribe(),
                chat_settings.subscribe(),
                chat.clone(),
            );
            service
        });
        let avatars = AvatarService::start(paths.cache_dir(), runtime.handle());
        let overlay = OverlayRuntime::start(
            runtime.handle(),
            &bus,
            &paths,
            &loaded.settings,
            ChatHandle::new(chat.clone(), runtime.handle().clone()),
            WidgetChannels {
                rules: chat_settings.subscribe(),
                live: widget_settings.subscribe(),
            },
            avatars.clone(),
        );
        let obs = ObsService::start(
            &paths,
            runtime.handle(),
            overlay.as_ref().map(|running| running.local_addr().port()),
        );
        // Con servidor, las alertas van a las pantallas; sin él (desactivado o con el puerto ocupado)
        // solo se registran.
        let alerts: Arc<dyn AlertOverlay> = match &overlay {
            Some(running) => Arc::new(OverlayAlerts(running.publisher())),
            None => Arc::new(LogOverlay),
        };
        let rewards = RewardService::start(
            runtime.handle(),
            &bus,
            load_book(&SqliteRewardStore::new(paths.database_file())),
            alerts,
        );
        let webhooks = start_webhooks(runtime.handle(), &bus, &paths);
        let music = loaded.settings.music.enabled.then(|| {
            log::info!("engine: música activada");
            spawn_music(
                runtime.handle(),
                &loaded.settings,
                &paths,
                &bus,
                overlay.as_ref().map(OverlayRuntime::publisher),
                &chat,
                chat_settings.subscribe(),
                &music_output,
            )
        });
        let images = ImageService::start(paths.cache_dir());
        let mut engine = Self {
            paths,
            settings: loaded.settings,
            bus,
            connectors: ConnectorRegistry::default(),
            chat,
            kick_session: None,
            chat_settings,
            widget_settings,
            tts_settings,
            reward_catalogs: RewardCatalogs::default(),
            chat_worker,
            timers,
            tts,
            preview_tts: None,
            voice_library,
            voice_choices,
            voice_volume,
            voice_output,
            music_output,
            tts_engine,
            rewards,
            music,
            overlay,
            obs,
            webhooks,
            images,
            gifs: None,
            report_sink: None,
            avatars,
            twitch_tokens: Mutex::new(None),
            runtime,
        };
        engine.link_ducking();
        Ok(engine)
    }

    /// Si la voz y la música están en marcha, la música baja su volumen mientras habla la voz.
    fn link_ducking(&mut self) {
        if let (Some(tts), Some(music)) = (&self.tts, &mut self.music) {
            music.duck_with_voice(self.runtime.handle(), tts.speaking());
        }
    }

    /// Manejador de la música, si `[music] enabled` es verdadero: quien lo tenga puede pedir pistas,
    /// saltarlas, pausarlas y cambiar el volumen igual que los espectadores desde el chat.
    pub fn music(&self) -> Option<MusicHandle> {
        self.music.as_ref().map(MusicService::handle)
    }

    /// Como [`Engine::music`], pero con las operaciones que consultan YouTube esperando la respuesta, para la interfaz y
    /// otros hilos que no corren en el runtime asíncrono.
    pub fn music_blocking(&self) -> Option<BlockingMusic> {
        self.music()
            .map(|music| BlockingMusic::new(music, self.runtime_handle()))
    }

    /// Entrada al runtime asíncrono. Los adaptadores lanzan en él sus tareas; no crean runtimes
    /// propios (ADR-0011).
    pub fn runtime_handle(&self) -> Handle {
        self.runtime.handle().clone()
    }

    /// Registra un conector ya arrancado para vigilar su estado y detenerlo al cerrar el engine.
    pub fn add_connector(&mut self, connector: Box<dyn PlatformConnector>) {
        self.connectors.add(connector);
    }

    /// Registra un emisor de chat ya preparado.
    pub fn add_chat_sender(&mut self, sender: Arc<dyn ChatSender>) {
        self.chat.add_sender(sender);
    }

    /// Registra el catálogo de recompensas de puntos de una plataforma, sustituyendo el anterior.
    pub fn add_reward_catalog(&mut self, catalog: Arc<dyn RewardCatalog>) {
        self.reward_catalogs.add(catalog);
    }

    /// Pide a `platform` las recompensas de puntos que ya tiene el canal y entrega el resultado a `done`,
    /// desde el runtime del engine y sin bloquear a quien llama. Si la plataforma no está activa o no tiene
    /// sesión iniciada, `done` recibe [`CatalogError::NotAvailable`] enseguida.
    pub fn list_platform_rewards(
        &self,
        platform: Platform,
        done: impl FnOnce(Result<Vec<PlatformReward>, CatalogError>) + Send + 'static,
    ) {
        self.reward_catalogs
            .list(self.runtime.handle(), platform, done);
    }

    /// Crea una recompensa en `platform` y entrega a `done` la lista actualizada o el motivo del fallo.
    pub fn save_platform_reward(
        &self,
        platform: Platform,
        id: Option<String>,
        reward: NewReward,
        done: impl FnOnce(Result<Vec<PlatformReward>, String>) + Send + 'static,
    ) {
        self.reward_catalogs
            .save(self.runtime.handle(), platform, id, reward, done);
    }

    /// Pide el avatar de un usuario del chat y entrega el resultado a `done`, desde el runtime del engine y sin bloquear
    /// a quien llama. Lo lee de `~/.SYON/cache/avatars.sqlite3` y, si falta o está viejo, lo pide a la plataforma. Un
    /// usuario sin avatar o un fallo dejan `done` con lo que hubiera guardado (puede ser nada).
    pub fn fetch_avatar(&self, key: AvatarKey, done: impl FnOnce(Resolution) + Send + 'static) {
        self.avatars.resolve(self.runtime.handle(), key, done);
    }

    /// Pide la imagen de un emote del chat y entrega la ruta del archivo (o el error) a `done`, desde el runtime del
    /// engine y sin bloquear a quien llama. La baja del CDN de su plataforma si aún no está en `~/.SYON/cache/emotes`.
    pub fn fetch_emote_image(
        &self,
        emote: EmoteImage,
        done: impl FnOnce(Result<PathBuf, ImageError>) + Send + 'static,
    ) {
        self.images.fetch(self.runtime.handle(), emote, done);
    }

    /// Activa `!gif` con `config`. Hay que llamarlo antes de [`Engine::subscribe_gifs`].
    pub fn start_gifs(&mut self, config: GifConfig) {
        self.gifs = GifService::start(
            self.runtime.handle(),
            &self.bus,
            self.paths.cache_dir(),
            config,
            self.chat_settings.subscribe(),
        );
        // Cada GIF listo va también a las pantallas del overlay.
        let (Some(publisher), Some(mut gifs)) = (self.overlay_publisher(), self.subscribe_gifs())
        else {
            return;
        };
        self.runtime.handle().spawn(async move {
            loop {
                match gifs.recv().await {
                    Ok(gif) => {
                        let event = OverlayEvent::ChatGif {
                            message_id: gif.message_id.as_str().to_owned(),
                            path: gif.path,
                        };
                        if let Err(error) = publisher.publish(event) {
                            log::debug!("overlay: no se pudo publicar un GIF: {error}");
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    /// Rol mínimo de `!gif`; `None` si el comando no está activo.
    pub fn gif_minimum_role(&self) -> Option<MinimumChatRole> {
        self.gifs.as_ref().map(GifService::minimum_role)
    }

    /// Saca la miniatura del vídeo `media` y entrega su ruta (o el motivo del fallo) a `done`, desde
    /// un hilo del runtime. Se guarda en `~/.SYON/cache/thumbnails`.
    pub fn fetch_video_thumbnail(
        &self,
        media: PathBuf,
        done: impl FnOnce(Result<PathBuf, String>) + Send + 'static,
    ) {
        let cache = self.paths.cache_dir().join("thumbnails");
        self.runtime
            .handle()
            .spawn_blocking(move || done(thumbnails::video_thumbnail(&cache, &media)));
    }

    /// Los GIF que pide el chat con `!gif`; `None` si no hay clave de GIPHY.
    pub fn subscribe_gifs(&self) -> Option<broadcast::Receiver<ChatGif>> {
        self.gifs.as_ref().map(GifService::subscribe)
    }

    /// Pide la carátula de una pista de la música y entrega la ruta del archivo (o el error) a `done`, desde el runtime
    /// del engine y sin bloquear a quien llama. La baja de `url` (solo se aceptan los CDN de YouTube) si aún no está en
    /// `~/.SYON/cache/covers`.
    pub fn fetch_cover_image(
        &self,
        id: VideoId,
        url: String,
        done: impl FnOnce(Result<PathBuf, ImageError>) + Send + 'static,
    ) {
        self.images
            .fetch_cover(self.runtime.handle(), id, url, done);
    }

    /// Plataformas con envío de chat disponible en este momento.
    pub fn chat_platforms(&self) -> Vec<Platform> {
        self.chat.platforms()
    }

    /// Manejador de la voz, si `[tts] enabled` es verdadero. Encola sin esperar: la síntesis y el
    /// sonido ocurren en otra tarea del runtime del engine.
    pub fn tts(&self) -> Option<TtsHandle> {
        self.tts.as_ref().map(TtsService::handle)
    }

    /// Activa el envío de reportes al servidor de SYON con `key` ([ADR-0057]). Sin llamarlo, los reportes solo se pueden
    /// guardar como `.zip`.
    ///
    /// [ADR-0057]: ../../../docs/adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md
    pub fn start_reports(&mut self, key: &str) {
        match HttpReportSink::official(key) {
            Ok(sink) => self.report_sink = Some(Arc::new(sink)),
            Err(error) => log::warn!("reportes: no se pudo preparar el envío: {error}"),
        }
    }

    /// Los reportes: armarlos, guardarlos como `.zip` y enviarlos (diseño 019). Sin llamar antes a
    /// [`Engine::start_reports`], solo se pueden guardar.
    #[must_use]
    pub fn reports(&self) -> Reports {
        let paths = self.paths();
        let save_dir = paths.home_dir().unwrap_or_else(|| paths.logs_dir());
        Reports::new(
            self.runtime_handle(),
            paths.log_file(),
            save_dir.to_path_buf(),
            self.report_sink.clone(),
        )
    }

    /// La búsqueda de actualizaciones.
    #[must_use]
    pub fn updates(&self) -> Updates {
        Updates::new(
            self.runtime_handle(),
            self.paths().cache_dir().join("updates"),
        )
    }

    /// Las voces del modelo y las descargables.
    #[must_use]
    pub fn voices(&self) -> Voices {
        Voices::new(self.voice_library.clone(), self.runtime_handle())
    }

    /// Si el modelo de voz está instalado; sin él no suena ninguna voz.
    #[must_use]
    pub fn tts_model_installed(&self) -> bool {
        is_model_installed(self.paths.cache_dir())
    }

    /// Lee `text` con la voz `voice` sin guardarla. Con `[tts] enabled` apagado usa una voz aparte que no lee el
    /// chat. La primera vez carga el modelo en el hilo que la llama.
    pub fn preview_voice(&mut self, voice: &str, text: &str) -> Result<(), String> {
        if self.settings.tts.engine == TtsEngineKind::Supertonic && !self.tts_model_installed() {
            return Err("el modelo de voz no está instalado".to_owned());
        }
        let handle = if let Some(handle) = self.tts() {
            handle
        } else {
            self.preview_tts
                .get_or_insert_with(|| {
                    TtsService::with_adapters(
                        self.runtime.handle(),
                        &self.settings.tts,
                        self.paths.cache_dir(),
                        &self.voice_library,
                        &self.voice_choices,
                        &self.voice_volume,
                        &self.voice_output,
                    )
                })
                .handle()
        };
        handle
            .preview(text, voice)
            .map_err(|error| error.to_string())
    }

    /// Entrega a `done`, desde el runtime del engine, las voces que ofrece un motor que las identifica por
    /// nombre.
    pub fn list_system_voices(
        &self,
        kind: TtsEngineKind,
        done: impl FnOnce(Result<Vec<SystemVoice>, String>) + Send + 'static,
    ) {
        self.runtime.spawn(async move {
            let voices = match kind {
                TtsEngineKind::Supertonic => Ok(Vec::new()),
                TtsEngineKind::Windows => tokio::task::spawn_blocking(syon_tts_windows::voices)
                    .await
                    .unwrap_or(Err(TtsError::NotAvailable)),
                TtsEngineKind::Edge => syon_tts_edge::voices().await,
            };
            done(voices.map_err(|error| match error {
                TtsError::NotAvailable => "este motor no está disponible en este equipo".to_owned(),
                other => other.to_string(),
            }));
        });
    }

    /// Corta lo que suene y vacía la cola de la voz.
    pub fn stop_voice(&self) {
        for service in [&self.tts, &self.preview_tts].into_iter().flatten() {
            service.handle().stop();
        }
    }

    /// Arranca la voz aunque `[tts] enabled` esté apagado.
    ///
    /// Sirve al comando de prueba `syon tts`: usa los adaptadores configurados sin arrancar
    /// plataformas ni cambiar los ajustes guardados.
    pub fn start_tts(&mut self) -> Option<TtsHandle> {
        if let Some(handle) = self.tts() {
            return Some(handle);
        }
        log::info!("engine: voz iniciada para la prueba");
        let mut service = TtsService::with_adapters(
            self.runtime.handle(),
            &self.settings.tts,
            self.paths.cache_dir(),
            &self.voice_library,
            &self.voice_choices,
            &self.voice_volume,
            &self.voice_output,
        );
        service.read_chat(
            self.runtime.handle(),
            &self.bus,
            self.tts_settings.subscribe(),
            self.chat_settings.subscribe(),
            self.chat.clone(),
        );
        let handle = service.handle();
        self.tts = Some(service);
        self.link_ducking();
        Some(handle)
    }

    /// Arranca la música aunque `[music] enabled` esté apagado.
    ///
    /// Sirve al comando de prueba `syon music`: usa los adaptadores configurados sin arrancar
    /// plataformas ni cambiar los ajustes guardados.
    pub fn start_music(&mut self) -> Option<MusicHandle> {
        if let Some(handle) = self.music() {
            return Some(handle);
        }
        log::info!("engine: música iniciada para la prueba");
        let service = spawn_music(
            self.runtime.handle(),
            &self.settings,
            &self.paths,
            &self.bus,
            self.overlay.as_ref().map(OverlayRuntime::publisher),
            &self.chat,
            self.chat_settings.subscribe(),
            &self.music_output,
        );
        let handle = service.handle();
        self.music = Some(service);
        self.link_ducking();
        Some(handle)
    }

    /// Lo guardado sobre la conexión con OBS.
    pub fn obs_settings(&self) -> ObsSettings {
        self.obs.settings()
    }

    /// Cómo va la conexión con OBS.
    pub fn obs_status(&self) -> ObsStatus {
        self.obs.status()
    }

    /// Guarda la conexión con OBS y la aplica sin reiniciar.
    pub fn save_obs(&self, settings: &ObsSettings) -> Result<(), String> {
        let overlay_port = self.overlay_addr().map(|addr| addr.port());
        self.obs.save(self.runtime.handle(), settings, overlay_port)
    }

    /// Publicador hacia las pantallas de overlay, si el servidor está en marcha. Publicar no espera
    /// a ninguna pantalla.
    pub fn overlay_publisher(&self) -> Option<Arc<dyn OverlayPublisher>> {
        self.overlay.as_ref().map(OverlayRuntime::publisher)
    }

    /// Dirección en la que escucha el servidor de overlays (siempre `127.0.0.1`), o `None` si está
    /// desactivado o no pudo arrancar.
    pub fn overlay_addr(&self) -> Option<SocketAddr> {
        self.overlay.as_ref().map(OverlayRuntime::local_addr)
    }

    /// Pantallas de overlay conectadas ahora mismo (cero si el servidor no está en marcha).
    pub fn overlay_connections(&self) -> usize {
        self.overlay.as_ref().map_or(0, OverlayRuntime::connections)
    }

    /// El almacén de las asociaciones recompensa → medio (`syon.sqlite3`), para que la interfaz las lea y las
    /// cambie con los casos de uso de `syon-app` (`add_mapping`, `edit_mapping` y `remove_mapping`) sin nombrar el
    /// adaptador de SQLite. Después de guardar, [`Engine::reload_rewards`] aplica el cambio al servicio en marcha.
    pub fn reward_store(&self) -> Arc<dyn RewardStore> {
        Arc::new(SqliteRewardStore::new(self.paths.database_file()))
    }

    /// Vuelve a leer las asociaciones de `syon.sqlite3` y las aplica sin parar el servicio de
    /// recompensas (diseño 008, sección 5): los canjes que ya se estaban atendiendo usan las anteriores.
    /// Sirve cuando otro proceso o la interfaz de F9 cambió el archivo. Un archivo ilegible se avisa en el
    /// registro y deja el servicio sin asociaciones, sin tocarlo.
    pub fn reload_rewards(&self) {
        self.rewards.reload(load_book(&SqliteRewardStore::new(
            self.paths.database_file(),
        )));
    }

    /// Sustituye los comandos de chat en `settings.toml` y los aplica al vuelo.
    pub fn save_commands(&mut self, commands: Vec<ChatCommand>) -> Result<Vec<String>, String> {
        self.save_chat(|chat| chat.commands = commands)
    }

    /// Sustituye los temporizadores de chat en `settings.toml` y los aplica al vuelo. Los comprueba antes de
    /// escribir y devuelve el motivo de lo que no sea válido.
    pub fn save_timers(&mut self, timers: Vec<ChatTimer>) -> Result<Vec<String>, String> {
        syon_app::validate_timers(&timers).map_err(|(name, error)| {
            if name.is_empty() {
                error.to_string()
            } else {
                format!("«{name}»: {error}")
            }
        })?;
        self.save_chat(|chat| chat.timers = timers)
    }

    /// Cuánto falta para el próximo envío de cada temporizador, en el orden de la lista.
    pub fn timer_status(&self) -> Vec<TimerStatus> {
        lock_timers(&self.timers).status(&self.settings.chat.timers, Instant::now())
    }

    /// Guarda lo cambiado de un comando integrado.
    pub fn save_builtin_rule(
        &mut self,
        command: BuiltinCommand,
        rule: BuiltinRule,
    ) -> Result<Vec<String>, String> {
        self.save_chat(|chat| {
            chat.builtins.insert(command, rule);
        })
    }

    /// Sustituye las reglas generales del chat (prefijo, tiempos y filtros); los comandos y temporizadores de `rules` se
    /// ignoran y se conservan los del archivo.
    pub fn save_chat_rules(&mut self, rules: ChatSettings) -> Result<Vec<String>, String> {
        self.save_chat(|chat| {
            let commands = std::mem::take(&mut chat.commands);
            let timers = std::mem::take(&mut chat.timers);
            let builtins = std::mem::take(&mut chat.builtins);
            *chat = ChatSettings {
                commands,
                timers,
                builtins,
                ..rules
            };
        })
    }

    /// Parte del archivo tal como está en disco y no escribe nada si no se puede leer, si tiene secciones inválidas
    /// (guardarlo las cambiaría por sus valores por defecto) o si el resultado no sería válido.
    fn save_chat(&mut self, edit: impl FnOnce(&mut ChatSettings)) -> Result<Vec<String>, String> {
        let store = TomlSettingsStore::new(self.paths.settings_file());
        let load = store.load().map_err(|error| error.to_string())?;
        if !load.warnings.is_empty() {
            return Err(format!(
                "no se guardó: corrige antes settings.toml ({})",
                load.warnings.join("; ")
            ));
        }
        let mut settings = load.settings;
        edit(&mut settings.chat);
        TomlSettingsStore::check(&settings)?;
        store.save(&settings).map_err(|error| error.to_string())?;
        self.reload_settings()
    }

    /// Vuelve a leer `settings.toml` y aplica al vuelo los comandos y filtros de chat, las reglas de
    /// lectura del TTS y las recompensas de `syon.sqlite3`. Si el archivo tiene un error de
    /// sintaxis o lectura, conserva la configuración activa y devuelve el detalle.
    pub fn reload_settings(&mut self) -> Result<Vec<String>, String> {
        let settings_file = self.paths.settings_file();
        let loaded = read_settings(&TomlSettingsStore::new(&settings_file));
        if let Some(problem) = loaded.problem {
            return Err(problem.to_string());
        }
        // El tiempo límite va dentro del motor de voz: si cambia, los servicios se crean de nuevo.
        let timeout_changed =
            self.settings.tts.timeout_seconds != loaded.settings.tts.timeout_seconds;
        self.settings = loaded.settings;
        self.voice_volume.set(&self.settings.tts.audio);
        self.voice_output
            .set(&self.settings.tts.audio.output_device);
        self.music_output.set(&self.settings.music.output_device);
        for service in [&self.tts, &self.preview_tts].into_iter().flatten() {
            service.set_capacity(self.settings.tts.queue_size);
        }
        self.chat_settings.send_replace(self.settings.chat.clone());
        self.tts_settings.send_replace(self.settings.tts.clone());
        self.voice_library
            .select(self.settings.tts.supertonic.voice);
        self.voice_library.tune(
            self.settings.tts.supertonic.speed,
            self.settings.tts.supertonic.steps,
        );
        let mut link_ducking = false;
        self.voice_choices.set(&self.settings.tts);
        if self.settings.tts.engine != self.tts_engine || timeout_changed {
            // Otro motor u otro tiempo límite: los servicios se crean de nuevo, el encendido ahora mismo y el de prueba al usarlo.
            self.tts_engine = self.settings.tts.engine;
            self.tts = None;
            self.preview_tts = None;
        }
        if self.settings.tts.enabled && self.tts.is_none() {
            log::info!("engine: voz activada");
            let mut service = TtsService::with_adapters(
                self.runtime.handle(),
                &self.settings.tts,
                self.paths.cache_dir(),
                &self.voice_library,
                &self.voice_choices,
                &self.voice_volume,
                &self.voice_output,
            );
            service.read_chat(
                self.runtime.handle(),
                &self.bus,
                self.tts_settings.subscribe(),
                self.chat_settings.subscribe(),
                self.chat.clone(),
            );
            self.tts = Some(service);
            link_ducking = true;
        } else if !self.settings.tts.enabled && self.tts.is_some() {
            log::info!("engine: voz desactivada");
            self.tts = None;
        }
        if let Some(music) = &self.music {
            music.apply_limits(&self.settings.music);
        }
        if self.settings.music.enabled && self.music.is_none() {
            log::info!("engine: música activada");
            self.music = Some(spawn_music(
                self.runtime.handle(),
                &self.settings,
                &self.paths,
                &self.bus,
                self.overlay.as_ref().map(OverlayRuntime::publisher),
                &self.chat,
                self.chat_settings.subscribe(),
                &self.music_output,
            ));
            link_ducking = true;
        } else if !self.settings.music.enabled && self.music.is_some() {
            log::info!("engine: música desactivada");
            self.music = None;
        }
        if link_ducking {
            self.link_ducking();
        }
        if self.chat_worker.is_none()
            && (!self.settings.chat.commands.is_empty() || !self.settings.chat.timers.is_empty())
        {
            self.chat_worker = Some(spawn_chat_worker(
                &self.runtime,
                &self.bus,
                &self.chat,
                self.chat_settings.subscribe(),
                SharedTimers::clone(&self.timers),
            ));
        }
        self.reload_rewards();
        log::info!(
            "engine: ajustes recargados desde {}",
            settings_file.display()
        );
        Ok(loaded.warnings)
    }

    /// Vuelve a leer `webhooks.toml` y aplica los destinos sin parar el servicio (diseño 014,
    /// sección 6): un destino igual al anterior conserva su cola, uno cambiado empieza con una nueva y
    /// uno quitado o desactivado deja de recibir eventos. Devuelve cuántos destinos quedan activos. Un
    /// archivo ilegible es un error, se avisa en el registro y los destinos actuales se conservan.
    pub fn reload_webhooks(&self) -> Result<usize, WebhookStoreError> {
        let Some(service) = &self.webhooks else {
            return Ok(0);
        };
        let endpoints = TomlWebhookStore::new(self.paths.webhooks_file())
            .load()
            .inspect_err(|error| {
                log::warn!(
                    "webhooks: no se recargaron, se conservan los destinos actuales: {error}"
                );
            })?;
        service.reload(endpoints);
        Ok(service.active_endpoints())
    }

    /// El almacén de los destinos de webhooks (`webhooks.toml`), para que la interfaz los lea y los cambie con los
    /// puertos de `syon-app` sin nombrar el adaptador de TOML. Después de guardar, [`Engine::reload_webhooks`] aplica el
    /// cambio al servicio en marcha.
    pub fn webhook_store(&self) -> Arc<dyn WebhookEndpointStore> {
        Arc::new(TomlWebhookStore::new(self.paths.webhooks_file()))
    }

    /// Envía un evento `test` a `endpoint` y dice cómo respondió (diseño 014, sección 6). Espera al destino, así que
    /// se llama desde un hilo propio y nunca desde una tarea asíncrona ni desde el hilo de dibujo.
    pub fn send_webhook_test(&self, endpoint: &WebhookEndpoint) -> WebhookTestReport {
        match ReqwestWebhookSender::new() {
            Ok(sender) => self.runtime.block_on(send_test(&sender, endpoint)),
            Err(error) => WebhookTestReport::not_sent(error.to_string()),
        }
    }

    /// Estado de los webhooks salientes (pendientes, entregados, perdidos y descartados), o `None`
    /// si el servicio no pudo arrancar.
    pub fn webhook_stats(&self) -> Option<WebhookStats> {
        self.webhooks.as_ref().map(WebhookService::stats)
    }

    /// Fija quién se entera del resultado de cada canje (con asociación, sin ella, archivo ausente…).
    /// Lo usa `syon run` para decirlo por la consola. El observador se llama desde la tarea de
    /// recompensas y debe volver pronto.
    pub fn observe_rewards(&self, observer: RewardObserver) {
        self.rewards.set_observer(observer);
    }

    /// Manejador clonable para enviar mensajes de chat desde otro hilo.
    pub fn chat_handle(&self) -> ChatHandle {
        ChatHandle::new(self.chat.clone(), self.runtime.handle().clone())
    }

    /// Construye, arranca y registra el conector de cada plataforma activada en los ajustes, y
    /// devuelve para cada una si arrancó o por qué no (diseño 003, sección 5). Las plataformas
    /// desactivadas no aparecen en el resultado. Un fallo de una plataforma se avisa en el registro
    /// y no impide arrancar las demás.
    ///
    /// Bloquea el hilo (restaura la sesión de Kick y, si hace falta, la de Twitch), así que debe llamarse
    /// desde fuera de un runtime asíncrono: dentro de uno, Kick arranca sin emisor ni identidad y Twitch
    /// no arranca, con el motivo en el resultado y en el registro.
    ///
    /// Kick recibe eventos sin credenciales; sin las de la aplicación arranca igual, pero el resultado
    /// lleva el aviso `PlatformStartWarning::AnonymousWithoutCredentials` y se registra: no hay emisor ni
    /// identidad propia y los comandos no responden. Twitch necesita la sesión de la persona antes de
    /// conectar: reutiliza la guardada o la renueva y, si no hay una válida, inicia sesión en el
    /// navegador. En ese caso `on_login_url` recibe el enlace y la llamada espera a que la persona
    /// autorice, así que debe hacerse desde fuera del runtime del engine. Sin las credenciales de la
    /// aplicación, Twitch no arranca y el resultado lo dice.
    pub fn start_platforms(
        &mut self,
        credentials: &PlatformCredentials,
        on_login_url: impl Fn(Platform, &str),
    ) -> Vec<PlatformStart> {
        let mut results = Vec::new();
        for platform in [Platform::Kick, Platform::Twitch, Platform::YouTube] {
            if self.is_enabled(platform) {
                results.push(self.start_platform(platform, credentials, &on_login_url));
            }
        }
        results
    }

    /// Arranca solo `platform`, aunque no esté activada en los ajustes: es lo que hace el botón de conectar de cada
    /// plataforma (ADR-0045). Hace lo mismo que [`Engine::start_platforms`] con una plataforma y tiene sus mismas
    /// condiciones de llamada: bloquea el hilo y debe hacerse fuera de un runtime asíncrono. Si ya hay un conector de
    /// esa plataforma, el resultado es [`PlatformStartError::AlreadyRunning`].
    pub fn start_platform(
        &mut self,
        platform: Platform,
        credentials: &PlatformCredentials,
        on_login_url: &impl Fn(Platform, &str),
    ) -> PlatformStart {
        match platform {
            Platform::Kick => {
                let outcome = self.start_kick(credentials.kick.as_ref());
                // Kick lee sin credenciales, así que arranca igual; pero sin ellas no hay emisor ni
                // identidad propia y los comandos no responden (P25): se avisa como hace Twitch.
                let warnings = if outcome.is_ok() && credentials.kick.is_none() {
                    vec![PlatformStartWarning::AnonymousWithoutCredentials]
                } else {
                    Vec::new()
                };
                report(Platform::Kick, outcome, warnings)
            }
            Platform::Twitch => {
                let outcome = self.start_twitch(credentials.twitch.as_ref(), on_login_url);
                report(Platform::Twitch, outcome, Vec::new())
            }
            Platform::YouTube => report(Platform::YouTube, self.start_youtube(), Vec::new()),
        }
    }

    /// Detiene el conector de `platform` y lo quita del registro, para poder volver a arrancarla con
    /// [`Engine::start_platform`]. Devuelve si había uno. Los emisores de chat y los catálogos que registró al
    /// arrancar se quedan (ADR-0045).
    pub fn stop_platform(&mut self, platform: Platform) -> bool {
        let stopped = self.connectors.stop_and_remove(platform);
        if platform == Platform::Kick {
            self.kick_session = None;
        }
        stopped
    }

    /// Olvida la cuenta de `platform`: borra sus credenciales guardadas y suelta lo que aún tenía sus
    /// tokens (emisor de chat y catálogo de recompensas), para que el próximo inicio de sesión pase
    /// por el navegador. Se llama después de [`Engine::stop_platform`].
    ///
    /// En Kick, si se conoce `app`, pide además a Kick que revoque la sesión (`/oauth/revoke`), en segundo plano
    /// y sin esperar: la sesión local se borra aunque la revocación falle.
    pub fn forget_session(
        &mut self,
        platform: Platform,
        app: Option<&AppCredentials>,
    ) -> Result<(), String> {
        use syon_app::CredentialStore as _;
        if platform == Platform::Kick {
            self.revoke_kick_session(app);
        }
        if platform == Platform::Twitch {
            *self
                .twitch_tokens
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
        }
        self.chat.clear_sender(platform);
        self.reward_catalogs.remove(platform);
        TomlCredentialStore::new(self.paths.credentials_file())
            .clear(platform)
            .map_err(|error| error.to_string())
    }

    /// Pide a Kick, en segundo plano, que revoque la sesión guardada. Sin aplicación o sin sesión no hace nada.
    fn revoke_kick_session(&self, app: Option<&AppCredentials>) {
        use syon_app::CredentialStore as _;
        let Some(app) = app else {
            return;
        };
        let store = TomlCredentialStore::new(self.paths.credentials_file());
        let Ok(Some(credentials)) = store.load(Platform::Kick) else {
            return;
        };
        let config = kick::KickAppConfig::new(&app.client_id, &app.client_secret);
        let Ok(oauth) = kick::OAuthClient::new(config) else {
            return;
        };
        self.runtime.spawn(async move {
            if let Err(error) = oauth.revoke(&credentials).await {
                log::warn!("engine: Kick no revocó la sesión: {error}");
            }
        });
    }

    /// Si los ajustes piden arrancar `platform` con las demás.
    const fn is_enabled(&self, platform: Platform) -> bool {
        match platform {
            Platform::Kick => self.settings.kick.enabled,
            Platform::Twitch => self.settings.twitch.enabled,
            Platform::YouTube => self.settings.youtube.enabled,
        }
    }

    /// Prepara solo el catálogo de recompensas de cada plataforma de `platforms`, sin arrancar su conector ni
    /// su emisor de chat, para consultar las recompensas de puntos desde un comando de una sola vez (P56,
    /// [ADR-0034](../../docs/adr/0034-listado-de-recompensas-de-las-plataformas.md)). Reutiliza o renueva la
    /// sesión guardada y **nunca abre el navegador**: sin sesión con todos los permisos devuelve
    /// [`CatalogStartError::NoSession`] y la persona debe iniciar sesión antes. No mira si la plataforma está
    /// activada en los ajustes: quien llama decide cuáles pide.
    ///
    /// Bloquea el hilo mientras recupera la sesión, así que debe llamarse desde fuera de un runtime asíncrono.
    /// Después se consulta con [`Engine::list_platform_rewards`].
    pub fn start_reward_catalogs(
        &self,
        platforms: &[Platform],
        credentials: &PlatformCredentials,
    ) -> Vec<CatalogStart> {
        platforms
            .iter()
            .map(|&platform| {
                let outcome = match platform {
                    Platform::Kick => self.restore_kick_catalog(credentials.kick.as_ref()),
                    Platform::Twitch => self.restore_twitch_catalog(credentials.twitch.as_ref()),
                    // YouTube no tiene recompensas ni sesión.
                    Platform::YouTube => Err(CatalogStartError::NoSession),
                };
                if let Err(error) = &outcome {
                    log::warn!(
                        "engine: catálogo de recompensas de {platform:?} sin preparar: {error}"
                    );
                }
                CatalogStart { platform, outcome }
            })
            .collect()
    }

    /// Pide detenerse a todos los conectores registrados. Puede llamarse más de una vez.
    pub fn stop_platforms(&self) {
        self.connectors.stop_all();
    }

    /// Deja lista la sesión de `platform` con las credenciales de la aplicación: reutiliza la
    /// guardada si sigue vigente, la renueva si va a vencer o inicia sesión en el navegador. Cada
    /// cambio se guarda en `credentials.toml`. `on_url` recibe el enlace de autorización solo si
    /// hace falta un inicio de sesión nuevo, y la llamada espera a que la persona autorice.
    ///
    /// Con el conector de Kick en marcha, una sesión de Kick lista pasa a ser la de sus servicios: se vuelve a
    /// identificar la cuenta y el emisor de chat y el catálogo de recompensas dejan los tokens de la cuenta
    /// anterior (P11). Si la identificación falla, la cuenta queda desconocida hasta el siguiente inicio de sesión.
    ///
    /// Bloquea sobre el runtime del engine, así que debe llamarse desde fuera de él (por ejemplo,
    /// desde el hilo principal) y no desde una tarea asíncrona.
    pub fn login(
        &self,
        platform: Platform,
        credentials: &AppCredentials,
        on_url: impl FnOnce(&str),
    ) -> Result<LoginOutcome, LoginError> {
        let result = match platform {
            Platform::Kick => self
                .kick_login(credentials, on_url)
                .map(|(tokens, source)| {
                    self.rebind_kick_session(tokens);
                    LoginOutcome::from(source)
                }),
            Platform::Twitch => self
                .twitch_session(credentials, on_url)
                .map(|(_tokens, source)| LoginOutcome::from(source)),
            Platform::YouTube => Err("YouTube no necesita iniciar sesión".to_owned()),
        };
        match result {
            Ok(outcome) => {
                log::info!("engine: sesión de {platform:?} lista ({outcome:?})");
                Ok(outcome)
            }
            Err(detail) => {
                log::warn!("engine: no se pudo iniciar sesión en {platform:?}: {detail}");
                Err(LoginError::Failed(detail))
            }
        }
    }

    /// Si la sesión guardada de `platform` no cubre todos los permisos que SYON pide ahora. Sin sesión guardada o
    /// si no se puede leer, es `false`.
    pub fn missing_permissions(&self, platform: Platform) -> bool {
        use syon_app::CredentialStore as _;
        let required: &[&str] = match platform {
            Platform::Kick => &kick::DEFAULT_SCOPES,
            Platform::Twitch => &twitch::DEFAULT_SCOPES,
            Platform::YouTube => &[],
        };
        let store = TomlCredentialStore::new(self.paths.credentials_file());
        matches!(store.load(platform), Ok(Some(saved))
            if required.iter().any(|scope| !saved.scopes.iter().any(|granted| granted == scope)))
    }

    /// Estado de la conexión de cada plataforma registrada.
    pub fn connection_status(&self) -> Vec<(Platform, ConnectionStatus)> {
        self.connectors.statuses()
    }

    /// Carpetas y archivos de SYON.
    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    /// Ajustes con los que arrancó el engine.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Bus de eventos; es barato de clonar y las copias comparten consumidores.
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }
}

impl Engine {
    /// Arranca el conector de Kick con el canal de los ajustes y lo registra. Si hay una sesión
    /// guardada recuperable sin navegador, registra también su emisor de chat.
    fn start_kick(&mut self, app: Option<&AppCredentials>) -> Result<(), PlatformStartError> {
        if self.connectors.contains(Platform::Kick) {
            return Err(PlatformStartError::AlreadyRunning);
        }
        let channel = match kick_channel(&self.settings.kick) {
            Ok(channel) => channel,
            Err(PlatformStartError::MissingChannel) => {
                if let Some(app) = app {
                    let config = kick::KickAppConfig::new(&app.client_id, &app.client_secret);
                    let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
                    let restored = self
                        .block_outside_runtime(async {
                            let oauth =
                                kick::OAuthClient::new(config).map_err(|e| e.to_string())?;
                            kick::TokenManager::try_restore(oauth, store)
                                .await
                                .map_err(|e| e.to_string())
                        })
                        .and_then(|res| res)
                        .map_err(PlatformStartError::Login)?;
                    if let Some((tokens, _source)) = restored {
                        let tokens = Arc::new(tokens);
                        self.sync_kick_identity(&tokens, None)
                            .map_err(PlatformStartError::Login)?;
                        let _ = self.reload_settings();
                    }
                }
                kick_channel(&self.settings.kick)?
            }
            Err(error) => return Err(error),
        };
        let session = KickSession::new(channel.slug.clone(), channel.own_user_id.clone());
        let sink = Arc::new(self.bus.clone());
        let connector = kick::KickConnector::start(&self.runtime.handle().clone(), channel, sink)
            .map_err(|error| PlatformStartError::Connect(error.to_string()))?;
        self.connectors.add(Box::new(connector));
        self.register_kick_sender(app, &session);
        self.kick_session = Some(session);
        Ok(())
    }

    /// Con sesión recuperable registra el emisor y empieza a identificar la cuenta de la sesión en
    /// segundo plano; sin ella, la identidad propia de Kick queda desconocida (diseño 007).
    fn register_kick_sender(&self, app: Option<&AppCredentials>, session: &KickSession) {
        let Some(app) = app else {
            self.chat.mark_logged_out(Platform::Kick);
            return;
        };
        let config = kick::KickAppConfig::new(&app.client_id, &app.client_secret);
        let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
        let restored = self
            .block_outside_runtime(async {
                let oauth = kick::OAuthClient::new(config).map_err(|e| e.to_string())?;
                kick::TokenManager::try_restore(oauth, store)
                    .await
                    .map_err(|e| e.to_string())
            })
            .and_then(|restored| restored);
        match restored {
            Ok(Some((tokens, source))) => {
                log::info!(
                    "engine: sesión de Kick para envío lista ({:?})",
                    LoginOutcome::from(source)
                );
                let tokens = Arc::new(tokens);
                self.add_kick_avatars(&tokens);
                session.bind(
                    tokens,
                    self.runtime.handle(),
                    &self.chat,
                    &self.reward_catalogs,
                );
            }
            Ok(None) => {
                self.chat.mark_logged_out(Platform::Kick);
            }
            Err(error) => {
                log::warn!("engine: no se pudo recuperar la sesión de Kick: {error}");
                self.chat.mark_logged_out(Platform::Kick);
            }
        }
    }

    /// Arranca la lectura del chat del directo que indican los ajustes.
    fn start_youtube(&mut self) -> Result<(), PlatformStartError> {
        if self.connectors.contains(Platform::YouTube) {
            return Err(PlatformStartError::AlreadyRunning);
        }
        let video = self.settings.youtube.video.trim();
        if video.is_empty() {
            return Err(PlatformStartError::MissingChannel);
        }
        let sink = Arc::new(self.bus.clone());
        let connector = YouTubeConnector::start(&self.runtime.handle().clone(), video, sink)
            .map_err(|error| PlatformStartError::Connect(error.to_string()))?;
        self.avatars.add_directory(connector.avatars());
        self.connectors.add(Box::new(connector));
        Ok(())
    }

    /// Deja lista la sesión de Twitch, arranca su conector y lo registra.
    fn start_twitch(
        &mut self,
        app: Option<&AppCredentials>,
        on_login_url: &impl Fn(Platform, &str),
    ) -> Result<(), PlatformStartError> {
        if self.connectors.contains(Platform::Twitch) {
            return Err(PlatformStartError::AlreadyRunning);
        }
        let app = app.ok_or(PlatformStartError::MissingCredentials)?;
        let (tokens, source) = self
            .twitch_session(app, |url| on_login_url(Platform::Twitch, url))
            .map_err(PlatformStartError::Login)?;
        log::info!(
            "engine: sesión de Twitch lista ({:?})",
            LoginOutcome::from(source)
        );
        let sink = Arc::new(self.bus.clone());
        let connector = twitch::TwitchConnector::start(
            &self.runtime.handle().clone(),
            Arc::clone(&tokens),
            sink,
        )
        .map_err(|error| PlatformStartError::Connect(error.to_string()))?;
        self.connectors.add(Box::new(connector));
        match twitch::TwitchRewardCatalog::new(Arc::clone(&tokens)) {
            Ok(catalog) => self.reward_catalogs.add(Arc::new(catalog)),
            Err(error) => log::warn!("engine: no se pudo preparar el catálogo de Twitch: {error}"),
        }
        self.add_twitch_avatars(&tokens);
        match twitch::TwitchChatSender::new(tokens) {
            Ok(sender) => self.chat.add_sender(Arc::new(sender)),
            Err(error) => log::warn!("engine: no se pudo preparar el emisor de Twitch: {error}"),
        }
        Ok(())
    }

    /// Recupera la sesión guardada de Kick sin navegador y registra su catálogo de recompensas.
    fn restore_kick_catalog(&self, app: Option<&AppCredentials>) -> Result<(), CatalogStartError> {
        let app = app.ok_or(CatalogStartError::MissingCredentials)?;
        let config = kick::KickAppConfig::new(&app.client_id, &app.client_secret);
        let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
        let restored = self
            .block_outside_runtime(async {
                let oauth = kick::OAuthClient::new(config).map_err(|e| e.to_string())?;
                kick::TokenManager::try_restore(oauth, store)
                    .await
                    .map_err(|e| e.to_string())
            })
            .and_then(|restored| restored)
            .map_err(CatalogStartError::Failed)?;
        let (tokens, _source) = restored.ok_or(CatalogStartError::NoSession)?;
        let tokens = Arc::new(tokens);
        let catalog = kick::KickRewardCatalog::new(Arc::clone(&tokens))
            .map_err(|error| CatalogStartError::Failed(error.to_string()))?;
        self.reward_catalogs.add(Arc::new(catalog));
        self.add_kick_avatars(&tokens);
        Ok(())
    }

    /// Recupera la sesión guardada de Twitch sin navegador y registra su catálogo de recompensas.
    fn restore_twitch_catalog(
        &self,
        app: Option<&AppCredentials>,
    ) -> Result<(), CatalogStartError> {
        let app = app.ok_or(CatalogStartError::MissingCredentials)?;
        let config = twitch::TwitchAppConfig::new(&app.client_id, &app.client_secret);
        let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
        let restored = self
            .block_outside_runtime(async {
                let oauth = twitch::OAuthClient::new(config).map_err(|e| e.to_string())?;
                twitch::TokenManager::try_restore(oauth, store)
                    .await
                    .map_err(|e| e.to_string())
            })
            .and_then(|restored| restored)
            .map_err(CatalogStartError::Failed)?;
        let (tokens, _source) = restored.ok_or(CatalogStartError::NoSession)?;
        let tokens = Arc::new(tokens);
        let catalog = twitch::TwitchRewardCatalog::new(Arc::clone(&tokens))
            .map_err(|error| CatalogStartError::Failed(error.to_string()))?;
        self.reward_catalogs.add(Arc::new(catalog));
        self.add_twitch_avatars(&tokens);
        Ok(())
    }

    /// Sesión de Kick lista, con su gestor de tokens; los errores se devuelven como texto sin tokens ni secretos.
    fn kick_login(
        &self,
        app: &AppCredentials,
        on_url: impl FnOnce(&str),
    ) -> Result<(Arc<kick::TokenManager>, kick::Source), String> {
        let config = kick::KickAppConfig::new(&app.client_id, &app.client_secret);
        let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
        let (tokens, source, captured_ids) = self
            .block_outside_runtime(async {
                let oauth = kick::OAuthClient::new(config)?;
                kick::TokenManager::start_capturing_channel(oauth, store, on_url).await
            })?
            .map(|(tokens, source, captured_ids)| (Arc::new(tokens), source, captured_ids))
            .map_err(|error| error.to_string())?;
        if matches!(source, kick::Source::NewLogin) {
            self.sync_kick_identity(&tokens, captured_ids)?;
        }
        Ok((tokens, source))
    }

    /// Resuelve automáticamente el canal dueño del token OAuth de Kick (`GET /users` y `GET /channels`) y
    /// guarda su `slug` como `channel` en `settings.toml`. No guarda el `broadcaster_user_id` como `channel_id`:
    /// el conector necesita el `channel.id` y el `chatroom.id` de `kick.com/api/v2`, que resuelve él (ver
    /// [`apply_kick_identity`]).
    fn sync_kick_identity(
        &self,
        tokens: &Arc<kick::TokenManager>,
        captured_ids: Option<kick::KickChannelIds>,
    ) -> Result<(), String> {
        let identity = self.block_outside_runtime(async {
            let api = kick::KickApi::new().map_err(|error| error.to_string())?;
            let token = tokens
                .access_token()
                .await
                .map_err(|error| error.to_string())?;
            match api.current_identity(&token).await {
                Ok(identity) => Ok(identity),
                Err(kick::ApiError::Unauthorized) => {
                    let refreshed = tokens
                        .force_refresh()
                        .await
                        .map_err(|error| error.to_string())?;
                    api.current_identity(&refreshed)
                        .await
                        .map_err(|error| error.to_string())
                }
                Err(error) => Err(error.to_string()),
            }
        })??;
        let store = TomlSettingsStore::new(self.paths.settings_file());
        let load = store.load().map_err(|error| error.to_string())?;
        if load.warnings.is_empty() {
            let mut settings = load.settings;
            apply_kick_identity(&mut settings.kick, &identity.slug, captured_ids);
            TomlSettingsStore::check(&settings)?;
            store.save(&settings).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Con el conector de Kick en marcha, pasa sus servicios a la sesión `tokens`; sin él no hay nada que
    /// cambiar, porque `start_kick` ya recuperará la sesión guardada al arrancar.
    fn rebind_kick_session(&self, tokens: Arc<kick::TokenManager>) {
        let Some(session) = &self.kick_session else {
            return;
        };
        log::info!(
            "engine: sesión de Kick lista con el conector en marcha; se vuelve a identificar la cuenta y el emisor y el catálogo pasan a la sesión nueva"
        );
        self.add_kick_avatars(&tokens);
        session.bind(
            tokens,
            self.runtime.handle(),
            &self.chat,
            &self.reward_catalogs,
        );
    }

    /// Registra la consulta de avatares de Kick con la sesión `tokens`.
    fn add_kick_avatars(&self, tokens: &Arc<kick::TokenManager>) {
        match kick::KickAvatarDirectory::new(Arc::clone(tokens)) {
            Ok(directory) => self.avatars.add_directory(Arc::new(directory)),
            Err(error) => {
                log::warn!("engine: no se pudo preparar la consulta de avatares de Kick: {error}");
            }
        }
    }

    /// Registra la consulta de avatares de Twitch con la sesión `tokens`.
    fn add_twitch_avatars(&self, tokens: &Arc<twitch::TokenManager>) {
        *self
            .twitch_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(tokens));
        match twitch::TwitchAvatarDirectory::new(Arc::clone(tokens)) {
            Ok(directory) => self.avatars.add_directory(Arc::new(directory)),
            Err(error) => {
                log::warn!(
                    "engine: no se pudo preparar la consulta de avatares de Twitch: {error}"
                );
            }
        }
    }

    /// Sesión de Twitch lista, con su gestor de tokens, que el conector comparte.
    fn twitch_session(
        &self,
        app: &AppCredentials,
        on_url: impl FnOnce(&str),
    ) -> Result<(Arc<twitch::TokenManager>, twitch::Source), String> {
        let config = twitch::TwitchAppConfig::new(&app.client_id, &app.client_secret);
        let store = Arc::new(TomlCredentialStore::new(self.paths.credentials_file()));
        self.block_outside_runtime(async {
            let oauth = twitch::OAuthClient::new(config)?;
            twitch::TokenManager::start(oauth, store, on_url).await
        })?
        .map(|(tokens, source)| (Arc::new(tokens), source))
        .map_err(|error| error.to_string())
    }

    /// Espera a `future` en el runtime del engine. Si quien llama ya está dentro de un runtime, Tokio
    /// entraría en pánico al bloquear; en su lugar se devuelve un error que dice qué hacer.
    fn block_outside_runtime<F: std::future::Future>(
        &self,
        future: F,
    ) -> Result<F::Output, String> {
        if Handle::try_current().is_ok() {
            return Err(
                "esta operación bloquea el hilo y no puede llamarse desde una tarea asíncrona; \
                 hazla desde fuera de un runtime, por ejemplo desde el hilo principal"
                    .to_owned(),
            );
        }
        Ok(self.runtime.block_on(future))
    }
}

/// Anota en el registro el fallo o las limitaciones de una plataforma y lo empaqueta para quien llama.
fn report(
    platform: Platform,
    outcome: Result<(), PlatformStartError>,
    warnings: Vec<PlatformStartWarning>,
) -> PlatformStart {
    if let Err(error) = &outcome {
        log::warn!("engine: {platform:?} no arrancó: {error}");
    }
    for warning in &warnings {
        log::warn!("engine: {platform:?} arrancó con una limitación: {warning}");
    }
    PlatformStart {
        platform,
        outcome,
        warnings,
    }
}

impl Drop for Engine {
    /// Pide detenerse a los conectores antes de que el runtime se destruya.
    fn drop(&mut self) {
        self.connectors.stop_all();
        if let Some(worker) = &self.chat_worker {
            worker.abort();
        }
        if let Some(webhooks) = &self.webhooks {
            webhooks.stop();
        }
    }
}

/// Arranca los webhooks salientes con los destinos de `webhooks.toml`. Nunca hace fallar `start`: sin
/// archivo no hay destinos, uno ilegible se avisa y se arranca sin ellos sin tocarlo, y si no se puede
/// crear el cliente HTTP se avisa y no hay webhooks.
fn start_webhooks(handle: &Handle, bus: &EventBus, paths: &AppPaths) -> Option<WebhookService> {
    let sender = match ReqwestWebhookSender::new() {
        Ok(sender) => Arc::new(sender),
        Err(error) => {
            log::warn!("webhooks: no se pudo crear el cliente HTTP, no habrá webhooks: {error}");
            return None;
        }
    };
    let endpoints = load_endpoints(&TomlWebhookStore::new(paths.webhooks_file()));
    Some(WebhookService::start(handle, bus, endpoints, sender))
}

/// No se pudo arrancar el engine.
#[derive(Debug)]
pub enum StartError {
    /// No se pudo instalar el registro de diagnóstico.
    Logging(LoggingError),
    /// No se pudo crear el runtime asíncrono.
    Runtime(io::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Logging(error) => write!(f, "no se pudo iniciar el registro: {error}"),
            Self::Runtime(error) => write!(f, "no se pudo crear el runtime asíncrono: {error}"),
        }
    }
}

impl Error for StartError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Logging(error) => Some(error),
            Self::Runtime(error) => Some(error),
        }
    }
}
