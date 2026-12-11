//! Una vista por pantalla de la interfaz. Cada una lee su parte de `UiState` y manda órdenes al `EngineBridge`; ninguna
//! espera al engine.

pub(crate) mod chat;
pub(crate) mod chat_rules;
pub(crate) mod commands;
pub(crate) mod connections;
pub(crate) mod dashboard;
pub(crate) mod rewards;
pub(crate) mod settings;
