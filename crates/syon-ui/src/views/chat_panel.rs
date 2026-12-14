//! Panel lateral del chat: qué plataformas se ven, a quién y qué se ignora, los tiempos antispam y la
//! dirección del chat para OBS. Las reglas las valida y guarda el engine; aquí solo se editan.

use crate::i18n::t;
use crate::press::{pressable, pressable_block};
use crate::{
    bridge::EngineBridge,
    models::{ChatFilter, PLATFORMS, UiState},
    views::chat::{HEADER_HEIGHT, platform_label, send_choices},
};
use gpui_kit::assets::IconName as CatalogIcon;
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
use syon_app::{ChatSettings, ChatUserFilter};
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

/// La dirección de la página de chat con las plataformas y los comandos elegidos.
fn overlay_address(base: &str, only: Option<Platform>, commands: bool) -> String {
    let mut params = Vec::new();
    if let Some(platform) = only {
        params.push(match platform {
            Platform::Kick => "platforms=kick",
            Platform::Twitch => "platforms=twitch",
        });
    }
    if commands {
        params.push("commands=show");
    }
    let mut address = base.to_owned();
    for param in params {
        address.push(if address.contains('?') { '&' } else { '?' });
        address.push_str(param);
    }
    address
}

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
    overlay_only: Option<Platform>,
    overlay_commands: bool,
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
            overlay_only: None,
            overlay_commands: false,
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

    fn overlay(&self, cx: &mut Context<Self>) -> Div {
        let overlays = &self.state.read(cx).overlays;
        let enabled = overlays.enabled;
        let connections = overlays.connections;
        let base = overlays
            .pages
            .iter()
            .find(|page| page.route == "chat")
            .map(|page| page.url.clone());
        let mut choices = h_flex().gap_1();
        let options = std::iter::once(None).chain(PLATFORMS.into_iter().map(Some));
        for (index, only) in options.enumerate() {
            let label = only.map_or_else(
                || t!("chat-both-platforms"),
                |platform| platform_label(platform).to_owned(),
            );
            choices = choices.child(
                Button::new(("chat-overlay-platform", index))
                    .small()
                    .selected(self.overlay_only == only)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.overlay_only = only;
                        this.copied = false;
                        cx.notify();
                    })),
            );
        }
        let address =
            base.map(|base| overlay_address(&base, self.overlay_only, self.overlay_commands));
        let ready = enabled && address.is_some();
        v_flex()
            .gap_3()
            .child(Self::hint(t!("chat-overlay-explain"), cx))
            .child(choices)
            .child(
                Switch::new("chat-overlay-commands")
                    .checked(self.overlay_commands)
                    .label(t!("chat-overlay-commands"))
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.overlay_commands = *checked;
                        this.copied = false;
                        cx.notify();
                    })),
            )
            .when_some(address.filter(|_| ready), |this, address| {
                this.child(pressable_block(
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
                ))
            })
            .when(!ready, |this| {
                this.child(Self::hint(t!("chat-overlay-off"), cx))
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
        let failure = self
            .error
            .clone()
            .or_else(|| self.state.read(cx).settings.reload_error.clone());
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
                    .overflow_y_scroll()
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

    #[test]
    fn la_direccion_del_overlay_lleva_los_filtros_elegidos() {
        let base = "http://127.0.0.1:1/chat?token=a";
        assert_eq!(overlay_address(base, None, false), base);
        assert_eq!(
            overlay_address(base, Some(Platform::Kick), true),
            format!("{base}&platforms=kick&commands=show")
        );
    }
}
