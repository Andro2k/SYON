use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};
use syon_app::{ChatSender, ChatText, SendError, SentMessage};
use syon_domain::{ChatMessage, Platform};
use tokio::runtime::Handle;

/// Cuánto tiempo se espera el eco de un mensaje que SYON envió.
const ECHO_TTL: Duration = Duration::from_secs(30);
/// Ecos que se recuerdan a la vez; con más, se olvidan los más antiguos.
const MAX_ECHOES: usize = 256;

/// Un mensaje que SYON envió y cuyo eco aún puede llegar por el chat.
struct Echo {
    serial: u64,
    platform: Platform,
    text: String,
    /// Identificador que dio la plataforma; `None` mientras el envío no ha terminado.
    id: Option<String>,
    expires: Instant,
}

/// Los mensajes que SYON envió a una plataforma por cualquier camino (respuestas de comandos, shoutouts,
/// mensajes escritos en la consola). Vuelven al chat desde la cuenta autenticada, igual que lo que escribe
/// quien administra el canal, y esta lista permite distinguirlos para no leerlos en voz alta.
#[derive(Default)]
struct EchoState {
    next_serial: u64,
    entries: VecDeque<Echo>,
}

/// Resultado de intentar enviar un mensaje a una plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendResult {
    /// Plataforma destino.
    pub platform: Platform,
    /// Resultado devuelto por esa plataforma.
    pub outcome: Result<SentMessage, SendError>,
}

#[derive(Default)]
struct SenderState {
    senders: Vec<Arc<dyn ChatSender>>,
    logged_out: Vec<Platform>,
}

/// Registro interno de emisores de chat y plataformas activas sin sesión de envío.
#[derive(Clone, Default)]
pub(crate) struct SenderRegistry {
    state: Arc<Mutex<SenderState>>,
    echoes: Arc<Mutex<EchoState>>,
}

impl SenderRegistry {
    pub(crate) fn add_sender(&self, sender: Arc<dyn ChatSender>) {
        let platform = sender.platform();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .senders
            .retain(|existing| existing.platform() != platform);
        state.logged_out.retain(|&existing| existing != platform);
        state.senders.push(sender);
        log::info!("engine: emisor de chat de {platform:?} registrado");
    }

    pub(crate) fn mark_logged_out(&self, platform: Platform) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.senders.iter().any(|s| s.platform() == platform)
            && !state.logged_out.contains(&platform)
        {
            state.logged_out.push(platform);
        }
    }

    /// Quita el emisor de `platform`, si lo hay, y la deja sin sesión de envío. Sirve cuando la sesión que lo
    /// respaldaba ya no es la vigente y no hay otra con la que sustituirlo.
    pub(crate) fn clear_sender(&self, platform: Platform) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .senders
            .retain(|existing| existing.platform() != platform);
        if !state.logged_out.contains(&platform) {
            state.logged_out.push(platform);
        }
    }

    pub(crate) fn platforms(&self) -> Vec<Platform> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.senders.iter().map(|s| s.platform()).collect()
    }

    /// Anota, antes de enviarlo, un mensaje que SYON va a mandar, para reconocer su eco aunque llegue antes de
    /// que termine el envío. Devuelve el número con el que se cierra después.
    pub(crate) fn expect_echo(&self, platform: Platform, text: &str, now: Instant) -> u64 {
        let mut echoes = self.echoes.lock().unwrap_or_else(PoisonError::into_inner);
        let serial = echoes.next_serial;
        echoes.next_serial += 1;
        echoes.entries.push_back(Echo {
            serial,
            platform,
            text: text.trim().to_owned(),
            id: None,
            expires: now + ECHO_TTL,
        });
        while echoes.entries.len() > MAX_ECHOES {
            echoes.entries.pop_front();
        }
        serial
    }

    /// Cierra un envío: con éxito guarda el identificador de la plataforma; si falló, olvida el mensaje porque
    /// no habrá eco.
    pub(crate) fn settle_echo(&self, serial: u64, outcome: &Result<SentMessage, SendError>) {
        let mut echoes = self.echoes.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(index) = echoes.entries.iter().position(|e| e.serial == serial) else {
            return;
        };
        match outcome {
            Ok(sent) => {
                echoes.entries[index].id = sent.id.as_ref().map(|id| id.as_str().to_owned());
            }
            Err(_) => {
                echoes.entries.remove(index);
            }
        }
    }

    /// Si `message` es el eco de algo que SYON envió, lo consume y devuelve `true`. Con el identificador ya
    /// conocido solo vale el identificador; el texto solo sirve mientras el identificador está pendiente y el
    /// mensaje no es de otra persona, para no tragarse una copia que escriba un espectador.
    pub(crate) fn consume_own_echo(&self, platform: Platform, message: &ChatMessage) -> bool {
        self.consume_own_echo_at(platform, message, Instant::now())
    }

    fn consume_own_echo_at(&self, platform: Platform, message: &ChatMessage, now: Instant) -> bool {
        let mut echoes = self.echoes.lock().unwrap_or_else(PoisonError::into_inner);
        echoes.entries.retain(|echo| echo.expires > now);
        let index = echoes.entries.iter().position(|echo| {
            echo.platform == platform
                && match &echo.id {
                    Some(known) => known == message.id.as_str(),
                    None => message.is_self != Some(false) && echo.text == message.text.trim(),
                }
        });
        match index {
            Some(index) => {
                echoes.entries.remove(index);
                true
            }
            None => false,
        }
    }

    /// Ecos recordados ahora mismo, para las pruebas.
    #[cfg(test)]
    pub(crate) fn echoes_len(&self) -> usize {
        self.echoes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entries
            .len()
    }

    fn snapshot(&self) -> (Vec<Arc<dyn ChatSender>>, Vec<Platform>) {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        (state.senders.clone(), state.logged_out.clone())
    }
}

/// Manejador clonable para enviar mensajes de chat desde fuera del runtime del engine.
#[derive(Clone)]
pub struct ChatHandle {
    registry: SenderRegistry,
    runtime: Handle,
}

impl ChatHandle {
    pub(crate) fn new(registry: SenderRegistry, runtime: Handle) -> Self {
        Self { registry, runtime }
    }

    /// Envía `text` a cada plataforma de `platforms` en paralelo y devuelve un resultado por
    /// plataforma en el orden pedido (sin repetidas).
    ///
    /// Bloquea sobre el runtime del engine, así que debe llamarse desde fuera de él.
    pub fn send(&self, platforms: &[Platform], text: &str) -> Vec<SendResult> {
        self.runtime.block_on(self.send_async(platforms, text))
    }

    /// Envía `text` desde una tarea asíncrona y devuelve un resultado por destino, en el orden pedido.
    pub async fn send_async(&self, platforms: &[Platform], text: &str) -> Vec<SendResult> {
        let unique = dedup_platforms(platforms);
        if unique.is_empty() {
            return Vec::new();
        }
        let chat_text = match ChatText::new(text) {
            Ok(valid) => valid,
            Err(error) => {
                return unique
                    .into_iter()
                    .map(|platform| SendResult {
                        platform,
                        outcome: Err(error.clone()),
                    })
                    .collect();
            }
        };

        let (senders, logged_out) = self.registry.snapshot();
        enum Pending {
            Immediate(Result<SentMessage, SendError>),
            Task(tokio::task::JoinHandle<Result<SentMessage, SendError>>),
        }

        let mut pending = Vec::with_capacity(unique.len());
        let mut serials = Vec::with_capacity(unique.len());
        for platform in unique {
            if let Some(sender) = senders.iter().find(|s| s.platform() == platform).cloned() {
                let text_for_task = chat_text.clone();
                serials.push((
                    platform,
                    self.registry
                        .expect_echo(platform, chat_text.as_str(), Instant::now()),
                ));
                let task = self
                    .runtime
                    .spawn(async move { sender.send(&text_for_task).await });
                pending.push((platform, Pending::Task(task)));
            } else if logged_out.contains(&platform) {
                pending.push((platform, Pending::Immediate(Err(SendError::NotLoggedIn))));
            } else {
                pending.push((platform, Pending::Immediate(Err(SendError::NotRunning))));
            }
        }

        let mut results = Vec::with_capacity(pending.len());
        for (platform, item) in pending {
            let outcome = match item {
                Pending::Immediate(outcome) => outcome,
                Pending::Task(task) => match task.await {
                    Ok(outcome) => outcome,
                    Err(error) => Err(SendError::Failed(format!(
                        "fallo interno al enviar: {error}"
                    ))),
                },
            };
            if let Some((_, serial)) = serials.iter().find(|(p, _)| *p == platform) {
                self.registry.settle_echo(*serial, &outcome);
            }
            results.push(SendResult { platform, outcome });
        }
        results
    }
}

fn dedup_platforms(platforms: &[Platform]) -> Vec<Platform> {
    let mut unique = Vec::with_capacity(platforms.len());
    for &platform in platforms {
        if !unique.contains(&platform) {
            unique.push(platform);
        }
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use syon_app::SendFuture;
    use syon_domain::{ChatRoles, MessageId, User};
    use tokio::runtime::Builder;

    struct FakeSender {
        platform: Platform,
        outcome: Result<SentMessage, SendError>,
        calls: Arc<AtomicUsize>,
    }

    impl ChatSender for FakeSender {
        fn platform(&self) -> Platform {
            self.platform
        }

        fn send<'a>(&'a self, _text: &'a ChatText) -> SendFuture<'a> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let outcome = self.outcome.clone();
            Box::pin(async move { outcome })
        }
    }

    #[test]
    fn envia_en_orden_sin_repetir_y_un_fallo_no_afecta_al_otro() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let registry = SenderRegistry::default();
        let kick_calls = Arc::new(AtomicUsize::new(0));
        let twitch_calls = Arc::new(AtomicUsize::new(0));

        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Kick,
            outcome: Err(SendError::Rejected("bloqueado".into())),
            calls: Arc::clone(&kick_calls),
        }));
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Twitch,
            outcome: Ok(SentMessage {
                id: Some(MessageId::new("tw-1")),
            }),
            calls: Arc::clone(&twitch_calls),
        }));

        let handle = ChatHandle::new(registry, runtime.handle().clone());
        let results = handle.send(
            &[Platform::Twitch, Platform::Kick, Platform::Twitch],
            "  hola chat  ",
        );

        assert_eq!(kick_calls.load(Ordering::SeqCst), 1);
        assert_eq!(twitch_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            results,
            vec![
                SendResult {
                    platform: Platform::Twitch,
                    outcome: Ok(SentMessage {
                        id: Some(MessageId::new("tw-1")),
                    }),
                },
                SendResult {
                    platform: Platform::Kick,
                    outcome: Err(SendError::Rejected("bloqueado".into())),
                },
            ]
        );
    }

    #[test]
    fn valida_el_texto_antes_de_llamar_a_los_senders() {
        let runtime = Builder::new_current_thread().build().unwrap();
        let registry = SenderRegistry::default();
        let calls = Arc::new(AtomicUsize::new(0));
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Kick,
            outcome: Ok(SentMessage { id: None }),
            calls: Arc::clone(&calls),
        }));
        let handle = ChatHandle::new(registry, runtime.handle().clone());
        let results = handle.send(&[Platform::Kick], "   ");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            results,
            vec![SendResult {
                platform: Platform::Kick,
                outcome: Err(SendError::Empty),
            }]
        );
    }

    #[test]
    fn clear_sender_deja_la_plataforma_sin_sesion_de_envio() {
        let runtime = Builder::new_current_thread().build().unwrap();
        let registry = SenderRegistry::default();
        let calls = Arc::new(AtomicUsize::new(0));
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Kick,
            outcome: Ok(SentMessage { id: None }),
            calls: Arc::clone(&calls),
        }));
        registry.clear_sender(Platform::Kick);
        let handle = ChatHandle::new(registry, runtime.handle().clone());

        let results = handle.send(&[Platform::Kick], "hola");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            results,
            vec![SendResult {
                platform: Platform::Kick,
                outcome: Err(SendError::NotLoggedIn),
            }]
        );
    }

    #[test]
    fn distingue_not_logged_in_de_not_running() {
        let runtime = Builder::new_current_thread().build().unwrap();
        let registry = SenderRegistry::default();
        registry.mark_logged_out(Platform::Kick);
        let handle = ChatHandle::new(registry, runtime.handle().clone());

        let results = handle.send(&[Platform::Kick, Platform::Twitch], "hola");
        assert_eq!(
            results,
            vec![
                SendResult {
                    platform: Platform::Kick,
                    outcome: Err(SendError::NotLoggedIn),
                },
                SendResult {
                    platform: Platform::Twitch,
                    outcome: Err(SendError::NotRunning),
                },
            ]
        );
    }

    #[test]
    fn send_async_se_puede_usar_desde_una_tarea_del_runtime() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let registry = SenderRegistry::default();
        let calls = Arc::new(AtomicUsize::new(0));
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Kick,
            outcome: Ok(SentMessage {
                id: Some(MessageId::new("echo-1")),
            }),
            calls: Arc::clone(&calls),
        }));
        let handle = ChatHandle::new(registry, runtime.handle().clone());
        let results = runtime.block_on(async move {
            tokio::spawn(async move { handle.send_async(&[Platform::Kick], "hola").await })
                .await
                .unwrap()
        });
        assert!(results[0].outcome.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    fn message(id: &str, is_self: Option<bool>, text: &str) -> ChatMessage {
        ChatMessage {
            id: MessageId::new(id),
            author: User::new("yo"),
            author_id: Some("1".to_owned()),
            roles: ChatRoles::default(),
            is_self,
            text: text.to_owned(),
            emotes: Vec::new(),
            color: None,
        }
    }

    fn sent(id: Option<&str>) -> Result<SentMessage, SendError> {
        Ok(SentMessage {
            id: id.map(MessageId::new),
        })
    }

    #[test]
    fn el_eco_se_reconoce_por_el_id_y_se_consume_una_sola_vez() {
        let registry = SenderRegistry::default();
        let now = Instant::now();
        let serial = registry.expect_echo(Platform::Kick, "Muertes: 1", now);
        registry.settle_echo(serial, &sent(Some("m-7")));

        // Con el id conocido solo vale el id: el mismo texto con otro id no es el eco.
        let same_text = message("otro", Some(true), "Muertes: 1");
        assert!(!registry.consume_own_echo_at(Platform::Kick, &same_text, now));
        let echo = message("m-7", Some(true), "lo que sea");
        assert!(registry.consume_own_echo_at(Platform::Kick, &echo, now));
        assert!(!registry.consume_own_echo_at(Platform::Kick, &echo, now));
    }

    #[test]
    fn un_eco_que_llega_antes_de_terminar_el_envio_se_reconoce_por_el_texto() {
        let registry = SenderRegistry::default();
        let now = Instant::now();
        registry.expect_echo(Platform::Twitch, "  Marcador: 1 - 0 ", now);
        let early = message("m-1", Some(true), "Marcador: 1 - 0");
        assert!(registry.consume_own_echo_at(Platform::Twitch, &early, now));
    }

    #[test]
    fn el_texto_no_traga_lo_de_otra_persona_ni_lo_de_otra_plataforma() {
        let registry = SenderRegistry::default();
        let now = Instant::now();
        registry.expect_echo(Platform::Kick, "hola", now);
        let viewer = message("v-1", Some(false), "hola");
        assert!(
            !registry.consume_own_echo_at(Platform::Kick, &viewer, now),
            "una copia que escribe un espectador se lee"
        );
        let other_platform = message("m-2", Some(true), "hola");
        assert!(!registry.consume_own_echo_at(Platform::Twitch, &other_platform, now));
        let own = message("m-3", Some(true), "hola");
        assert!(registry.consume_own_echo_at(Platform::Kick, &own, now));
    }

    #[test]
    fn un_envio_fallido_no_deja_eco_y_los_ecos_caducan() {
        let registry = SenderRegistry::default();
        let now = Instant::now();
        let failed = registry.expect_echo(Platform::Kick, "no salió", now);
        registry.settle_echo(failed, &Err(SendError::Failed("sin red".to_owned())));
        let text = message("m-1", Some(true), "no salió");
        assert!(!registry.consume_own_echo_at(Platform::Kick, &text, now));

        registry.expect_echo(Platform::Kick, "tarde", now);
        let late = message("m-2", Some(true), "tarde");
        let after = now + ECHO_TTL + Duration::from_secs(1);
        assert!(!registry.consume_own_echo_at(Platform::Kick, &late, after));
    }

    #[test]
    fn se_recuerdan_pocos_ecos() {
        let registry = SenderRegistry::default();
        let now = Instant::now();
        for n in 0..MAX_ECHOES + 10 {
            registry.expect_echo(Platform::Kick, &format!("m{n}"), now);
        }
        assert_eq!(registry.echoes.lock().unwrap().entries.len(), MAX_ECHOES);
        let oldest = message("x", Some(true), "m0");
        assert!(!registry.consume_own_echo_at(Platform::Kick, &oldest, now));
        let newest = message("y", Some(true), &format!("m{}", MAX_ECHOES + 9));
        assert!(registry.consume_own_echo_at(Platform::Kick, &newest, now));
    }

    #[test]
    fn todo_lo_que_se_envia_con_el_manejador_deja_su_eco() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let registry = SenderRegistry::default();
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Twitch,
            outcome: sent(Some("t-1")),
            calls: Arc::new(AtomicUsize::new(0)),
        }));
        registry.add_sender(Arc::new(FakeSender {
            platform: Platform::Kick,
            outcome: Err(SendError::Failed("rechazado".to_owned())),
            calls: Arc::new(AtomicUsize::new(0)),
        }));
        let handle = ChatHandle::new(registry.clone(), runtime.handle().clone());
        handle.send(&[Platform::Twitch, Platform::Kick], "hola a todos");

        let twitch = message("t-1", Some(true), "otro texto");
        assert!(registry.consume_own_echo(Platform::Twitch, &twitch));
        let kick = message("k-1", Some(true), "hola a todos");
        assert!(
            !registry.consume_own_echo(Platform::Kick, &kick),
            "el envío a Kick falló: no habrá eco"
        );
    }
}
