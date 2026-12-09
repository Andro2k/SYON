//! Pantalla de Comandos: lista, alta, edición, activación y borrado de los comandos de chat. La vista arma la lista
//! nueva y se la entrega al engine, que la valida, la guarda y la aplica.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    bridge::EngineBridge,
    models::{PLATFORMS, UiState},
    views::chat_rules::ChatRulesForm,
};
use gpui_kit::component::{
    ActiveTheme, Selectable as _, Sizable as _, StyledExt, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::{ChatCommand, MinimumChatRole, check_commands};
use syon_domain::Platform;

const ROLES: [MinimumChatRole; 5] = [
    MinimumChatRole::Everyone,
    MinimumChatRole::Subscriber,
    MinimumChatRole::Vip,
    MinimumChatRole::Moderator,
    MinimumChatRole::Broadcaster,
];

fn role_label(role: MinimumChatRole) -> String {
    match role {
        MinimumChatRole::Everyone => t!("commands-everyone"),
        MinimumChatRole::Subscriber => t!("chat-role-subscriber"),
        MinimumChatRole::Vip => t!("chat-role-vip"),
        MinimumChatRole::Moderator => t!("chat-role-moderator"),
        MinimumChatRole::Broadcaster => t!("chat-role-broadcaster"),
    }
}

const fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
    }
}

/// Separa el campo de alias por comas y descarta los huecos.
fn parse_aliases(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|alias| !alias.is_empty())
        .map(str::to_owned)
        .collect()
}

/// La lista con `command` en la posición `index`, o al final si es nuevo.
fn with_command(
    mut commands: Vec<ChatCommand>,
    index: Option<usize>,
    command: ChatCommand,
) -> Vec<ChatCommand> {
    match index.and_then(|index| commands.get_mut(index)) {
        Some(slot) => *slot = command,
        None => commands.push(command),
    }
    commands
}

fn current(state: &Entity<UiState>, cx: &App) -> Vec<ChatCommand> {
    state.read(cx).settings.settings.chat.commands.clone()
}

/// Vista de la pantalla de Comandos.
pub(crate) struct CommandsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Por qué no se pudo lanzar el último guardado.
    error: Option<String>,
    /// Formulario de reglas generales, mientras está abierto.
    rules: Option<Entity<ChatRulesForm>>,
    _observe: Subscription,
}

impl CommandsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            error: None,
            rules: None,
            _observe: observe,
        }
    }

    fn save(&mut self, commands: Vec<ChatCommand>, cx: &mut Context<Self>) {
        self.error = self
            .bridge
            .save_commands(commands)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    fn open_form(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let command = index.and_then(|index| current(&self.state, cx).into_iter().nth(index));
        let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
        let form = cx.new(|cx| CommandForm::new(state, bridge, index, command, window, cx));
        let title = if index.is_some() {
            t!("commands-edit-title")
        } else {
            t!("commands-new")
        };
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .width(px(520.0))
                .child(form.clone())
        });
    }

    fn toggle_rules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rules = match self.rules {
            Some(_) => None,
            None => {
                let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                Some(cx.new(|cx| ChatRulesForm::new(state, bridge, window, cx)))
            }
        };
        cx.notify();
    }

    fn confirm_delete(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = current(&self.state, cx)
            .get(index)
            .map(|command| command.name.clone())
        else {
            return;
        };
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (view, name) = (view.clone(), name.clone());
            alert
                .title(t!("commands-delete-title", name = name.as_str()))
                .description(t!("commands-delete-description"))
                .confirm()
                .ok_text(t!("commands-delete"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("commands-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let mut commands = current(&this.state, cx);
                        // Por nombre: la lista pudo cambiar con el aviso abierto.
                        commands.retain(|command| command.name != name);
                        this.save(commands, cx);
                    });
                    true
                })
        });
    }

    fn row(&self, index: usize, command: &ChatCommand, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let prefix = &self.state.read(cx).settings.settings.chat.prefix;
        let name = SharedString::from(format!("{prefix}{}", command.name));
        h_flex()
            .gap_3()
            .items_center()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(div().w(px(140.0)).font_semibold().truncate().child(name))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .child(SharedString::from(command.response.clone())),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(role_label(command.minimum_role)),
            )
            .child(
                Switch::new(("command-enabled", index))
                    .checked(command.enabled)
                    .on_click(cx.listener(move |this, enabled: &bool, _, cx| {
                        let mut commands = current(&this.state, cx);
                        if let Some(command) = commands.get_mut(index) {
                            command.enabled = *enabled;
                            this.save(commands, cx);
                        }
                    })),
            )
            .child(pressable(
                ("press-command-edit", index),
                Button::new(("command-edit", index))
                    .small()
                    .label(t!("commands-edit"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_form(Some(index), window, cx);
                    })),
            ))
            .child(pressable(
                ("press-command-delete", index),
                Button::new(("command-delete", index))
                    .small()
                    .ghost()
                    .label(t!("commands-delete"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.confirm_delete(index, window, cx);
                    })),
            ))
    }
}

impl Render for CommandsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let commands = current(&self.state, cx);
        let error = self
            .error
            .clone()
            .or_else(|| self.state.read(cx).settings.reload_error.clone());
        let mut rows = Vec::with_capacity(commands.len());
        for (index, command) in commands.iter().enumerate() {
            rows.push(self.row(index, command, cx).into_any_element());
        }
        v_flex()
            .id("commands")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(pressable(
                        "press-command-new",
                        Button::new("command-new")
                            .primary()
                            .label(t!("commands-new"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_form(None, window, cx);
                            })),
                    ))
                    .child(pressable(
                        "press-command-rules",
                        Button::new("command-rules")
                            .label(t!("rules-title"))
                            .selected(self.rules.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_rules(window, cx);
                            })),
                    )),
            )
            .children(self.rules.clone())
            .when_some(error, |this, error| {
                this.child(div().text_color(danger).child(error))
            })
            .when(commands.is_empty(), |this| {
                this.child(div().text_color(muted).child(t!("commands-empty")))
            })
            .children(rows)
    }
}

/// Contenido del diálogo de alta y edición.
struct CommandForm {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    index: Option<usize>,
    name: Entity<InputState>,
    aliases: Entity<InputState>,
    response: Entity<InputState>,
    role: MinimumChatRole,
    enabled: bool,
    origins: Vec<Platform>,
    destinations: Vec<Platform>,
    error: Option<String>,
}

impl CommandForm {
    fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        index: Option<usize>,
        command: Option<ChatCommand>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut field =
            |value: String| cx.new(|cx| InputState::new(window, cx).default_value(value));
        let name = field(command.as_ref().map(|c| c.name.clone()).unwrap_or_default());
        let aliases = field(
            command
                .as_ref()
                .map(|c| c.aliases.join(", "))
                .unwrap_or_default(),
        );
        let response = field(
            command
                .as_ref()
                .map(|c| c.response.clone())
                .unwrap_or_default(),
        );
        Self {
            state,
            bridge,
            index,
            name,
            aliases,
            response,
            role: command.as_ref().map(|c| c.minimum_role).unwrap_or_default(),
            enabled: command.as_ref().is_none_or(|c| c.enabled),
            origins: command
                .as_ref()
                .map(|c| c.platforms.clone())
                .unwrap_or_default(),
            destinations: command.map(|c| c.destinations).unwrap_or_default(),
            error: None,
        }
    }

    /// Valida contra el resto de comandos; si todo vale, guarda y cierra el diálogo.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let command = ChatCommand {
            name: self.name.read(cx).value().trim().to_owned(),
            aliases: parse_aliases(&self.aliases.read(cx).value()),
            response: self.response.read(cx).value().trim().to_owned(),
            enabled: self.enabled,
            platforms: self.origins.clone(),
            destinations: self.destinations.clone(),
            minimum_role: self.role,
        };
        let commands = with_command(current(&self.state, cx), self.index, command);
        let prefix = self.state.read(cx).settings.settings.chat.prefix.clone();
        let result = check_commands(&prefix, &commands).and_then(|()| {
            self.bridge
                .save_commands(commands)
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(()) => window.close_dialog(cx),
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    fn platforms(&self, origin: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = if origin {
            &self.origins
        } else {
            &self.destinations
        };
        let id = if origin { "origin" } else { "destination" };
        let mut row = h_flex().gap_4();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            row = row.child(
                Checkbox::new((id, index))
                    .label(platform_label(platform))
                    .checked(selected.contains(&platform))
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        let list = if origin {
                            &mut this.origins
                        } else {
                            &mut this.destinations
                        };
                        list.retain(|other| *other != platform);
                        if *checked {
                            list.push(platform);
                        }
                        cx.notify();
                    })),
            );
        }
        row
    }
}

impl Render for CommandForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let label = |text: String| div().text_sm().font_semibold().child(text);
        let mut roles = h_flex().gap_1().flex_wrap();
        for (index, role) in ROLES.into_iter().enumerate() {
            roles = roles.child(pressable(
                ("press-command-role", index),
                Button::new(("command-role", index))
                    .small()
                    .label(role_label(role))
                    .selected(self.role == role)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.role = role;
                        cx.notify();
                    })),
            ));
        }
        v_flex()
            .gap_2()
            .child(label(t!("commands-name")))
            .child(Input::new(&self.name))
            .child(label(t!("commands-aliases")))
            .child(Input::new(&self.aliases))
            .child(label(t!("commands-response")))
            .child(Input::new(&self.response))
            .child(label(t!("commands-role")))
            .child(roles)
            .child(label(t!("commands-origin")))
            .child(self.platforms(true, cx))
            .child(label(t!("commands-destination")))
            .child(self.platforms(false, cx))
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(pressable(
                        "press-command-cancel",
                        Button::new("command-cancel")
                            .label(t!("commands-cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ))
                    .child(pressable(
                        "press-command-save",
                        Button::new("command-save")
                            .primary()
                            .label(t!("commands-save"))
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_alias_se_separan_por_comas_sin_huecos() {
        assert_eq!(parse_aliases(" a, ,b,"), ["a", "b"]);
    }
}
