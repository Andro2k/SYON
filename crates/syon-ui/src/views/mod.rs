//! Una vista por pantalla de la interfaz. Cada una lee su parte de `UiState` y manda órdenes al `EngineBridge`; ninguna
//! espera al engine.

pub(crate) mod chat;
pub(crate) mod chat_panel;
pub(crate) mod commands;
pub(crate) mod connect_dialog;
pub(crate) mod connections;
pub(crate) mod dashboard;
pub(crate) mod import;
mod layout;
pub(crate) mod logs;
pub(crate) mod music;
pub(crate) mod notifications;
pub(crate) mod panel;
mod playlist;
pub(crate) mod reports;
pub(crate) mod rewards;
pub(crate) mod settings;
pub(crate) mod timers;
pub(crate) mod voice;
pub(crate) mod webhooks;
pub(crate) mod welcome;
pub(crate) mod widgets;

use gpui_kit::{Div, Styled as _, div, px};

/// Huecos invisibles para el final de una cuadrícula con salto de línea cuyas tarjetas crecen con
/// `flex_1`. Ocupan las columnas libres de la última fila para que esas tarjetas no se estiren más
/// que las demás. `min_width` debe ser el mismo que el de las tarjetas.
pub(crate) fn grid_fillers(min_width: f32) -> impl Iterator<Item = Div> {
    (0..16).map(move |_| div().flex_1().min_w(px(min_width)).h(px(0.0)))
}
