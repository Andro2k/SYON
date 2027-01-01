//! Una vista por pantalla de la interfaz. Cada una lee su parte de `UiState` y manda órdenes al `EngineBridge`; ninguna
//! espera al engine.

pub(crate) mod chat;
pub(crate) mod chat_panel;
pub(crate) mod commands;
pub(crate) mod connect_dialog;
pub(crate) mod connections;
mod controls;
pub(crate) mod dashboard;
pub(crate) mod import;
mod layout;
pub(crate) mod logs;
pub(crate) mod music;
mod music_limits;
pub(crate) mod notifications;
mod obs;
mod output_device;
mod overlay_server;
pub(crate) mod panel;
mod playlist;
pub(crate) mod reports;
pub(crate) mod rewards;
pub(crate) mod settings;
pub(crate) mod timers;
pub(crate) mod voice;
mod voice_options;
pub(crate) mod webhooks;
pub(crate) mod welcome;
pub(crate) mod widgets;

use crate::{models::UiState, toasts::Toast};
use gpui_kit::{Context, Div, Entity, Styled as _, div, px};

/// Huecos invisibles para el final de una cuadrícula con salto de línea cuyas tarjetas crecen con
/// `flex_1`. Ocupan las columnas libres de la última fila para que esas tarjetas no se estiren más
/// que las demás. `min_width` debe ser el mismo que el de las tarjetas.
pub(crate) fn grid_fillers(min_width: f32) -> impl Iterator<Item = Div> {
    (0..16).map(move |_| div().flex_1().min_w(px(min_width)).h(px(0.0)))
}

/// Deja un aviso en la cola de `UiState`; el armazón lo recoge y lo enseña arriba a la derecha. Sirve a las pantallas
/// que hacen algo que el modelo no ve (copiar, enviar o guardar un reporte).
pub(crate) fn push_toast<V: 'static>(state: &Entity<UiState>, toast: Toast, cx: &mut Context<V>) {
    state.update(cx, |state, cx| {
        state.toasts.push(toast);
        cx.notify();
    });
}
