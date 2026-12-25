//! Controles multimedia de Windows (System Media Transport Controls): el panel de volumen, la pantalla de bloqueo y las
//! teclas multimedia enseñan y manejan lo que suena en SYON. En otros sistemas no hace nada.

#![warn(missing_docs)]

use syon_app::{MediaCommand, MediaSession};

#[cfg(windows)]
mod smtc;

/// Lo que se llama cuando alguien pulsa un control del sistema.
pub type CommandHandler = Box<dyn Fn(MediaCommand) + Send + Sync>;

/// Abre la sesión multimedia, o `None` si este sistema no la ofrece.
#[must_use]
pub fn media_session(on_command: CommandHandler) -> Option<Box<dyn MediaSession>> {
    #[cfg(windows)]
    {
        match smtc::Smtc::new(on_command) {
            Ok(session) => Some(Box::new(session)),
            Err(error) => {
                log::warn!("música: Windows no abrió los controles multimedia: {error}");
                None
            }
        }
    }
    #[cfg(not(windows))]
    {
        drop(on_command);
        None
    }
}
