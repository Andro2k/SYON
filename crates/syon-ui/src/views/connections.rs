//! Textos y estados de las conexiones de Kick y de Twitch, compartidos por Ajustes (la página de Conexiones y el diálogo
//! de «Permitir acceso») y por la barra de estado.
//!
//! La lógica de qué texto y qué color corresponde a cada estado está en funciones puras, para probarla sin GPUI.

use crate::i18n::t;
use crate::models::{LoginState, StartState};
use syon_app::ConnectionStatus;
use syon_domain::Platform;
use syon_engine::LoginOutcome;

/// Color de la etiqueta de estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Conectada.
    Good,
    /// En camino: conectando o reintentando.
    Pending,
    /// Sin conexión.
    Idle,
}

/// Nombre de la plataforma en la interfaz.
pub(crate) const fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
        Platform::YouTube => "YouTube",
    }
}

/// Solo el texto de la etiqueta de la conexión.
pub(crate) fn status_text(status: ConnectionStatus) -> String {
    status_label(status).0
}

/// Texto y color de la etiqueta de la conexión.
pub(crate) fn status_label(status: ConnectionStatus) -> (String, Tone) {
    match status {
        ConnectionStatus::Disconnected => (t!("connections-status-disconnected"), Tone::Idle),
        ConnectionStatus::Connecting => (t!("connections-status-connecting"), Tone::Pending),
        ConnectionStatus::Connected => (t!("connections-status-connected"), Tone::Good),
        ConnectionStatus::Reconnecting { attempt } => (
            t!("connections-status-reconnecting", attempt = attempt),
            Tone::Pending,
        ),
    }
}

/// Una línea que dice cómo va el inicio de sesión.
pub(crate) fn login_label(login: &LoginState) -> String {
    match login {
        LoginState::Idle => t!("connections-login-idle"),
        LoginState::Working => t!("connections-login-working"),
        LoginState::WaitingBrowser { .. } => t!("connections-login-waiting-browser"),
        LoginState::Done(LoginOutcome::Restored) => t!("connections-login-restored"),
        LoginState::Done(LoginOutcome::Refreshed) => t!("connections-login-refreshed"),
        LoginState::Done(LoginOutcome::NewLogin) => t!("connections-login-new-login"),
        LoginState::Failed(reason) => {
            t!("connections-login-failed", reason = reason.as_str())
        }
    }
}

/// `true` mientras un inicio de sesión sigue en marcha: no se lanza otro encima.
pub(crate) const fn login_in_progress(login: &LoginState) -> bool {
    matches!(
        login,
        LoginState::Working | LoginState::WaitingBrowser { .. }
    )
}

/// Enlace que hay que abrir en el navegador, si el inicio de sesión lo espera.
pub(crate) fn browser_url(login: &LoginState) -> Option<&str> {
    match login {
        LoginState::WaitingBrowser { url } => Some(url),
        _ => None,
    }
}

/// Líneas de aviso o de error del arranque de la plataforma.
pub(crate) fn start_lines(start: &StartState) -> Vec<String> {
    match start {
        StartState::NotStarted => Vec::new(),
        StartState::Started { warnings } => warnings.clone(),
        StartState::Failed(reason) => {
            vec![t!("connections-start-failed", reason = reason.as_str())]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_estado_de_conexion_tiene_su_texto_y_su_color() {
        assert_eq!(
            status_label(ConnectionStatus::Disconnected),
            ("Desconectada".to_owned(), Tone::Idle)
        );
        assert_eq!(status_label(ConnectionStatus::Connected).1, Tone::Good);
        assert_eq!(status_label(ConnectionStatus::Connecting).1, Tone::Pending);
        let (text, tone) = status_label(ConnectionStatus::Reconnecting { attempt: 3 });
        assert!(text.contains('3'), "{text}");
        assert_eq!(tone, Tone::Pending);
    }

    #[test]
    fn solo_se_lanza_un_inicio_de_sesion_a_la_vez() {
        assert!(!login_in_progress(&LoginState::Idle));
        assert!(login_in_progress(&LoginState::Working));
        assert!(login_in_progress(&LoginState::WaitingBrowser {
            url: "https://x.test".to_owned()
        }));
        assert!(!login_in_progress(&LoginState::Done(
            LoginOutcome::NewLogin
        )));
        assert!(!login_in_progress(&LoginState::Failed("x".to_owned())));
    }

    #[test]
    fn el_enlace_del_navegador_solo_esta_mientras_se_espera() {
        let waiting = LoginState::WaitingBrowser {
            url: "https://x.test/auth".to_owned(),
        };
        assert_eq!(browser_url(&waiting), Some("https://x.test/auth"));
        assert_eq!(browser_url(&LoginState::Working), None);
        assert_eq!(browser_url(&LoginState::Done(LoginOutcome::Restored)), None);
    }

    #[test]
    fn un_inicio_de_sesion_fallido_dice_el_motivo() {
        let text = login_label(&LoginState::Failed("el navegador no respondió".to_owned()));
        assert!(text.contains("el navegador no respondió"), "{text}");
    }

    #[test]
    fn el_arranque_muestra_avisos_y_fallos() {
        assert!(start_lines(&StartState::NotStarted).is_empty());
        let warnings = StartState::Started {
            warnings: vec!["sin emotes".to_owned()],
        };
        assert_eq!(start_lines(&warnings), ["sin emotes"]);
        let failed = start_lines(&StartState::Failed("sin red".to_owned()));
        assert_eq!(failed.len(), 1);
        assert!(failed[0].contains("sin red"));
    }
}
