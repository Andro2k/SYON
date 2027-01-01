//! Panel lateral del chat: qué plataformas se ven, a quién y qué se ignora, los tiempos antispam y la
//! dirección del chat para OBS. Las reglas las valida y guarda el engine; aquí solo se editan.

use crate::i18n::t;
use crate::press::{pressable, pressable_block};
use crate::{
    bridge::EngineBridge,
    models::{ChatFilter, UiState},
    views::{
        chat::{HEADER_HEIGHT, send_choices},
        connections::platform_name,
    },
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme, Icon, Selectable as _, Sizable as _, StyledExt,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    App, ClipboardItem, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::{ChatSettings, ChatUserFilter, OverlayChatFlow, OverlayChatSettings};
use syon_domain::Platform;

/// Añade a la lista de silenciados el usuario con ese identificador y nombre. `false` si ya estaba
/// o si no hay ninguno de los dos.
pub(crate) fn mute(users: &mut Vec<ChatUserFilter>, id: Option<String>, name: &str) -> bool {
    let name = name.trim().trim_start_matches('@');
    let known = users.iter().any(|user| {
        (id.is_some() && user.author_id == id)
            || user
                .name
                .as_deref()
                .is_some_and(|other| other.eq_ignore_ascii_case(name))
    });
    if known || (name.is_empty() && id.is_none()) {
        return false;
    }
    users.push(ChatUserFilter {
        author_id: id,
        name: (!name.is_empty()).then(|| name.to_owned()),
    });
    true
}

/// Añade `phrase` si no está vacía ni repetida (sin distinguir mayúsculas).
fn add_phrase(phrases: &mut Vec<String>, phrase: &str) -> bool {
    let phrase = phrase.trim();
    if phrase.is_empty()
        || phrases
            .iter()
            .any(|other| other.to_lowercase() == phrase.to_lowercase())
    {
        return false;
    }
    phrases.push(phrase.to_owned());
    true
}

/// Interruptor del overlay: identificador, etiqueta, valor actual y cómo cambiarlo.
type OverlaySwitch = (
    &'static str,
    String,
    bool,
    fn(&mut OverlayChatSettings, bool),
);

/// Sección abierta del panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Moderation,
    AntiSpam,
    Overlay,
    View,
}

pub(crate) struct ChatSidePanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    tab: Tab,
    user: Entity<InputState>,
    phrase: Entity<InputState>,
    /// Ventana de repetidos, espera entre respuestas iguales e intervalo mínimo, en segundos.
    times: [Entity<InputState>; 3],
    copied: bool,
    error: Option<String>,
    _subscriptions: [Subscription; 3],
}

impl ChatSidePanel {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chat = &state.read(cx).settings.settings.chat;
        let values = [
            chat.duplicate_window_seconds,
            chat.response_cooldown_seconds,
            chat.platform_interval_seconds,
        ];
        let times = values
            .map(|value| cx.new(|cx| InputState::new(window, cx).default_value(value.to_string())));
        let user = cx.new(|cx| InputState::new(window, cx).placeholder(t!("chat-mute-hint")));
        let phrase = cx.new(|cx| InputState::new(window, cx).placeholder(t!("chat-word-hint")));
        let subscriptions = [
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&user, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_user(window, cx);
                }
            }),
            cx.subscribe_in(
                &phrase,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.add_word(window, cx);
                    }
                },
            ),
        ];
        Self {
            state,
            bridge,
            tab: Tab::Moderation,
            user,
            phrase,
            times,
            copied: false,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    /// Guarda las reglas actuales con el cambio de `edit`.
    fn save(&mut self, edit: impl FnOnce(&mut ChatSettings), cx: &mut Context<Self>) {
        let mut rules = self.state.read(cx).settings.settings.chat.clone();
        edit(&mut rules);
        self.error = self
            .bridge
            .save_chat_rules(rules)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    fn add_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.user.read(cx).value().to_string();
        self.save(
            |chat| {
                mute(&mut chat.ignored_users, None, &name);
            },
            cx,
        );
        self.user
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn add_word(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let phrase = self.phrase.read(cx).value().to_string();
        self.save(
            |chat| {
                add_phrase(&mut chat.blocked_phrases, &phrase);
            },
            cx,
        );
        self.phrase
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn save_times(&mut self, cx: &mut Context<Self>) {
        let seconds: Result<Vec<u64>, _> = self
            .times
            .iter()
            .map(|field| field.read(cx).value().trim().parse())
            .collect();
        let Ok(&[duplicate, response, interval]) = seconds.as_deref() else {
            self.error = Some(t!("rules-not-number"));
            cx.notify();
            return;
        };
        self.save(
            |chat| {
                chat.duplicate_window_seconds = duplicate;
                chat.response_cooldown_seconds = response;
                chat.platform_interval_seconds = interval;
            },
            cx,
        );
    }

    fn title(text: String) -> Div {
        div().font_semibold().child(text)
    }

    fn hint(text: String, cx: &App) -> Div {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text)
    }

    /// Una entrada de una lista con su botón para quitarla.
    fn entry(label: String, remove: Button, cx: &App) -> Div {
        h_flex()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .bg(cx.theme().secondary)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_sm()
                    .child(SharedString::from(label)),
            )
            .child(remove.ghost().xsmall().icon(Icon::new(CatalogIcon::X)))
    }

    fn moderation(&self, cx: &mut Context<Self>) -> Div {
        let chat = self.state.read(cx).settings.settings.chat.clone();
        let mut users = v_flex().gap_1();
        for (index, user) in chat.ignored_users.iter().enumerate() {
            let label = user
                .name
                .clone()
                .or_else(|| user.author_id.clone())
                .unwrap_or_default();
            let target = user.clone();
            let remove = Button::new(("chat-unmute", index))
                .tooltip(t!("chat-remove"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(
                        |chat| chat.ignored_users.retain(|other| *other != target),
                        cx,
                    );
                }));
            users = users.child(Self::entry(label, remove, cx));
        }
        let mut words = v_flex().gap_1();
        for (index, phrase) in chat.blocked_phrases.iter().enumerate() {
            let target = phrase.clone();
            let remove = Button::new(("chat-unblock", index))
                .tooltip(t!("chat-remove"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(
                        |chat| chat.blocked_phrases.retain(|other| *other != target),
                        cx,
                    );
                }));
            words = words.child(Self::entry(phrase.clone(), remove, cx));
        }
        v_flex()
            .gap_2()
            .child(Self::title(t!("chat-muted-title")))
            .child(Self::hint(t!("chat-muted-explain"), cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.user)))
                    .child(pressable(
                        "press-chat-mute-add",
                        Button::new("chat-mute-add")
                            .label(t!("chat-add"))
                            .on_click(cx.listener(|this, _, window, cx| this.add_user(window, cx))),
                    )),
            )
            .child(users)
            .child(div().pt_3().child(Self::title(t!("chat-words-title"))))
            .child(Self::hint(t!("chat-words-explain"), cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.phrase)))
                    .child(pressable(
                        "press-chat-word-add",
                        Button::new("chat-word-add")
                            .label(t!("chat-add"))
                            .on_click(cx.listener(|this, _, window, cx| this.add_word(window, cx))),
                    )),
            )
            .child(words)
    }

    fn anti_spam(&self, cx: &mut Context<Self>) -> Div {
        let labels = [
            t!("rules-duplicate-window"),
            t!("rules-response-cooldown"),
            t!("rules-platform-interval"),
        ];
        v_flex()
            .gap_3()
            .child(Self::hint(t!("chat-spam-explain"), cx))
            .children(labels.into_iter().zip(&self.times).map(|(label, field)| {
                v_flex()
                    .gap_1()
                    .child(div().text_sm().child(label))
                    .child(Input::new(field))
            }))
            .child(pressable_block(
                "press-chat-times-save",
                Button::new("chat-times-save")
                    .primary()
                    .w_full()
                    .label(t!("rules-save"))
                    .on_click(cx.listener(|this, _, _, cx| this.save_times(cx))),
            ))
    }

    /// Cambia un ajuste del chat del overlay y lo guarda; la página lo aplica en vivo.
    fn save_chat_overlay(
        &mut self,
        edit: impl FnOnce(&mut OverlayChatSettings),
        cx: &mut Context<Self>,
    ) {
        let mut overlay = self.state.read(cx).settings.settings.overlay.clone();
        edit(&mut overlay.chat);
        self.error = self
            .bridge
            .save_overlay(overlay)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    fn overlay(&self, cx: &mut Context<Self>) -> Div {
        let chat = self.state.read(cx).settings.settings.overlay.chat.clone();
        let overlays = &self.state.read(cx).overlays;
        let enabled = overlays.enabled;
        let connections = overlays.connections;
        let address = overlays
            .pages
            .iter()
            .find(|page| page.route == "chat")
            .map(|page| page.url.clone())
            .filter(|_| enabled);

        let mut platforms = h_flex().gap_1().flex_wrap();
        // El overlay solo muestra mensajes, así que aquí YouTube también cuenta.
        let shown = [Platform::Kick, Platform::Twitch, Platform::YouTube];
        let options = std::iter::once(None).chain(shown.into_iter().map(Some));
        for (index, only) in options.enumerate() {
            let wanted = only.map_or_else(|| shown.to_vec(), |platform| vec![platform]);
            let label = only.map_or_else(
                || t!("chat-both-platforms"),
                |platform| platform_name(platform).to_owned(),
            );
            platforms = platforms.child(
                Button::new(("chat-overlay-platform", index))
                    .small()
                    .selected(
                        chat.platforms.len() == wanted.len()
                            && chat.platforms.starts_with(&wanted[..1]),
                    )
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let wanted = wanted.clone();
                        this.save_chat_overlay(|chat| chat.platforms = wanted, cx);
                    })),
            );
        }

        let switches: [OverlaySwitch; 5] = [
            (
                "chat-overlay-alerts",
                t!("chat-overlay-alerts"),
                chat.show_alerts,
                |c, v| c.show_alerts = v,
            ),
            (
                "chat-overlay-commands",
                t!("chat-overlay-commands"),
                !chat.hide_commands,
                |c, v| c.hide_commands = !v,
            ),
            (
                "chat-overlay-roles",
                t!("chat-overlay-roles"),
                chat.show_roles,
                |c, v| c.show_roles = v,
            ),
            (
                "chat-overlay-mark",
                t!("chat-overlay-mark"),
                chat.show_platform,
                |c, v| c.show_platform = v,
            ),
            (
                "chat-overlay-time",
                t!("chat-overlay-time"),
                chat.show_time,
                |c, v| c.show_time = v,
            ),
        ];

        let mut durations = h_flex().gap_1();
        for (index, seconds) in [0_u32, 10, 30, 60].into_iter().enumerate() {
            let label = if seconds == 0 {
                t!("chat-overlay-always")
            } else {
                format!("{seconds} s")
            };
            durations = durations.child(
                Button::new(("chat-overlay-duration", index))
                    .small()
                    .selected(chat.duration_seconds == seconds)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_chat_overlay(|chat| chat.duration_seconds = seconds, cx);
                    })),
            );
        }

        let mut flows = h_flex().gap_1();
        let choices = [
            (OverlayChatFlow::Up, t!("chat-overlay-flow-up")),
            (OverlayChatFlow::Down, t!("chat-overlay-flow-down")),
            (OverlayChatFlow::Row, t!("chat-overlay-flow-row")),
        ];
        for (index, (flow, label)) in choices.into_iter().enumerate() {
            flows = flows.child(
                Button::new(("chat-overlay-flow", index))
                    .small()
                    .selected(chat.flow == flow)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_chat_overlay(|chat| chat.flow = flow, cx);
                    })),
            );
        }

        v_flex()
            .gap_3()
            .child(Self::hint(t!("chat-overlay-explain"), cx))
            .child(platforms)
            .children(switches.into_iter().map(|(id, label, checked, set)| {
                Switch::new(id)
                    .checked(checked)
                    .label(label)
                    .on_click(cx.listener(move |this, value: &bool, _, cx| {
                        let value = *value;
                        this.save_chat_overlay(|chat| set(chat, value), cx);
                    }))
            }))
            .child(div().text_sm().child(t!("chat-overlay-duration")))
            .child(durations)
            .child(div().text_sm().child(t!("chat-overlay-flow")))
            .child(flows)
            .map(|panel| match address {
                Some(address) => panel
                    .child(pressable_block(
                        "press-chat-overlay-copy",
                        Button::new("chat-overlay-copy")
                            .primary()
                            .w_full()
                            .icon(Icon::new(CatalogIcon::Copy))
                            .label(if self.copied {
                                t!("chat-overlay-copied")
                            } else {
                                t!("chat-overlay-copy")
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                                this.copied = true;
                                cx.notify();
                            })),
                    ))
                    .child(Self::hint(
                        t!("chat-overlay-connected", count = connections),
                        cx,
                    )),
                None => panel.child(Self::hint(t!("chat-overlay-off"), cx)),
            })
    }

    /// Qué plataformas se ven en la lista y cuántos mensajes hay de cada una.
    fn view(&self, cx: &mut Context<Self>) -> Div {
        let chat = &self.state.read(cx).chat;
        let current = chat.filter();
        let (total, evicted) = (chat.len(), chat.evicted());
        let choices: Vec<_> = send_choices()
            .into_iter()
            .map(|(label, filter)| {
                let count = match filter {
                    ChatFilter::All => total,
                    ChatFilter::Only(platform) => chat.count_for(platform),
                };
                (label, filter, count)
            })
            .collect();
        let mut options = v_flex().gap_2();
        for (index, (label, filter, count)) in choices.into_iter().enumerate() {
            let state = self.state.clone();
            options = options.child(pressable_block(
                ("press-chat-filter", index),
                Button::new(("chat-filter", index))
                    .w_full()
                    .selected(current == filter)
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .child(label)
                            .child(SharedString::from(count.to_string())),
                    )
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            state.chat.set_filter(filter);
                            cx.notify();
                        });
                    }),
            ));
        }
        v_flex()
            .gap_3()
            .child(Self::hint(t!("chat-panel-show"), cx))
            .child(options)
            .when(evicted > 0, |this| {
                this.child(Self::hint(
                    t!("chat-count-with-evicted", shown = total, evicted = evicted),
                    cx,
                ))
            })
    }
}

impl Render for ChatSidePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let mut tabs = h_flex()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .px_2()
            .gap_1()
            .border_b_1()
            .border_color(border);
        let entries = [
            (Tab::Moderation, t!("chat-tab-moderation")),
            (Tab::AntiSpam, t!("chat-tab-spam")),
            (Tab::Overlay, t!("chat-tab-overlay")),
            (Tab::View, t!("chat-tab-view")),
        ];
        for (index, (tab, label)) in entries.into_iter().enumerate() {
            tabs = tabs.child(
                Button::new(("chat-tab", index))
                    .ghost()
                    .small()
                    .selected(self.tab == tab)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = tab;
                        cx.notify();
                    })),
            );
        }
        let content = match self.tab {
            Tab::Moderation => self.moderation(cx),
            Tab::AntiSpam => self.anti_spam(cx),
            Tab::Overlay => self.overlay(cx),
            Tab::View => self.view(cx),
        };
        let failure = self.error.clone();
        let danger = cx.theme().danger;
        v_flex()
            .size_full()
            .gap_2()
            .child(tabs)
            .when_some(failure, |this, reason| {
                this.child(div().px_3().text_sm().text_color(danger).child(reason))
            })
            .child(
                div()
                    .id("chat-panel-body")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .px_3()
                    .pb_3()
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silenciar_no_repite_al_mismo_usuario() {
        let mut users = Vec::new();
        assert!(mute(&mut users, Some("7".to_owned()), "Bot"));
        assert!(!mute(&mut users, None, "@bot"));
        assert!(!mute(&mut users, Some("7".to_owned()), "otro"));
        assert!(!mute(&mut users, None, "  "));
        assert_eq!(users.len(), 1);
    }

    #[test]
    fn las_palabras_vacias_o_repetidas_no_se_anaden() {
        let mut phrases = Vec::new();
        assert!(add_phrase(&mut phrases, " Spoiler "));
        assert!(!add_phrase(&mut phrases, "spoiler"));
        assert!(!add_phrase(&mut phrases, "   "));
        assert_eq!(phrases, ["Spoiler"]);
    }
}
