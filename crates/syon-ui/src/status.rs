//! Barra inferior: la pista que suena, los mensajes del chat y la conexión de cada plataforma. Es una vista aparte que
//! observa el estado, para que un mensaje nuevo no redibuje todo el armazón.

use crate::i18n::t;
use crate::{
    assets::brand,
    badge::icon_badge,
    models::{MusicModel, PLATFORMS, UiState},
    views::connections::status_text,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, Sizable as _, h_flex, tooltip::Tooltip};
use gpui_kit::{
    Context, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};
use syon_app::ConnectionStatus;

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

/// Texto de la pista que suena, o `None` si la música está apagada.
fn music_text(music: &MusicModel) -> Option<String> {
    if !music.available {
        return None;
    }
    let Some(playing) = music.now_playing.as_ref() else {
        return Some(t!("status-music-idle"));
    };
    let track = &playing.entry.track;
    let text = format!("{} · {}", track.title, track.artist);
    Some(if playing.paused {
        t!("status-music-paused", track = text.as_str())
    } else {
        text
    })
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
            platforms = platforms.child(icon_badge(
                name,
                Icon::default().path(path).small(),
                tint,
                tip,
            ));
        }
        let mut music = h_flex().flex_1().min_w(px(0.0)).gap_2().items_center();
        if let Some(text) = music_text(&state.music) {
            music = music.child(Icon::new(IconName::Music).small()).child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .child(SharedString::from(text)),
            );
        }
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .text_color(muted)
            .child(music)
            .child(messages)
            .child(platforms)
    }
}
