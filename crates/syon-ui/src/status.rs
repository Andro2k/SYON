//! Indicadores del lado derecho de la barra de estado: los mensajes del chat y la conexión de cada plataforma. Es una
//! vista aparte que observa el estado, para que un mensaje nuevo no redibuje todo el armazón.

use crate::i18n::t;
use crate::{
    assets::{KICK_ICON, TWITCH_ICON},
    models::{PLATFORMS, UiState},
    views::connections::status_text,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, h_flex, tooltip::Tooltip};
use gpui_kit::{
    Context, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, rgb,
};
use syon_app::ConnectionStatus;
use syon_domain::Platform;

/// Nombre, icono y color de marca de cada plataforma.
const fn brand(platform: Platform) -> (&'static str, &'static str, u32) {
    match platform {
        Platform::Kick => ("Kick", KICK_ICON, 0x0053_fc18),
        Platform::Twitch => ("Twitch", TWITCH_ICON, 0x0091_46ff),
    }
}

/// Vista de los indicadores.
pub(crate) struct StatusInfo {
    state: Entity<UiState>,
    _observe: Subscription,
}

impl StatusInfo {
    pub(crate) fn new(state: Entity<UiState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _observe: observe,
        }
    }
}

impl Render for StatusInfo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let state = self.state.read(cx);
        let (total, evicted) = (state.chat.len(), state.chat.evicted());
        let messages_tip = SharedString::from(if evicted > 0 {
            t!("chat-count-with-evicted", shown = total, evicted = evicted)
        } else {
            t!("chat-count", count = total)
        });
        let messages = h_flex()
            .id("status-messages")
            .gap_1()
            .items_center()
            .aria_label(messages_tip.clone())
            .tooltip(move |window, cx| Tooltip::new(messages_tip.clone()).build(window, cx))
            .child(Icon::new(IconName::MessageSquare).small())
            .child(SharedString::from(total.to_string()));
        let mut platforms = h_flex().gap_2().items_center();
        for platform in PLATFORMS {
            let (name, path, color) = brand(platform);
            let status = state
                .connections
                .get(platform)
                .map_or(ConnectionStatus::Disconnected, |entry| entry.status);
            // Se enciende con el color de la plataforma solo cuando está conectada.
            let tint = if status == ConnectionStatus::Connected {
                Hsla::from(rgb(color))
            } else {
                muted.opacity(0.5)
            };
            let tip = SharedString::from(t!(
                "status-platform",
                platform = name,
                state = status_text(status)
            ));
            platforms = platforms.child(
                h_flex()
                    .id(name)
                    .aria_label(tip.clone())
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .child(Icon::default().path(path).small().text_color(tint)),
            );
        }
        h_flex()
            .gap_3()
            .items_center()
            .child(messages)
            .child(platforms)
    }
}
