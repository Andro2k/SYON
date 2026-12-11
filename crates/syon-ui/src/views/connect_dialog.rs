//! Diálogo de «Permitir acceso» de una plataforma (ADR-0045): explica qué permisos pide SYON, pide el canal en Kick,
//! enseña el enlace de autorización mientras se espera que la persona autorice en el navegador y se cierra solo cuando
//! la plataforma queda conectada.

use crate::{
    assets::brand,
    bridge::EngineBridge,
    i18n::t,
    models::{LoginState, StartState, UiState},
    views::connections::{browser_url, login_in_progress, login_label, start_lines},
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Div, Entity, Hsla, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Window, div, px, rgb,
};
use std::rc::Rc;
use syon_domain::Platform;
use syon_engine::{AppCredentials, PlatformCredentials, required_scopes};

/// Qué hace cada permiso, en las palabras de la persona. `None` si SYON todavía no lo explica: entonces se muestra el
/// nombre que le da la plataforma.
fn permission_text(scope: &str) -> Option<String> {
    Some(match scope {
        "user:read" => t!("permission-user-read"),
        "channel:read" => t!("permission-channel-read"),
        "chat:write" => t!("permission-chat-write"),
        "channel:rewards:read" => t!("permission-channel-rewards-read"),
        "channel:rewards:write" => t!("permission-channel-rewards-write"),
        "user:read:chat" => t!("permission-user-read-chat"),
        "channel:moderate" => t!("permission-channel-moderate"),
        "channel:read:redemptions" => t!("permission-channel-read-redemptions"),
        "channel:manage:redemptions" => t!("permission-channel-manage-redemptions"),
        "moderator:read:followers" => t!("permission-moderator-read-followers"),
        "user:write:chat" => t!("permission-user-write-chat"),
        _ => return None,
    })
}

/// Página donde la plataforma explica sus permisos, para el botón «Cómo funciona».
const fn docs_url(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "https://docs.kick.com/scopes/scopes",
        Platform::Twitch => "https://dev.twitch.tv/docs/authentication/scopes/",
    }
}

/// Un recuadro cuadrado con borde para el logo de cada lado.
fn tile(border: Hsla) -> Div {
    div()
        .w(px(56.0))
        .h(px(56.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_xl()
        .border_1()
        .border_color(border)
}

/// Diálogo de conexión de una plataforma.
pub(crate) struct ConnectDialog {
    platform: Platform,
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
    /// Canal que se escucha; solo en Kick.
    channel: Option<Entity<InputState>>,
    /// Si ya se pidió conectar desde este diálogo.
    requested: bool,
    /// Por qué no se pudo pedir (canal vacío, no se pudo lanzar la orden).
    error: Option<String>,
    _observe: Subscription,
}

impl ConnectDialog {
    /// Abre el diálogo de `platform` en `window`.
    pub(crate) fn open(
        platform: Platform,
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        window: &mut Window,
        cx: &mut App,
    ) {
        let content = cx.new(|cx| Self::new(platform, state, bridge, credentials, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.width(px(520.0)).child(content.clone())
        });
    }

    fn new(
        platform: Platform,
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let channel = (platform == Platform::Kick).then(|| {
            let saved = state.read(cx).settings.settings.kick.channel.clone();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(t!("connect-channel-placeholder"))
                    .default_value(saved)
            })
        });
        // Se cierra solo al quedar conectada la plataforma que se pidió; mientras tanto, se redibuja con cada paso.
        let observe = cx.observe_in(&state, window, |this: &mut Self, state, window, cx| {
            let started = state
                .read(cx)
                .connections
                .get(this.platform)
                .is_some_and(|entry| matches!(entry.start, StartState::Started { .. }));
            if this.requested && started {
                window.close_dialog(cx);
            } else {
                cx.notify();
            }
        });
        Self {
            platform,
            state,
            bridge,
            credentials,
            channel,
            requested: false,
            error: None,
            _observe: observe,
        }
    }

    fn app_credentials(&self) -> Option<&AppCredentials> {
        match self.platform {
            Platform::Kick => self.credentials.kick.as_ref(),
            Platform::Twitch => self.credentials.twitch.as_ref(),
        }
    }

    /// Pide conectar: valida el canal de Kick y lanza la conexión.
    fn allow(&mut self, cx: &mut Context<Self>) {
        let channel = match &self.channel {
            Some(input) => {
                let value = input.read(cx).value().trim().to_owned();
                if value.is_empty() {
                    self.error = Some(t!("connect-channel-required"));
                    cx.notify();
                    return;
                }
                Some(value)
            }
            None => None,
        };
        self.error = None;
        match self
            .bridge
            .connect_platform(self.platform, self.credentials.clone(), channel)
        {
            Ok(()) => self.requested = true,
            Err(error) => {
                self.error = Some(t!("connections-command-failed", error = error.to_string()));
            }
        }
        cx.notify();
    }
}

impl Render for ConnectDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let platform = self.platform;
        let (name, icon_path, color) = brand(platform);
        let (login, start) = self
            .state
            .read(cx)
            .connections
            .get(platform)
            .map_or((LoginState::Idle, StartState::NotStarted), |entry| {
                (entry.login.clone(), entry.start.clone())
            });
        let theme = cx.theme();
        let (border, muted, primary, danger) = (
            theme.border,
            theme.muted_foreground,
            theme.primary,
            theme.danger,
        );
        let busy = login_in_progress(&login)
            || (self.requested
                && matches!(start, StartState::NotStarted)
                && !matches!(login, LoginState::Failed(_)));
        // Kick también lee el chat sin credenciales de la aplicación; Twitch no arranca sin ellas.
        let can_connect = platform == Platform::Kick || self.app_credentials().is_some();

        let header = v_flex()
            .items_center()
            .gap_3()
            .child(
                h_flex()
                    .items_center()
                    .gap_4()
                    .child(tile(border).child(div().text_xl().font_bold().child("S")))
                    .child(Icon::new(IconName::ArrowRight).text_color(muted))
                    .child(
                        tile(border).child(
                            Icon::default()
                                .path(icon_path)
                                .size_6()
                                .text_color(Hsla::from(rgb(color))),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xl()
                    .font_semibold()
                    .child(t!("connect-title", platform = name)),
            )
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(muted)
                    .child(match platform {
                        Platform::Kick => t!("connect-description-kick"),
                        Platform::Twitch => t!("connect-description-twitch"),
                    }),
            );

        let mut permissions = v_flex().gap_3();
        for scope in required_scopes(platform) {
            let text = permission_text(scope).unwrap_or_else(|| (*scope).to_owned());
            permissions = permissions.child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(20.0))
                            .h(px(20.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(primary)
                            .child(Icon::new(IconName::Check).xsmall().text_color(primary)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(SharedString::from(text)),
                    ),
            );
        }

        let mut body = v_flex()
            .gap_4()
            .child(header)
            .child(div().h(px(1.0)).bg(border))
            .child(div().font_semibold().child(t!("connect-wants")))
            .child(permissions);

        if let Some(input) = &self.channel {
            body = body.child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(t!("connect-channel-label")),
                    )
                    .child(Input::new(input)),
            );
        }

        if let Some(url) = browser_url(&login) {
            let url = url.to_owned();
            let copy = url.clone();
            let open = url.clone();
            body = body.child(
                v_flex()
                    .gap_2()
                    .child(div().text_sm().child(t!("connect-waiting")))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_3()
                                    .py_2()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(border)
                                    .text_sm()
                                    .truncate()
                                    .child(SharedString::from(url)),
                            )
                            .child(
                                Button::new("connect-copy")
                                    .label(t!("connect-copy"))
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy.clone(),
                                        ));
                                    }),
                            ),
                    )
                    .child(
                        Button::new("connect-open")
                            .label(t!("connections-actions-open-browser"))
                            .on_click(move |_, _, cx| cx.open_url(&open)),
                    ),
            );
        } else if busy {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(login_label(&login))),
            );
        }

        let mut problems = start_lines(&start);
        if let LoginState::Failed(_) = &login {
            problems.insert(0, login_label(&login));
        }
        problems.extend(self.error.clone());
        if !can_connect {
            problems.push(t!("connections-no-credentials"));
        }
        for line in problems {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(SharedString::from(line)),
            );
        }

        let footer = h_flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("connect-how")
                    .icon(IconName::Play)
                    .label(t!("connect-how"))
                    .on_click(move |_, _, cx| cx.open_url(docs_url(platform))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("connect-cancel")
                            .label(t!("connect-cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("connect-allow")
                            .primary()
                            .label(if busy {
                                t!("connect-working")
                            } else {
                                t!("connect-allow")
                            })
                            .disabled(busy || !can_connect)
                            .on_click(cx.listener(|this, _, _, cx| this.allow(cx))),
                    ),
            );

        body.child(div().h(px(1.0)).bg(border)).child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_los_permisos_que_pide_syon_tienen_su_explicacion() {
        for platform in [Platform::Kick, Platform::Twitch] {
            for scope in required_scopes(platform) {
                let text = permission_text(scope);
                assert!(text.is_some(), "{platform:?}: falta explicar {scope}");
                // Una clave que falta se devuelve a sí misma: todas empiezan por `permission-`.
                assert!(
                    text.is_some_and(|text| !text.starts_with("permission-")),
                    "{scope}"
                );
            }
        }
    }

    #[test]
    fn un_permiso_desconocido_no_tiene_explicacion() {
        assert_eq!(permission_text("algo:nuevo"), None);
    }

    #[test]
    fn cada_plataforma_enlaza_a_su_documentacion() {
        assert!(docs_url(Platform::Kick).starts_with("https://docs.kick.com/"));
        assert!(docs_url(Platform::Twitch).starts_with("https://dev.twitch.tv/"));
    }
}
