//! Avisos de la esquina superior derecha: qué eventos del bus merecen uno y con qué texto. Es lógica pura, sin GPUI:
//! `UiState` guarda los avisos pendientes y la ventana (`shell`) los recoge y los dibuja con las notificaciones de GPUI
//! Kit. El texto se resuelve al mostrar el aviso y no al crearlo, para que un cambio de idioma se vea (ADR-0040).

use crate::i18n::t;
use crate::models::WebhookRow;
use crate::notification_log::NotificationLog;
use crate::views::connections::platform_name;
use std::{collections::VecDeque, time::Instant};
use syon_app::{ChatCommand, ChatTimer, RewardMapping, VoiceEntry};
use syon_domain::{Event, EventKind, Platform};

/// Avisos que se guardan como máximo mientras la ventana no los recoge. Una ráfaga (una raid con cientos de seguidores)
/// no llena la pantalla: al pasar el límite se descarta el más antiguo.
const MAX_PENDING: usize = 8;

/// Qué tono tiene un aviso; la ventana lo traduce al color y al icono de la notificación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    /// Algo que ocurrió y conviene saber.
    Info,
    /// Algo bueno para el canal.
    Success,
    /// Algo que se quitó y no se recupera solo.
    Warning,
}

/// Qué se hizo con un comando o con una asociación de recompensa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Se creó.
    Created,
    /// Se guardaron cambios en sus datos.
    Edited,
    /// Se eliminó.
    Deleted,
    /// Se activó; solo vale para comandos.
    Enabled,
    /// Se desactivó; solo vale para comandos.
    Disabled,
}

impl Change {
    /// Tono con el que se avisa del cambio.
    pub const fn level(self) -> ToastLevel {
        match self {
            Self::Created | Self::Enabled => ToastLevel::Success,
            Self::Edited | Self::Disabled => ToastLevel::Info,
            Self::Deleted => ToastLevel::Warning,
        }
    }
}

/// Un evento del canal que merece un aviso, con lo que hace falta para escribirlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toast {
    /// Alguien empezó a seguir el canal.
    Followed {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible del seguidor.
        user: String,
    },
    /// Alguien se suscribió o renovó.
    Subscription {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible del suscriptor.
        user: String,
        /// Meses acumulados.
        months: u32,
    },
    /// Alguien regaló suscripciones.
    GiftedSubs {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible de quien regala.
        gifter: String,
        /// Cantidad regalada.
        count: u32,
    },
    /// Alguien canjeó una recompensa.
    RewardRedeemed {
        /// Plataforma del canal.
        platform: Platform,
        /// Nombre visible de quien canjea.
        user: String,
        /// Título de la recompensa.
        title: String,
    },
    /// El directo comenzó.
    StreamStarted {
        /// Plataforma del canal.
        platform: Platform,
        /// Título del directo, si la plataforma lo da y no viene vacío.
        title: Option<String>,
    },
    /// El directo terminó.
    StreamEnded {
        /// Plataforma del canal.
        platform: Platform,
    },
    /// Una plataforma se conectó.
    PlatformConnected {
        /// Plataforma que se conectó.
        platform: Platform,
    },
    /// Se creó, editó, eliminó, activó o desactivó un comando del chat.
    CommandChanged {
        /// Nombre principal del comando.
        name: String,
        /// Qué se hizo.
        change: Change,
    },
    /// La búsqueda del arranque encontró una versión nueva.
    UpdateAvailable {
        /// La versión nueva.
        version: String,
    },
    /// Se pulsó «Actualizar»: se está bajando el instalador.
    Updating,
    /// La actualización falló antes de abrir el instalador.
    UpdateFailed {
        /// Por qué.
        error: String,
    },
    /// Se creó, editó o eliminó la asociación de una recompensa con su medio.
    RewardChanged {
        /// Plataforma de la recompensa.
        platform: Platform,
        /// Título de la recompensa.
        title: String,
        /// Qué se hizo.
        change: Change,
    },
    /// Se creó, editó, eliminó, activó o desactivó un destino de los webhooks salientes.
    WebhookChanged {
        /// Nombre que le puso la persona.
        name: String,
        /// Qué se hizo.
        change: Change,
    },
    /// Terminó el envío de prueba a un destino de los webhooks.
    WebhookTested {
        /// Nombre del destino.
        name: String,
        /// `true` si el destino respondió con un 2xx.
        ok: bool,
    },
    /// Se creó, editó, eliminó, activó o desactivó un temporizador del chat.
    TimerChanged {
        /// Nombre del temporizador.
        name: String,
        /// Qué se hizo.
        change: Change,
    },
    /// Una orden de música terminó; el texto ya viene en el idioma activo.
    Music {
        /// `true` si salió bien.
        ok: bool,
        /// Qué pasó, en una línea.
        text: String,
    },
    /// Se terminó de descargar una voz.
    VoiceDownloaded {
        /// Nombre corto de la voz.
        name: String,
    },
    /// Se borró una voz descargada.
    VoiceRemoved {
        /// Nombre corto de la voz.
        name: String,
    },
    /// Falló una orden de voz.
    VoiceFailed {
        /// Por qué.
        error: String,
    },
    /// Una plataforma se desconectó.
    PlatformDisconnected {
        /// Plataforma que se desconectó.
        platform: Platform,
    },
    /// No se pudo crear o cambiar una recompensa en su plataforma.
    RewardSaveFailed {
        /// Por qué.
        error: String,
    },
    /// Un mensaje del chat no salió hacia una plataforma.
    ChatNotSent {
        /// Plataforma a la que no llegó.
        platform: Platform,
        /// Por qué.
        reason: String,
    },
    /// Se intentó enviar un mensaje sin ninguna plataforma conectada.
    ChatNoPlatform,
    /// No se pudo ni lanzar el envío de un mensaje del chat.
    ChatSendFailed {
        /// Por qué.
        error: String,
    },
    /// No se pudo guardar o releer `settings.toml`.
    SettingsFailed {
        /// Por qué.
        error: String,
    },
    /// No se pudo leer, contar o aplicar un respaldo de MiniKick.
    ImportFailed {
        /// Por qué.
        error: String,
    },
    /// Falló una orden sobre las asociaciones de recompensas.
    RewardsFailed {
        /// Por qué.
        error: String,
    },
    /// Falló una orden sobre los webhooks.
    WebhookFailed {
        /// Por qué.
        error: String,
    },
    /// Se copió al portapapeles una línea del registro.
    LogCopied,
    /// Se envió un reporte.
    ReportSent,
    /// Se guardó el `.zip` de un reporte.
    ReportSaved {
        /// Nombre del archivo.
        name: String,
    },
    /// Falló el envío o el guardado de un reporte.
    ReportFailed {
        /// Por qué.
        error: String,
    },
}

impl Toast {
    /// El aviso que merece `event`, o `None` si no merece ninguno. El chat no avisa: ya se ve en su pantalla y
    /// llenaría la esquina.
    pub fn from_event(event: &Event) -> Option<Self> {
        let platform = event.platform;
        match &event.kind {
            EventKind::Followed { user } => Some(Self::Followed {
                platform,
                user: user.name.clone(),
            }),
            EventKind::Subscription { user, months } => Some(Self::Subscription {
                platform,
                user: user.name.clone(),
                months: *months,
            }),
            EventKind::GiftedSubs { gifter, count } => Some(Self::GiftedSubs {
                platform,
                gifter: gifter.name.clone(),
                count: *count,
            }),
            EventKind::RewardRedeemed { user, title, .. } => Some(Self::RewardRedeemed {
                platform,
                user: user.name.clone(),
                title: title.clone(),
            }),
            EventKind::StreamStarted { title } => Some(Self::StreamStarted {
                platform,
                title: title
                    .as_ref()
                    .filter(|title| !title.trim().is_empty())
                    .cloned(),
            }),
            EventKind::StreamEnded => Some(Self::StreamEnded { platform }),
            _ => None,
        }
    }

    /// Tono del aviso.
    pub const fn level(&self) -> ToastLevel {
        match self {
            Self::Followed { .. }
            | Self::StreamEnded { .. }
            | Self::UpdateAvailable { .. }
            | Self::Updating
            | Self::PlatformDisconnected { .. }
            | Self::LogCopied => ToastLevel::Info,
            Self::UpdateFailed { .. }
            | Self::VoiceRemoved { .. }
            | Self::VoiceFailed { .. }
            | Self::RewardSaveFailed { .. }
            | Self::ReportFailed { .. }
            | Self::ChatNotSent { .. }
            | Self::ChatNoPlatform
            | Self::ChatSendFailed { .. }
            | Self::SettingsFailed { .. }
            | Self::ImportFailed { .. }
            | Self::RewardsFailed { .. }
            | Self::WebhookFailed { .. } => ToastLevel::Warning,
            Self::Subscription { .. }
            | Self::GiftedSubs { .. }
            | Self::RewardRedeemed { .. }
            | Self::StreamStarted { .. }
            | Self::PlatformConnected { .. }
            | Self::VoiceDownloaded { .. }
            | Self::ReportSent
            | Self::ReportSaved { .. } => ToastLevel::Success,
            Self::WebhookTested { ok, .. } | Self::Music { ok, .. } => {
                if *ok {
                    ToastLevel::Success
                } else {
                    ToastLevel::Warning
                }
            }
            Self::CommandChanged { change, .. }
            | Self::RewardChanged { change, .. }
            | Self::WebhookChanged { change, .. }
            | Self::TimerChanged { change, .. } => change.level(),
        }
    }

    /// Título del aviso, en el idioma activo.
    pub fn title(&self) -> String {
        match self {
            Self::Followed { .. } => t!("toast-followed-title"),
            Self::Subscription { .. } => t!("toast-subscription-title"),
            Self::GiftedSubs { .. } => t!("toast-gifted-title"),
            Self::RewardRedeemed { .. } => t!("toast-reward-title"),
            Self::StreamStarted { .. } => t!("toast-stream-started-title"),
            Self::StreamEnded { .. } => t!("toast-stream-ended-title"),
            Self::PlatformConnected { .. } => t!("toast-connected-title"),
            Self::UpdateAvailable { .. } => t!("toast-update-title"),
            Self::Updating => t!("toast-updating-title"),
            Self::UpdateFailed { .. } => t!("toast-update-failed-title"),
            Self::WebhookChanged { change, .. } => match change {
                Change::Created => t!("toast-webhook-created-title"),
                Change::Edited => t!("toast-webhook-edited-title"),
                Change::Deleted => t!("toast-webhook-deleted-title"),
                Change::Enabled => t!("toast-webhook-enabled-title"),
                Change::Disabled => t!("toast-webhook-disabled-title"),
            },
            Self::WebhookTested { ok: true, .. } => t!("toast-webhook-test-ok-title"),
            Self::WebhookTested { ok: false, .. } => t!("toast-webhook-test-failed-title"),
            Self::TimerChanged { change, .. } => match change {
                Change::Created => t!("toast-timer-created-title"),
                Change::Edited => t!("toast-timer-edited-title"),
                Change::Deleted => t!("toast-timer-deleted-title"),
                Change::Enabled => t!("toast-timer-enabled-title"),
                Change::Disabled => t!("toast-timer-disabled-title"),
            },
            Self::Music { ok: true, .. } => t!("toast-music-title"),
            Self::Music { ok: false, .. } => t!("toast-music-failed-title"),
            Self::VoiceDownloaded { .. } => t!("toast-voice-downloaded-title"),
            Self::VoiceRemoved { .. } => t!("toast-voice-removed-title"),
            Self::VoiceFailed { .. } => t!("toast-voice-failed-title"),
            Self::PlatformDisconnected { .. } => t!("toast-disconnected-title"),
            Self::RewardSaveFailed { .. } => t!("toast-reward-save-failed-title"),
            Self::ChatNotSent { .. } => t!("toast-chat-not-sent-title"),
            Self::ChatNoPlatform => t!("toast-chat-no-platform-title"),
            Self::ChatSendFailed { .. } => t!("toast-chat-send-failed-title"),
            Self::SettingsFailed { .. } => t!("toast-settings-failed-title"),
            Self::ImportFailed { .. } => t!("toast-import-failed-title"),
            Self::RewardsFailed { .. } => t!("toast-rewards-failed-title"),
            Self::WebhookFailed { .. } => t!("toast-webhook-failed-title"),
            Self::LogCopied => t!("toast-log-copied-title"),
            Self::ReportSent => t!("toast-report-sent-title"),
            Self::ReportSaved { .. } => t!("toast-report-saved-title"),
            Self::ReportFailed { .. } => t!("toast-report-failed-title"),
            Self::CommandChanged { change, .. } => match change {
                Change::Created => t!("toast-command-created-title"),
                Change::Edited => t!("toast-command-edited-title"),
                Change::Deleted => t!("toast-command-deleted-title"),
                Change::Enabled => t!("toast-command-enabled-title"),
                Change::Disabled => t!("toast-command-disabled-title"),
            },
            Self::RewardChanged { change, .. } => match change {
                Change::Created => t!("toast-mapping-created-title"),
                Change::Deleted => t!("toast-mapping-deleted-title"),
                // Una asociación no se activa ni se desactiva: esas dos son de los comandos.
                Change::Edited | Change::Enabled | Change::Disabled => {
                    t!("toast-mapping-edited-title")
                }
            },
        }
    }

    /// Texto del aviso, en el idioma activo.
    pub fn message(&self) -> String {
        match self {
            Self::Followed { platform, user } => t!(
                "toast-followed-message",
                user = user,
                platform = platform_name(*platform)
            ),
            Self::Subscription {
                platform,
                user,
                months,
            } => t!(
                "toast-subscription-message",
                user = user,
                months = *months,
                platform = platform_name(*platform)
            ),
            Self::GiftedSubs {
                platform,
                gifter,
                count,
            } => t!(
                "toast-gifted-message",
                gifter = gifter,
                count = *count,
                platform = platform_name(*platform)
            ),
            Self::RewardRedeemed {
                platform,
                user,
                title,
            } => t!(
                "toast-reward-message",
                user = user,
                title = title,
                platform = platform_name(*platform)
            ),
            Self::StreamStarted {
                platform,
                title: Some(title),
            } => t!(
                "toast-stream-started-titled",
                platform = platform_name(*platform),
                title = title
            ),
            Self::StreamStarted {
                platform,
                title: None,
            } => t!(
                "toast-stream-started-message",
                platform = platform_name(*platform)
            ),
            Self::StreamEnded { platform } => {
                t!(
                    "toast-stream-ended-message",
                    platform = platform_name(*platform)
                )
            }
            Self::PlatformConnected { platform } => {
                t!(
                    "toast-connected-message",
                    platform = platform_name(*platform)
                )
            }
            Self::UpdateAvailable { version } => t!("toast-update-message", version = version),
            Self::Updating => t!("toast-updating-message"),
            Self::UpdateFailed { error } => t!("toast-update-failed-message", error = error),
            Self::WebhookChanged { name, change } => match change {
                Change::Created => t!("toast-webhook-created-message", name = name),
                Change::Edited => t!("toast-webhook-edited-message", name = name),
                Change::Deleted => t!("toast-webhook-deleted-message", name = name),
                Change::Enabled => t!("toast-webhook-enabled-message", name = name),
                Change::Disabled => t!("toast-webhook-disabled-message", name = name),
            },
            Self::WebhookTested { name, ok: true } => {
                t!("toast-webhook-test-ok-message", name = name)
            }
            Self::WebhookTested { name, ok: false } => {
                t!("toast-webhook-test-failed-message", name = name)
            }
            Self::TimerChanged { name, change } => match change {
                Change::Created => t!("toast-timer-created-message", name = name),
                Change::Edited => t!("toast-timer-edited-message", name = name),
                Change::Deleted => t!("toast-timer-deleted-message", name = name),
                Change::Enabled => t!("toast-timer-enabled-message", name = name),
                Change::Disabled => t!("toast-timer-disabled-message", name = name),
            },
            Self::Music { text, .. } => text.clone(),
            Self::VoiceDownloaded { name } => t!("toast-voice-downloaded-message", name = name),
            Self::VoiceRemoved { name } => t!("toast-voice-removed-message", name = name),
            Self::VoiceFailed { error } => t!("toast-voice-failed-message", error = error),
            Self::PlatformDisconnected { platform } => t!(
                "toast-disconnected-message",
                platform = platform_name(*platform)
            ),
            Self::RewardSaveFailed { error } => {
                t!("toast-reward-save-failed-message", error = error)
            }
            Self::ChatNotSent { platform, reason } => t!(
                "toast-chat-not-sent-message",
                platform = platform_name(*platform),
                reason = reason
            ),
            Self::ChatNoPlatform => t!("toast-chat-no-platform-message"),
            Self::ChatSendFailed { error } => t!("toast-chat-send-failed-message", error = error),
            Self::SettingsFailed { error } => t!("toast-settings-failed-message", error = error),
            Self::ImportFailed { error } => t!("toast-import-failed-message", error = error),
            Self::RewardsFailed { error } => t!("toast-rewards-failed-message", error = error),
            Self::WebhookFailed { error } => t!("toast-webhook-failed-message", error = error),
            Self::LogCopied => t!("toast-log-copied-message"),
            Self::ReportSent => t!("toast-report-sent-message"),
            Self::ReportSaved { name } => t!("toast-report-saved-message", name = name),
            Self::ReportFailed { error } => t!("toast-report-failed-message", error = error),
            Self::CommandChanged { name, change } => match change {
                Change::Created => t!("toast-command-created-message", name = name),
                Change::Edited => t!("toast-command-edited-message", name = name),
                Change::Deleted => t!("toast-command-deleted-message", name = name),
                Change::Enabled => t!("toast-command-enabled-message", name = name),
                Change::Disabled => t!("toast-command-disabled-message", name = name),
            },
            Self::RewardChanged {
                platform,
                title,
                change,
            } => match change {
                Change::Created => t!(
                    "toast-mapping-created-message",
                    title = title,
                    platform = platform_name(*platform)
                ),
                Change::Deleted => t!(
                    "toast-mapping-deleted-message",
                    title = title,
                    platform = platform_name(*platform)
                ),
                Change::Edited | Change::Enabled | Change::Disabled => t!(
                    "toast-mapping-edited-message",
                    title = title,
                    platform = platform_name(*platform)
                ),
            },
        }
    }
}

/// Avisos que esperan a que la ventana los recoja. Acotada: si la ventana tarda, se pierden los más antiguos. Cada
/// aviso que entra también queda en el historial de notificaciones, que no se vacía al recogerlos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToastQueue {
    pending: VecDeque<Toast>,
    log: NotificationLog,
}

impl ToastQueue {
    /// Deja un aviso en espera y en el historial; con la cola llena descarta el más antiguo de la cola.
    pub fn push(&mut self, toast: Toast) {
        self.log.record(toast.clone(), Instant::now());
        if self.pending.len() == MAX_PENDING {
            self.pending.pop_front();
        }
        self.pending.push_back(toast);
    }

    /// Deja varios avisos en espera, en orden; con la cola llena descarta los más antiguos.
    pub fn push_all(&mut self, toasts: impl IntoIterator<Item = Toast>) {
        for toast in toasts {
            self.push(toast);
        }
    }

    /// Entrega los avisos en espera, del más antiguo al más nuevo, y deja la cola vacía.
    pub fn take(&mut self) -> Vec<Toast> {
        self.pending.drain(..).collect()
    }

    /// `true` si no hay ningún aviso esperando.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// El historial de notificaciones: todo lo que avisó la ventana, aunque ya se haya cerrado el aviso.
    pub fn log(&self) -> &NotificationLog {
        &self.log
    }

    /// Borra una notificación del historial; `false` si ya no estaba.
    pub fn dismiss(&mut self, id: u64) -> bool {
        self.log.remove(id)
    }

    /// Borra todo el historial y dice cuántas había.
    pub fn clear_log(&mut self) -> usize {
        self.log.clear()
    }
}

/// Qué comandos se crearon, editaron, eliminaron, activaron o desactivaron entre dos listas, por nombre. Un cambio
/// que solo invierte `enabled` es una activación o una desactivación; cualquier otro, una edición. Renombrar un
/// comando cuenta como eliminar el viejo y crear el nuevo.
pub fn command_changes(before: &[ChatCommand], after: &[ChatCommand]) -> Vec<Toast> {
    let mut toasts = Vec::new();
    for new in after {
        let change = match before.iter().find(|old| old.name == new.name) {
            None => Change::Created,
            Some(old) if old == new => continue,
            Some(old) if old.enabled != new.enabled && only_enabled_differs(old, new) => {
                if new.enabled {
                    Change::Enabled
                } else {
                    Change::Disabled
                }
            }
            Some(_) => Change::Edited,
        };
        toasts.push(Toast::CommandChanged {
            name: new.name.clone(),
            change,
        });
    }
    for old in before {
        if !after.iter().any(|new| new.name == old.name) {
            toasts.push(Toast::CommandChanged {
                name: old.name.clone(),
                change: Change::Deleted,
            });
        }
    }
    toasts
}

/// `true` si `old` y `new` solo se distinguen en `enabled`.
fn only_enabled_differs(old: &ChatCommand, new: &ChatCommand) -> bool {
    let mut same = old.clone();
    same.enabled = new.enabled;
    same == *new
}

/// Qué asociaciones de recompensa se crearon, editaron o eliminaron entre dos listas, por plataforma y título.
pub fn mapping_changes(before: &[RewardMapping], after: &[RewardMapping]) -> Vec<Toast> {
    let toast = |mapping: &RewardMapping, change| Toast::RewardChanged {
        platform: mapping.key().platform(),
        title: mapping.key().title().to_owned(),
        change,
    };
    let mut toasts = Vec::new();
    for new in after {
        match before.iter().find(|old| old.key() == new.key()) {
            None => toasts.push(toast(new, Change::Created)),
            Some(old) if old != new => toasts.push(toast(new, Change::Edited)),
            Some(_) => {}
        }
    }
    for old in before {
        if !after.iter().any(|new| new.key() == old.key()) {
            toasts.push(toast(old, Change::Deleted));
        }
    }
    toasts
}

/// Qué destinos de webhooks se crearon, editaron, eliminaron, activaron o desactivaron entre dos listas, por
/// identificador. Un cambio que solo invierte el interruptor es una activación o una desactivación; cualquier otro,
/// una edición.
pub fn webhook_changes(before: &[WebhookRow], after: &[WebhookRow]) -> Vec<Toast> {
    toggle_changes(
        before,
        after,
        |row: &WebhookRow| row.id.as_str(),
        |row: &WebhookRow| row.name.as_str(),
        |row: &WebhookRow| row.enabled,
        |row: &mut WebhookRow, enabled| row.enabled = enabled,
        |name, change| Toast::WebhookChanged { name, change },
    )
}

/// Qué temporizadores se crearon, editaron, eliminaron, activaron o desactivaron entre dos listas, por nombre.
/// Funciona igual que [`command_changes`].
pub fn timer_changes(before: &[ChatTimer], after: &[ChatTimer]) -> Vec<Toast> {
    toggle_changes(
        before,
        after,
        |timer: &ChatTimer| timer.name.as_str(),
        |timer: &ChatTimer| timer.name.as_str(),
        |timer: &ChatTimer| timer.enabled,
        |timer: &mut ChatTimer, enabled| timer.enabled = enabled,
        |name, change| Toast::TimerChanged { name, change },
    )
}

/// Qué voces descargables se bajaron o se borraron entre dos lecturas. Las del modelo vienen siempre instaladas y no
/// cuentan.
pub fn voice_changes(before: &[VoiceEntry], after: &[VoiceEntry]) -> Vec<Toast> {
    after
        .iter()
        .filter(|voice| !voice.built_in)
        .filter_map(|voice| {
            let old = before.iter().find(|old| old.id == voice.id)?;
            match (old.installed, voice.installed) {
                (false, true) => Some(Toast::VoiceDownloaded {
                    name: voice.name.clone(),
                }),
                (true, false) => Some(Toast::VoiceRemoved {
                    name: voice.name.clone(),
                }),
                _ => None,
            }
        })
        .collect()
}

/// Compara dos listas de elementos con interruptor: `key` los identifica, `label` es lo que se enseña, `enabled` y
/// `set_enabled` leen y cambian el interruptor, y `toast` arma el aviso.
fn toggle_changes<T: Clone + PartialEq>(
    before: &[T],
    after: &[T],
    key: impl Fn(&T) -> &str,
    label: impl Fn(&T) -> &str,
    enabled: impl Fn(&T) -> bool,
    set_enabled: impl Fn(&mut T, bool),
    toast: impl Fn(String, Change) -> Toast,
) -> Vec<Toast> {
    let only_toggled = |old: &T, new: &T| {
        let mut same = old.clone();
        set_enabled(&mut same, enabled(new));
        same == *new
    };
    let mut toasts = Vec::new();
    for new in after {
        let change = match before.iter().find(|old| key(old) == key(new)) {
            None => Change::Created,
            Some(old) if old == new => continue,
            Some(old) if enabled(old) != enabled(new) && only_toggled(old, new) => {
                if enabled(new) {
                    Change::Enabled
                } else {
                    Change::Disabled
                }
            }
            Some(_) => Change::Edited,
        };
        toasts.push(toast(label(new).to_owned(), change));
    }
    for old in before {
        if !after.iter().any(|new| key(new) == key(old)) {
            toasts.push(toast(label(old).to_owned(), Change::Deleted));
        }
    }
    toasts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use syon_app::{RewardDisplay, RewardKey};
    use syon_domain::{ChatMessage, ChatRoles, MessageId, Timestamp, User};

    fn command(name: &str, enabled: bool) -> ChatCommand {
        ChatCommand {
            name: name.to_owned(),
            aliases: Vec::new(),
            response: "hola".to_owned(),
            enabled,
            platforms: Vec::new(),
            allowed_roles: Vec::new(),
            pattern: None,
            cooldown_seconds: 5,
        }
    }

    fn mapping(platform: Platform, title: &str, media: &str) -> RewardMapping {
        RewardMapping::new(
            RewardKey::new(platform, title).expect("título válido"),
            PathBuf::from(media),
            RewardDisplay::default(),
        )
        .expect("asociación válida")
    }

    fn command_toast(name: &str, change: Change) -> Toast {
        Toast::CommandChanged {
            name: name.to_owned(),
            change,
        }
    }

    fn reward_toast(title: &str, change: Change) -> Toast {
        Toast::RewardChanged {
            platform: Platform::Kick,
            title: title.to_owned(),
            change,
        }
    }

    fn event(kind: EventKind) -> Event {
        Event {
            platform: Platform::Twitch,
            received_at: Timestamp::from_unix_ms(1),
            kind,
        }
    }

    fn followed(user: &str) -> Toast {
        Toast::Followed {
            platform: Platform::Kick,
            user: user.to_owned(),
        }
    }

    #[test]
    fn los_eventos_del_canal_se_convierten_en_aviso() {
        let followed = Toast::from_event(&event(EventKind::Followed {
            user: User::new("ana"),
        }));
        assert_eq!(
            followed,
            Some(Toast::Followed {
                platform: Platform::Twitch,
                user: "ana".to_owned()
            })
        );
        let sub = Toast::from_event(&event(EventKind::Subscription {
            user: User::new("luis"),
            months: 3,
        }));
        assert_eq!(
            sub,
            Some(Toast::Subscription {
                platform: Platform::Twitch,
                user: "luis".to_owned(),
                months: 3
            })
        );
        let gift = Toast::from_event(&event(EventKind::GiftedSubs {
            gifter: User::new("eva"),
            count: 5,
        }));
        assert_eq!(
            gift,
            Some(Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 5
            })
        );
        let reward = Toast::from_event(&event(EventKind::RewardRedeemed {
            user: User::new("noa"),
            title: "Hidratarse".to_owned(),
            input: Some("ya".to_owned()),
        }));
        assert_eq!(
            reward,
            Some(Toast::RewardRedeemed {
                platform: Platform::Twitch,
                user: "noa".to_owned(),
                title: "Hidratarse".to_owned()
            })
        );
        assert_eq!(
            Toast::from_event(&event(EventKind::StreamEnded)),
            Some(Toast::StreamEnded {
                platform: Platform::Twitch
            })
        );
    }

    #[test]
    fn el_titulo_del_directo_vacio_no_cuenta() {
        let blank = Toast::from_event(&event(EventKind::StreamStarted {
            title: Some("   ".to_owned()),
        }));
        assert_eq!(
            blank,
            Some(Toast::StreamStarted {
                platform: Platform::Twitch,
                title: None
            })
        );
        let titled = Toast::from_event(&event(EventKind::StreamStarted {
            title: Some("Rust en directo".to_owned()),
        }));
        assert_eq!(
            titled,
            Some(Toast::StreamStarted {
                platform: Platform::Twitch,
                title: Some("Rust en directo".to_owned())
            })
        );
    }

    #[test]
    fn el_chat_y_lo_que_no_es_del_canal_no_avisan() {
        let chat = EventKind::Chat(ChatMessage {
            id: MessageId::new("1"),
            author: User::new("ana"),
            author_id: None,
            roles: ChatRoles::default(),
            is_self: None,
            text: "hola".to_owned(),
            emotes: Vec::new(),
            color: None,
        });
        assert_eq!(Toast::from_event(&event(chat)), None);
        assert_eq!(Toast::from_event(&event(EventKind::PollDeleted)), None);
        let followers = EventKind::FollowersUpdated { count: 10 };
        assert_eq!(Toast::from_event(&event(followers)), None);
    }

    #[test]
    fn todos_los_avisos_tienen_titulo_y_texto_en_el_idioma_activo() {
        let toasts = [
            followed("ana"),
            Toast::Subscription {
                platform: Platform::Kick,
                user: "luis".to_owned(),
                months: 1,
            },
            Toast::Subscription {
                platform: Platform::Kick,
                user: "luis".to_owned(),
                months: 6,
            },
            Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 1,
            },
            Toast::GiftedSubs {
                platform: Platform::Twitch,
                gifter: "eva".to_owned(),
                count: 10,
            },
            Toast::RewardRedeemed {
                platform: Platform::Kick,
                user: "noa".to_owned(),
                title: "Hidratarse".to_owned(),
            },
            Toast::StreamStarted {
                platform: Platform::Kick,
                title: Some("Rust".to_owned()),
            },
            Toast::StreamStarted {
                platform: Platform::Kick,
                title: None,
            },
            Toast::StreamEnded {
                platform: Platform::Twitch,
            },
            Toast::PlatformConnected {
                platform: Platform::Kick,
            },
            command_toast("!hola", Change::Created),
            command_toast("!hola", Change::Edited),
            command_toast("!hola", Change::Deleted),
            command_toast("!hola", Change::Enabled),
            command_toast("!hola", Change::Disabled),
            reward_toast("Hidratarse", Change::Created),
            reward_toast("Hidratarse", Change::Edited),
            reward_toast("Hidratarse", Change::Deleted),
        ];
        let mut toasts = toasts.to_vec();
        for change in [
            Change::Created,
            Change::Edited,
            Change::Deleted,
            Change::Enabled,
            Change::Disabled,
        ] {
            toasts.push(Toast::WebhookChanged {
                name: "Discord".to_owned(),
                change,
            });
            toasts.push(Toast::TimerChanged {
                name: "redes".to_owned(),
                change,
            });
        }
        toasts.extend([
            Toast::WebhookTested {
                name: "Discord".to_owned(),
                ok: true,
            },
            Toast::WebhookTested {
                name: "Discord".to_owned(),
                ok: false,
            },
            Toast::Music {
                ok: true,
                text: "Playlist lista".to_owned(),
            },
            Toast::Music {
                ok: false,
                text: "No hay música".to_owned(),
            },
            Toast::VoiceDownloaded {
                name: "P01".to_owned(),
            },
            Toast::VoiceRemoved {
                name: "P01".to_owned(),
            },
            Toast::VoiceFailed {
                error: "sin red".to_owned(),
            },
            Toast::PlatformDisconnected {
                platform: Platform::Twitch,
            },
            Toast::RewardSaveFailed {
                error: "rechazada".to_owned(),
            },
            Toast::ChatNotSent {
                platform: Platform::Kick,
                reason: "sin sesión".to_owned(),
            },
            Toast::ChatNoPlatform,
            Toast::ChatSendFailed {
                error: "x".to_owned(),
            },
            Toast::SettingsFailed {
                error: "x".to_owned(),
            },
            Toast::ImportFailed {
                error: "x".to_owned(),
            },
            Toast::RewardsFailed {
                error: "x".to_owned(),
            },
            Toast::WebhookFailed {
                error: "x".to_owned(),
            },
            Toast::LogCopied,
            Toast::ReportSent,
            Toast::ReportSaved {
                name: "syon-reporte.zip".to_owned(),
            },
            Toast::ReportFailed {
                error: "sin red".to_owned(),
            },
        ]);
        for toast in toasts {
            // Una clave que falta se devuelve a sí misma: todas empiezan por `toast-`.
            assert!(!toast.title().starts_with("toast-"), "{toast:?}");
            assert!(!toast.message().starts_with("toast-"), "{toast:?}");
        }
    }

    #[test]
    fn el_texto_lleva_el_nombre_y_la_plataforma() {
        let message = followed("ana").message();
        assert!(message.contains("ana"), "{message}");
        assert!(message.contains("Kick"), "{message}");
        let months = Toast::Subscription {
            platform: Platform::Kick,
            user: "luis".to_owned(),
            months: 6,
        }
        .message();
        assert!(months.contains('6'), "{months}");
    }

    #[test]
    fn la_cola_entrega_en_orden_y_se_vacia() {
        let mut queue = ToastQueue::default();
        assert!(queue.is_empty());
        queue.push(followed("a"));
        queue.push(followed("b"));
        assert_eq!(queue.take(), [followed("a"), followed("b")]);
        assert!(queue.is_empty());
        assert!(queue.take().is_empty());
    }

    #[test]
    fn recoger_los_avisos_no_vacia_el_historial() {
        let mut queue = ToastQueue::default();
        queue.push(Toast::Updating);
        queue.push(Toast::StreamEnded {
            platform: Platform::Kick,
        });
        assert_eq!(queue.take().len(), 2);
        assert!(queue.is_empty());
        assert_eq!(queue.log().len(), 2, "siguen en el historial");
    }

    #[test]
    fn el_historial_se_borra_de_uno_en_uno_y_entero_sin_tocar_la_cola() {
        let mut queue = ToastQueue::default();
        queue.push_all([Toast::Updating, Toast::Updating, Toast::Updating]);
        let newest = queue.log().newest_first().next().map(|entry| entry.id);
        assert!(queue.dismiss(newest.expect("hay avisos")));
        assert_eq!(queue.log().len(), 2);
        assert_eq!(queue.clear_log(), 2);
        assert!(queue.log().is_empty());
        assert_eq!(queue.take().len(), 3, "la cola de la ventana sigue igual");
    }

    #[test]
    fn la_cola_llena_descarta_el_aviso_mas_antiguo() {
        let mut queue = ToastQueue::default();
        for n in 0..MAX_PENDING + 3 {
            queue.push(followed(&n.to_string()));
        }
        let taken = queue.take();
        assert_eq!(taken.len(), MAX_PENDING);
        assert_eq!(taken.first(), Some(&followed("3")));
        assert_eq!(
            taken.last(),
            Some(&followed(&(MAX_PENDING + 2).to_string()))
        );
    }

    #[test]
    fn los_comandos_nuevos_editados_y_eliminados_avisan() {
        let before = [command("!a", true), command("!b", true)];
        let mut edited = command("!a", true);
        edited.response = "adiós".to_owned();
        let after = [edited, command("!c", true)];
        assert_eq!(
            command_changes(&before, &after),
            [
                command_toast("!a", Change::Edited),
                command_toast("!c", Change::Created),
                command_toast("!b", Change::Deleted),
            ]
        );
    }

    #[test]
    fn activar_o_desactivar_un_comando_avisa_como_tal() {
        let on = [command("!a", true)];
        let off = [command("!a", false)];
        assert_eq!(
            command_changes(&on, &off),
            [command_toast("!a", Change::Disabled)]
        );
        assert_eq!(
            command_changes(&off, &on),
            [command_toast("!a", Change::Enabled)]
        );
        // Si además cambia otra cosa, es una edición.
        let mut both = command("!a", false);
        both.response = "otra".to_owned();
        assert_eq!(
            command_changes(&on, &[both]),
            [command_toast("!a", Change::Edited)]
        );
    }

    #[test]
    fn sin_cambios_en_los_comandos_no_hay_avisos() {
        let commands = [command("!a", true), command("!b", false)];
        assert!(command_changes(&commands, &commands).is_empty());
        assert!(command_changes(&[], &[]).is_empty());
    }

    #[test]
    fn las_asociaciones_nuevas_editadas_y_eliminadas_avisan() {
        let before = [
            mapping(Platform::Kick, "Uno", "a.png"),
            mapping(Platform::Kick, "Dos", "b.png"),
        ];
        let after = [
            mapping(Platform::Kick, "Uno", "otra.png"),
            mapping(Platform::Kick, "Tres", "c.png"),
        ];
        assert_eq!(
            mapping_changes(&before, &after),
            [
                reward_toast("Uno", Change::Edited),
                reward_toast("Tres", Change::Created),
                reward_toast("Dos", Change::Deleted),
            ]
        );
        assert!(mapping_changes(&before, &before).is_empty());
    }

    #[test]
    fn el_mismo_titulo_en_otra_plataforma_es_otra_asociacion() {
        let kick = [mapping(Platform::Kick, "Uno", "a.png")];
        let twitch = [mapping(Platform::Twitch, "Uno", "a.png")];
        assert_eq!(
            mapping_changes(&kick, &twitch),
            [
                Toast::RewardChanged {
                    platform: Platform::Twitch,
                    title: "Uno".to_owned(),
                    change: Change::Created
                },
                reward_toast("Uno", Change::Deleted),
            ]
        );
    }

    #[test]
    fn borrar_avisa_con_tono_de_advertencia() {
        assert_eq!(Change::Deleted.level(), ToastLevel::Warning);
        assert_eq!(Change::Created.level(), ToastLevel::Success);
        assert_eq!(Change::Enabled.level(), ToastLevel::Success);
        assert_eq!(Change::Disabled.level(), ToastLevel::Info);
        assert_eq!(Change::Edited.level(), ToastLevel::Info);
    }

    fn webhook(id: &str, name: &str, enabled: bool) -> WebhookRow {
        WebhookRow {
            id: id.to_owned(),
            name: name.to_owned(),
            host: "discord.com".to_owned(),
            https: true,
            format: syon_app::WebhookFormat::Generic,
            events: Vec::new(),
            platforms: Vec::new(),
            signed: false,
            enabled,
        }
    }

    fn timer(name: &str, enabled: bool) -> ChatTimer {
        let mut timer = ChatTimer::new(name);
        timer.messages = vec!["hola".to_owned()];
        timer.enabled = enabled;
        timer
    }

    fn voice(id: u32, built_in: bool, installed: bool) -> VoiceEntry {
        VoiceEntry {
            id,
            name: format!("V{id}"),
            gender: syon_app::VoiceGender::Female,
            age: None,
            built_in,
            installed,
        }
    }

    #[test]
    fn los_webhooks_avisan_de_crear_editar_activar_desactivar_y_eliminar() {
        let before = [webhook("a", "Uno", true), webhook("b", "Dos", true)];
        let mut renamed = webhook("a", "Uno bis", true);
        renamed.signed = true;
        let after = [
            renamed,
            webhook("b", "Dos", false),
            webhook("c", "Tres", true),
        ];
        let changed = |name: &str, change| Toast::WebhookChanged {
            name: name.to_owned(),
            change,
        };
        assert_eq!(
            webhook_changes(&before, &after),
            [
                changed("Uno bis", Change::Edited),
                changed("Dos", Change::Disabled),
                changed("Tres", Change::Created),
            ]
        );
        assert_eq!(
            webhook_changes(&after, &before[..1]),
            [
                changed("Uno", Change::Edited),
                changed("Dos", Change::Deleted),
                changed("Tres", Change::Deleted),
            ]
        );
        assert!(webhook_changes(&before, &before).is_empty());
    }

    #[test]
    fn los_temporizadores_avisan_igual_que_los_comandos() {
        let before = [timer("redes", true), timer("agua", true)];
        let mut edited = timer("redes", true);
        edited.interval_minutes += 5;
        let after = [edited, timer("agua", false), timer("nuevo", true)];
        let changed = |name: &str, change| Toast::TimerChanged {
            name: name.to_owned(),
            change,
        };
        assert_eq!(
            timer_changes(&before, &after),
            [
                changed("redes", Change::Edited),
                changed("agua", Change::Disabled),
                changed("nuevo", Change::Created),
            ]
        );
        assert_eq!(
            timer_changes(&after, &[]),
            [
                changed("redes", Change::Deleted),
                changed("agua", Change::Deleted),
                changed("nuevo", Change::Deleted),
            ]
        );
    }

    #[test]
    fn las_voces_avisan_al_bajarse_o_borrarse_pero_no_las_del_modelo() {
        let before = [
            voice(1, true, true),
            voice(2, false, false),
            voice(3, false, true),
        ];
        let after = [
            voice(1, true, true),
            voice(2, false, true),
            voice(3, false, false),
        ];
        assert_eq!(
            voice_changes(&before, &after),
            [
                Toast::VoiceDownloaded {
                    name: "V2".to_owned()
                },
                Toast::VoiceRemoved {
                    name: "V3".to_owned()
                },
            ]
        );
        assert!(voice_changes(&before, &before).is_empty());
    }

    #[test]
    fn el_tono_de_los_avisos_nuevos_distingue_lo_bueno_de_lo_que_falla() {
        let tested = |ok| Toast::WebhookTested {
            name: "x".to_owned(),
            ok,
        };
        assert_eq!(tested(true).level(), ToastLevel::Success);
        assert_eq!(tested(false).level(), ToastLevel::Warning);
        let music = |ok| Toast::Music {
            ok,
            text: "x".to_owned(),
        };
        assert_eq!(music(true).level(), ToastLevel::Success);
        assert_eq!(music(false).level(), ToastLevel::Warning);
        assert_eq!(Toast::LogCopied.level(), ToastLevel::Info);
        assert_eq!(Toast::ReportSent.level(), ToastLevel::Success);
    }
}
