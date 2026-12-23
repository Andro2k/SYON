//! Opciones de la voz: volumen, qué mensajes se leen y los límites de la lectura.

use crate::i18n::t;
use crate::views::chat_panel::mute;
use crate::views::connections::platform_name;
use crate::views::controls::{choice_row, numbers};
use crate::{
    bridge::EngineBridge,
    models::{PLATFORMS, UiState},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme, Icon, Selectable as _, Sizable as _, StyledExt,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::{MinimumChatRole, TtsSettings};
use syon_domain::Platform;

const MAX_CHARS: [usize; 4] = [100, 200, 300, 500];
const QUEUE_SIZES: [usize; 4] = [4, 8, 16, 32];
const TIMEOUTS: [u64; 4] = [10, 20, 30, 60];

/// El panel de opciones que va dentro de la pantalla de Voz.
pub(crate) struct VoiceOptions {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    volume: Entity<SliderState>,
    /// El volumen que muestra el deslizador, en tanto por ciento.
    shown_volume: f32,
    user: Entity<InputState>,
    error: Option<String>,
    _subscriptions: [Subscription; 3],
}

impl VoiceOptions {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown_volume = percent(&state.read(cx).settings.settings.tts);
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(shown_volume)
        });
        let user = cx.new(|cx| InputState::new(window, cx).placeholder(t!("voice-ignored-hint")));
        let released = cx.subscribe(&volume, |this: &mut Self, _, event: &SliderEvent, cx| {
            // Se guarda al soltar, no en cada movimiento.
            if let SliderEvent::Release(_) = event {
                let volume = this.volume.read(cx).value().start() / 100.0;
                this.save(move |tts| tts.audio.volume = volume, cx);
            }
        });
        let typed = cx.subscribe_in(&user, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add_user(window, cx);
            }
        });
        let observe = cx.observe_in(&state, window, |this, state, window, cx| {
            let volume = percent(&state.read(cx).settings.settings.tts);
            if volume != this.shown_volume {
                this.shown_volume = volume;
                this.volume
                    .update(cx, |slider, cx| slider.set_value(volume, window, cx));
            }
            cx.notify();
        });
        Self {
            state,
            bridge,
            volume,
            shown_volume,
            user,
            error: None,
            _subscriptions: [released, typed, observe],
        }
    }

    fn save(
        &mut self,
        edit: impl FnOnce(&mut TtsSettings) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.error = self
            .bridge
            .save_tts_options(edit)
            .err()
            .map(|error| t!("voice-launch-failed", error = error.to_string()));
        cx.notify();
    }

    fn add_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.user.read(cx).value().to_string();
        self.save(
            move |tts| {
                mute(&mut tts.ignored_users, None, &name);
            },
            cx,
        );
        self.user
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn platforms(&self, current: &[Platform], cx: &mut Context<Self>) -> Div {
        let mut buttons = h_flex().gap_1();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            let next = toggled(current, platform);
            buttons = buttons.child(
                Button::new(("voice-platform", index))
                    .small()
                    .label(platform_name(platform))
                    .selected(current.is_empty() || current.contains(&platform))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(wanted) = next.clone() {
                            this.save(move |tts| tts.platforms = wanted, cx);
                        }
                    })),
            );
        }
        v_flex()
            .gap_1()
            .child(div().text_sm().child(t!("voice-platforms")))
            .child(buttons)
    }

    fn ignored(&self, tts: &TtsSettings, cx: &mut Context<Self>) -> Div {
        let mut list = h_flex().flex_wrap().gap_1();
        for (index, user) in tts.ignored_users.iter().enumerate() {
            let label = user
                .name
                .clone()
                .or_else(|| user.author_id.clone())
                .unwrap_or_default();
            let target = user.clone();
            list = list.child(
                Button::new(("voice-unignore", index))
                    .small()
                    .ghost()
                    .label(label)
                    .icon(Icon::new(CatalogIcon::X))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let target = target.clone();
                        this.save(
                            move |tts| tts.ignored_users.retain(|other| *other != target),
                            cx,
                        );
                    })),
            );
        }
        v_flex()
            .gap_1()
            .child(div().text_sm().child(t!("voice-ignored")))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.user)))
                    .child(
                        Button::new("voice-ignore")
                            .label(t!("voice-ignored-add"))
                            .on_click(cx.listener(|this, _, window, cx| this.add_user(window, cx))),
                    ),
            )
            .child(list)
    }
}

impl Render for VoiceOptions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, radius, danger) = {
            let theme = cx.theme();
            (theme.border, theme.radius, theme.danger)
        };
        let tts = self.state.read(cx).settings.settings.tts.clone();
        let roles = [
            (t!("commands-everyone"), MinimumChatRole::Everyone),
            (t!("chat-role-subscriber"), MinimumChatRole::Subscriber),
            (t!("chat-role-vip"), MinimumChatRole::Vip),
            (t!("chat-role-moderator"), MinimumChatRole::Moderator),
            (t!("chat-role-broadcaster"), MinimumChatRole::Broadcaster),
        ];
        v_flex()
            .w_full()
            .gap_3()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded(radius)
            .child(div().font_semibold().child(t!("voice-options")))
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().child(t!("voice-volume")))
                    .child(div().w(px(220.0)).child(Slider::new(&self.volume))),
            )
            .child(self.platforms(&tts.platforms, cx))
            .child(choice_row(
                "voice-role",
                t!("voice-min-role"),
                roles,
                tts.min_role,
                cx,
                |this: &mut Self, role, cx| this.save(move |tts| tts.min_role = role, cx),
            ))
            .child(
                Switch::new("voice-read-author")
                    .label(t!("voice-read-author"))
                    .checked(tts.read_author)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.save(move |tts| tts.read_author = checked, cx);
                    })),
            )
            .child(
                Switch::new("voice-read-own")
                    .label(t!("voice-read-own"))
                    .checked(tts.read_own_messages)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.save(move |tts| tts.read_own_messages = checked, cx);
                    })),
            )
            .child(self.ignored(&tts, cx))
            .child(choice_row(
                "voice-max-chars",
                t!("voice-max-chars"),
                numbers(&MAX_CHARS),
                tts.max_chars,
                cx,
                |this: &mut Self, value, cx| this.save(move |tts| tts.max_chars = value, cx),
            ))
            .child(choice_row(
                "voice-queue-size",
                t!("voice-queue-size"),
                numbers(&QUEUE_SIZES),
                tts.queue_size,
                cx,
                |this: &mut Self, value, cx| this.save(move |tts| tts.queue_size = value, cx),
            ))
            .child(choice_row(
                "voice-timeout",
                t!("voice-timeout"),
                numbers(&TIMEOUTS),
                tts.timeout_seconds,
                cx,
                |this: &mut Self, value, cx| this.save(move |tts| tts.timeout_seconds = value, cx),
            ))
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(SharedString::from(error)))
            })
    }
}

fn percent(tts: &TtsSettings) -> f32 {
    (tts.audio.volume * 100.0).round()
}

/// Las plataformas tras marcar o desmarcar `platform`. Una lista vacía significa todas, así que no se
/// puede desmarcar la última (`None`).
fn toggled(current: &[Platform], platform: Platform) -> Option<Vec<Platform>> {
    let on = |one: Platform| current.is_empty() || current.contains(&one);
    let wanted: Vec<Platform> = PLATFORMS
        .into_iter()
        .filter(|&one| on(one) != (one == platform))
        .collect();
    match wanted.len() {
        0 => None,
        all if all == PLATFORMS.len() => Some(Vec::new()),
        _ => Some(wanted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_lista_vacia_son_todas_y_no_se_puede_quedar_sin_ninguna() {
        assert_eq!(toggled(&[], Platform::Kick), Some(vec![Platform::Twitch]));
        assert_eq!(toggled(&[Platform::Twitch], Platform::Kick), Some(vec![]));
        assert_eq!(toggled(&[Platform::Twitch], Platform::Twitch), None);
    }
}
