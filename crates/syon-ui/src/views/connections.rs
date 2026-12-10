//! Pantalla de Conexiones: estado de Kick y de Twitch, inicio de sesión y arranque o parada de las plataformas.
//!
//! La lógica de qué texto, qué color y qué botón corresponde a cada estado está en funciones puras al principio del
//! archivo, para probarla sin GPUI.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    bridge::EngineBridge,
    models::{LoginState, PlatformConnection, StartState, UiState},
};
use gpui_kit::component::{
    ActiveTheme, Disableable, StyledExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    h_flex,
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, px,
};
use std::rc::Rc;
use syon_app::ConnectionStatus;
use syon_domain::Platform;
use syon_engine::{AppCredentials, LoginOutcome, PlatformCredentials};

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
const fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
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
fn login_label(login: &LoginState) -> String {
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
const fn login_in_progress(login: &LoginState) -> bool {
    matches!(
        login,
        LoginState::Working | LoginState::WaitingBrowser { .. }
    )
}

/// Enlace que hay que abrir en el navegador, si el inicio de sesión lo espera.
fn browser_url(login: &LoginState) -> Option<&str> {
    match login {
        LoginState::WaitingBrowser { url } => Some(url),
        _ => None,
    }
}

/// Líneas de aviso o de error del arranque de la plataforma.
fn start_lines(start: &StartState) -> Vec<String> {
    match start {
        StartState::NotStarted => Vec::new(),
        StartState::Started { warnings } => warnings.clone(),
        StartState::Failed(reason) => {
            vec![t!("connections-start-failed", reason = reason.as_str())]
        }
    }
}

/// `true` si alguna plataforma ya conectó o está intentándolo: entonces se ofrece detener y no conectar.
fn any_running(entries: &[PlatformConnection]) -> bool {
    entries
        .iter()
        .any(|entry| entry.status != ConnectionStatus::Disconnected)
}

/// Vista de la pantalla de Conexiones.
pub(crate) struct ConnectionsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
    /// Por qué no se pudo lanzar la última orden (por ejemplo, no se creó el hilo).
    error: Option<String>,
    /// Plataformas cuya sesión guardada no tiene todos los permisos.
    outdated: Vec<Platform>,
    _observe: Subscription,
}

impl ConnectionsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        cx: &mut Context<Self>,
    ) -> Self {
        // El archivo de credenciales solo se relee cuando cambia algún inicio de sesión.
        let mut logins = Vec::new();
        let observe = cx.observe(&state, move |this: &mut Self, state, cx| {
            let current: Vec<_> = state
                .read(cx)
                .connections
                .entries()
                .iter()
                .map(|entry| entry.login.clone())
                .collect();
            if current != logins {
                logins = current;
                this.check_permissions();
            }
            cx.notify();
        });
        let mut view = Self {
            state,
            bridge,
            credentials,
            error: None,
            outdated: Vec::new(),
            _observe: observe,
        };
        view.check_permissions();
        view
    }

    fn check_permissions(&mut self) {
        for platform in [Platform::Kick, Platform::Twitch] {
            if let Some(missing) = self.bridge.missing_permissions(platform) {
                self.outdated.retain(|other| *other != platform);
                if missing {
                    self.outdated.push(platform);
                }
            }
        }
    }

    fn credentials_of(&self, platform: Platform) -> Option<AppCredentials> {
        match platform {
            Platform::Kick => self.credentials.kick.clone(),
            Platform::Twitch => self.credentials.twitch.clone(),
        }
    }

    /// Anota el fallo de lanzar una orden, o borra el anterior si salió bien.
    fn note(&mut self, result: std::io::Result<()>) {
        self.error = result
            .err()
            .map(|error| t!("connections-command-failed", error = error.to_string()));
    }

    fn platform_card(
        &self,
        entry: &PlatformConnection,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let platform = entry.platform;
        let name = platform_name(platform);
        let (label, tone) = status_label(entry.status);
        let tag = match tone {
            Tone::Good => Tag::success(),
            Tone::Pending => Tag::warning(),
            Tone::Idle => Tag::secondary(),
        }
        .child(label);
        let muted = cx.theme().muted_foreground;
        let has_credentials = self.credentials_of(platform).is_some();
        let busy = login_in_progress(&entry.login);

        let mut card = v_flex()
            .gap_2()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_lg().font_semibold().child(name))
                    .child(tag),
            )
            .child(
                div()
                    .text_sm()
                    .child(SharedString::from(login_label(&entry.login))),
            );

        for line in start_lines(&entry.start) {
            card = card.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(line)),
            );
        }
        if !has_credentials {
            card = card.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("connections-no-credentials")),
            );
        }

        let mut actions = h_flex().gap_2().child(pressable(
            SharedString::from(format!("press-login-{name}")),
            Button::new(SharedString::from(format!("login-{name}")))
                .label(t!("connections-actions-log-in"))
                .disabled(!has_credentials || busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(credentials) = this.credentials_of(platform) {
                        let result = this.bridge.login(platform, credentials);
                        this.note(result);
                        cx.notify();
                    }
                })),
        ));
        if let Some(url) = browser_url(&entry.login) {
            let url = url.to_owned();
            actions = actions.child(pressable(
                SharedString::from(format!("press-browser-{name}")),
                Button::new(SharedString::from(format!("browser-{name}")))
                    .label(t!("connections-actions-open-browser"))
                    .primary()
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
            ));
        }
        card.child(actions)
    }
}

impl Render for ConnectionsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self.state.read(cx).connections.entries().to_vec();
        let running = any_running(&entries);

        let controls = h_flex()
            .gap_2()
            .child(pressable(
                "press-start-platforms",
                Button::new("start-platforms")
                    .label(t!("connections-actions-connect"))
                    .primary()
                    .disabled(running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.start_platforms(this.credentials.clone());
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-stop-platforms",
                Button::new("stop-platforms")
                    .label(t!("connections-actions-stop"))
                    .disabled(!running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.stop_platforms();
                        this.note(result);
                        cx.notify();
                    })),
            ));

        let mut screen = v_flex().size_full().px_4().pb_4().gap_4().child(controls);
        if let Some(error) = &self.error {
            screen = screen.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(error.clone())),
            );
        }
        for entry in &entries {
            if self.outdated.contains(&entry.platform) {
                let name = platform_name(entry.platform).to_string();
                screen = screen.child(Alert::warning(
                    SharedString::from(format!("permissions-{name}")),
                    t!("connections-missing-permissions", platform = name.clone()),
                ));
            }
            screen = screen.child(self.platform_card(entry, cx));
        }
        div().size_full().max_w(px(720.0)).child(screen)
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

    #[test]
    fn detener_se_ofrece_si_alguna_plataforma_esta_en_marcha() {
        let entry = |status| PlatformConnection {
            platform: Platform::Kick,
            status,
            login: LoginState::Idle,
            start: StartState::NotStarted,
        };
        assert!(!any_running(&[entry(ConnectionStatus::Disconnected)]));
        assert!(any_running(&[
            entry(ConnectionStatus::Disconnected),
            entry(ConnectionStatus::Reconnecting { attempt: 1 })
        ]));
    }
}
