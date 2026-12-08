//! Reglas generales del chat: prefijo, tiempos de espera y filtros. El engine valida y guarda; aquí solo se convierte
//! el texto de los campos.

use crate::{bridge::EngineBridge, models::UiState};
use gpui_kit::component::{
    ActiveTheme, StyledExt,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, div,
    prelude::*,
};
use rust_i18n::t;
use std::rc::Rc;
use syon_app::{ChatSettings, ChatUserFilter};

/// Parte `text` por `separator` y descarta los huecos.
fn split_list(text: &str, separator: char) -> Vec<String> {
    text.split(separator)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Los usuarios ignorados tras editar el campo de nombres. Las entradas con id no se muestran en el campo y se
/// conservan tal cual.
fn ignored_users(previous: &[ChatUserFilter], names: &str) -> Vec<ChatUserFilter> {
    previous
        .iter()
        .filter(|user| user.author_id.is_some())
        .cloned()
        .chain(
            split_list(names, ',')
                .into_iter()
                .map(|name| ChatUserFilter {
                    author_id: None,
                    name: Some(name),
                }),
        )
        .collect()
}

/// Formulario de las reglas generales.
pub(crate) struct ChatRulesForm {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Prefijo, cuatro tiempos, ignorados, obligatorias y bloqueadas, en ese orden.
    fields: [Entity<InputState>; 8],
    /// Lo último que se mandó a guardar, para avisar cuando el engine ya lo aplicó.
    sent: Option<ChatSettings>,
    error: Option<String>,
    _observe: Subscription,
}

impl ChatRulesForm {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chat = state.read(cx).settings.settings.chat.clone();
        let names: Vec<_> = chat
            .ignored_users
            .iter()
            .filter(|user| user.author_id.is_none())
            .filter_map(|user| user.name.clone())
            .collect();
        let values = [
            chat.prefix,
            chat.command_cooldown_seconds.to_string(),
            chat.response_cooldown_seconds.to_string(),
            chat.platform_interval_seconds.to_string(),
            chat.duplicate_window_seconds.to_string(),
            names.join(", "),
            chat.required_phrases.join(" | "),
            chat.blocked_phrases.join(" | "),
        ];
        let fields =
            values.map(|value| cx.new(|cx| InputState::new(window, cx).default_value(value)));
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            fields,
            sent: None,
            error: None,
            _observe: observe,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let text: [String; 8] =
            std::array::from_fn(|index| self.fields[index].read(cx).value().trim().to_owned());
        let seconds: Result<Vec<u64>, _> = text[1..5].iter().map(|value| value.parse()).collect();
        let Ok(&[command, response, interval, duplicate]) = seconds.as_deref() else {
            self.sent = None;
            self.error = Some(t!("rules.not_number").into_owned());
            cx.notify();
            return;
        };
        let previous = &self.state.read(cx).settings.settings.chat;
        let rules = ChatSettings {
            prefix: text[0].clone(),
            commands: Vec::new(),
            ignored_users: ignored_users(&previous.ignored_users, &text[5]),
            required_phrases: split_list(&text[6], '|'),
            blocked_phrases: split_list(&text[7], '|'),
            duplicate_window_seconds: duplicate,
            command_cooldown_seconds: command,
            response_cooldown_seconds: response,
            platform_interval_seconds: interval,
        };
        self.error = self
            .bridge
            .save_chat_rules(rules.clone())
            .err()
            .map(|error| error.to_string());
        self.sent = self.error.is_none().then_some(rules);
        cx.notify();
    }
}

impl Render for ChatRulesForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, danger, muted) = (theme.border, theme.danger, theme.muted_foreground);
        let chat = &self.state.read(cx).settings.settings.chat;
        let saved = self.sent.as_ref().is_some_and(|sent| {
            *chat
                == ChatSettings {
                    commands: chat.commands.clone(),
                    ..sent.clone()
                }
        });
        let labels = [
            t!("rules.prefix"),
            t!("rules.command_cooldown"),
            t!("rules.response_cooldown"),
            t!("rules.platform_interval"),
            t!("rules.duplicate_window"),
            t!("rules.ignored"),
            t!("rules.required"),
            t!("rules.blocked"),
        ];
        let rows = labels.into_iter().zip(&self.fields).map(|(label, field)| {
            v_flex()
                .gap_1()
                .child(div().text_sm().font_semibold().child(label.into_owned()))
                .child(Input::new(field))
        });
        v_flex()
            .flex_shrink_0()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .children(rows)
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(error))
            })
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Button::new("rules-save")
                            .primary()
                            .label(t!("rules.save").into_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                    )
                    .when(saved, |this| {
                        this.child(
                            div()
                                .text_color(muted)
                                .child(t!("rules.saved").into_owned()),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editar_los_nombres_conserva_los_ignorados_por_id() {
        let by_id = ChatUserFilter {
            author_id: Some("7".to_owned()),
            name: None,
        };
        let users = ignored_users(std::slice::from_ref(&by_id), "bot, ");
        assert_eq!(users.len(), 2);
        assert_eq!(users[0], by_id);
        assert_eq!(users[1].name.as_deref(), Some("bot"));
    }
}
