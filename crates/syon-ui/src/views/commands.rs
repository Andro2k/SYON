//! Pantalla de Comandos: tabla con alta, edición, activación y borrado de los comandos de chat. La vista arma la lista
//! nueva y se la entrega al engine, que la valida, la guarda y la aplica. Las opciones de cada fila van en un menú de
//! la última columna.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    bridge::EngineBridge,
    models::{PLATFORMS, UiState},
    views::chat_rules::ChatRulesForm,
};
use gpui_kit::component::{
    ActiveTheme, IconName, Selectable as _, Sizable as _, StyledExt, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    switch::Switch,
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    WeakEntity, Window, div, prelude::*, px,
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

/// Datos y dibujo de la tabla de comandos.
struct CommandsTable {
    rows: Vec<ChatCommand>,
    prefix: String,
    view: WeakEntity<CommandsView>,
    columns: Vec<Column>,
}

impl CommandsTable {
    fn new(view: WeakEntity<CommandsView>, rows: Vec<ChatCommand>, prefix: String) -> Self {
        let columns = vec![
            Column::new("name", t!("commands-column-name")).width(px(160.0)),
            Column::new("response", t!("commands-response")),
            Column::new("role", t!("commands-column-role")).width(px(140.0)),
            Column::new("enabled", t!("commands-column-enabled"))
                .width(px(58.0))
                .fixed_right()
                .resizable(false)
                .movable(false)
                .selectable(false),
            Column::new("options", "")
                .width(px(42.0))
                .fixed_right()
                .resizable(false)
                .movable(false)
                .selectable(false),
        ];
        Self {
            rows,
            prefix,
            view,
            columns,
        }
    }

    fn enabled_switch(&self, row_ix: usize, enabled: bool) -> gpui_kit::AnyElement {
        let view = self.view.clone();
        Switch::new(("command-enabled", row_ix))
            .checked(enabled)
            .on_click(move |enabled: &bool, _, cx| {
                let enabled = *enabled;
                view.update(cx, |this, cx| this.set_enabled(row_ix, enabled, cx))
                    .ok();
            })
            .into_any_element()
    }

    fn options_menu(&self, row_ix: usize) -> gpui_kit::AnyElement {
        let view = self.view.clone();
        pressable(
            ("press-command-options", row_ix),
            Button::new(("command-options", row_ix))
                .ghost()
                .small()
                .icon(IconName::Ellipsis)
                .accessibility_label(t!("commands-options"))
                .dropdown_menu(move |menu, _, _| {
                    let (edit, delete) = (view.clone(), view.clone());
                    menu.item(PopupMenuItem::new(t!("commands-edit")).on_click(
                        move |_, window, cx| {
                            edit.update(cx, |this, cx| this.open_form(Some(row_ix), window, cx))
                                .ok();
                        },
                    ))
                    .item(
                        PopupMenuItem::new(t!("commands-delete")).danger().on_click(
                            move |_, window, cx| {
                                delete
                                    .update(cx, |this, cx| {
                                        this.confirm_delete(row_ix, window, cx);
                                    })
                                    .ok();
                            },
                        ),
                    )
                }),
        )
        .into_any_element()
    }
}

impl TableDelegate for CommandsTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(command) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        match col_ix {
            0 => div()
                .font_semibold()
                .truncate()
                .child(SharedString::from(format!(
                    "{}{}",
                    self.prefix, command.name
                )))
                .into_any_element(),
            1 => div()
                .truncate()
                .child(SharedString::from(command.response.clone()))
                .into_any_element(),
            2 => div()
                .truncate()
                .child(role_label(command.minimum_role))
                .into_any_element(),
            3 => self.enabled_switch(row_ix, command.enabled),
            _ => self.options_menu(row_ix),
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let command = self.rows.get(row_ix)?;
        match col_ix {
            0 => Some(format!("{}{}", self.prefix, command.name).into()),
            1 => Some(command.response.clone().into()),
            2 => Some(role_label(command.minimum_role).into()),
            _ => None,
        }
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child(t!("commands-empty"))
    }
}

/// Vista de la pantalla de Comandos.
pub(crate) struct CommandsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    table: Entity<TableState<CommandsTable>>,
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.weak_entity();
        let rows = current(&state, cx);
        let prefix = state.read(cx).settings.settings.chat.prefix.clone();
        let table = cx.new(|cx| {
            TableState::new(CommandsTable::new(view, rows, prefix), window, cx)
                .col_movable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let observe = cx.observe(&state, |this, _, cx| {
            this.sync_table(cx);
            cx.notify();
        });
        Self {
            state,
            bridge,
            table,
            error: None,
            rules: None,
            _observe: observe,
        }
    }

    /// Pasa a la tabla la lista y el prefijo que hay ahora en los ajustes.
    fn sync_table(&mut self, cx: &mut Context<Self>) {
        let rows = current(&self.state, cx);
        let prefix = self
            .state
            .read(cx)
            .settings
            .settings
            .chat
            .prefix
            .to_string();
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            delegate.rows = rows;
            delegate.prefix = prefix;
            cx.notify();
        });
    }

    fn set_enabled(&mut self, index: usize, enabled: bool, cx: &mut Context<Self>) {
        let mut commands = current(&self.state, cx);
        if let Some(command) = commands.get_mut(index) {
            command.enabled = enabled;
            self.save(commands, cx);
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
}

impl Render for CommandsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let error = self
            .error
            .clone()
            .or_else(|| self.state.read(cx).settings.reload_error.clone());
        v_flex()
            .id("commands")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_2()
            .child(
                h_flex()
                    .flex_shrink_0()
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
                this.child(div().flex_shrink_0().text_color(danger).child(error))
            })
            // Con las reglas abiertas la página se desplaza; la tabla no baja de esta altura.
            .child(
                div().flex_1().min_h(px(240.0)).child(
                    DataTable::new(&self.table)
                        .bordered(false)
                        .accessibility_label(t!("commands-table-label")),
                ),
            )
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
    cooldown_seconds: u64,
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
            cooldown_seconds: command.as_ref().map_or(5, |c| c.cooldown_seconds),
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
            cooldown_seconds: self.cooldown_seconds,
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
