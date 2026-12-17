//! Pantalla de Comandos: barra con búsqueda y alta, tabla con filtros en las cabeceras y diálogo por pestañas. La vista
//! arma la lista nueva y se la entrega al engine, que la valida, la guarda y la aplica.

use super::widgets::{widget_description, widget_title};
use crate::i18n::t;
use crate::press::pressable;
use crate::{
    assets::brand,
    badge::icon_badge,
    bridge::EngineBridge,
    models::{PLATFORMS, UiState},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme, Disableable as _, ElementExt as _, Icon, IconName, IndexPath, Selectable as _,
    Sizable as _, StyledExt, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    combobox::{Combobox, ComboboxState},
    h_flex,
    input::{
        InlineToken, Input, InputContent, InputEvent, InputState, InputToken, NumberInput,
        TextDecoration, Textarea, TextareaState,
    },
    menu::{DropdownMenu as _, PopupMenuItem},
    switch::Switch,
    tab::{Tab, TabBar},
    table::{Column, DataTable, TableDelegate, TableState},
    tag::Tag,
    toolbar::Toolbar,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, HighlightStyle, IntoElement, ParentElement,
    Pixels, Render, SharedString, Styled, StyledText, Subscription, WeakEntity, Window, div,
    prelude::*, px, rgb,
};
use std::{ops::Range, rc::Rc};
use syon_app::{
    BuiltinCommand, BuiltinRule, ChatCommand, MAX_COMMAND_COOLDOWN_SECONDS, MinimumChatRole,
    Settings, Widget, check_commands,
};
use syon_domain::Platform;
use syon_engine::check_pattern;

const ASSIGNABLE_ROLES: [MinimumChatRole; 4] = [
    MinimumChatRole::Subscriber,
    MinimumChatRole::Vip,
    MinimumChatRole::Moderator,
    MinimumChatRole::Broadcaster,
];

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

/// Deja solo letras y números; los espacios pasan a `_` y el resto se descarta.
fn sanitize_name(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            c if c.is_alphanumeric() => Some(c),
            c if c.is_whitespace() || c == '_' => Some('_'),
            _ => None,
        })
        .collect()
}

/// Separa el campo de alias por comas y limpia cada uno como un nombre.
fn parse_aliases(text: &str) -> Vec<String> {
    text.split(',')
        .map(|alias| sanitize_name(alias.trim()))
        .filter(|alias| !alias.is_empty())
        .collect()
}

/// Variables que el engine sustituye en la respuesta.
const VARIABLES: [&str; 3] = ["{user}", "{platform}", "{args}"];

/// Dónde aparece cada variable en `text`, en orden.
fn variable_ranges(text: &str) -> Vec<(Range<usize>, &'static str)> {
    let mut found: Vec<_> = VARIABLES
        .into_iter()
        .flat_map(|variable| {
            text.match_indices(variable)
                .map(move |(start, _)| (start..start + variable.len(), variable))
        })
        .collect();
    found.sort_by_key(|(range, _)| range.start);
    found
}

/// La respuesta con valores de ejemplo y el tramo que ocupa cada uno.
fn preview(response: &str, platform: &str) -> (String, Vec<Range<usize>>) {
    let (mut text, mut ranges, mut done) = (String::new(), Vec::new(), 0);
    for (range, variable) in variable_ranges(response) {
        text.push_str(&response[done..range.start]);
        let value = match variable {
            "{user}" => "Espectador",
            "{platform}" => platform,
            _ => "hola a todos",
        };
        ranges.push(text.len()..text.len() + value.len());
        text.push_str(value);
        done = range.end;
    }
    text.push_str(&response[done..]);
    (text, ranges)
}

/// Convierte en token cada variable del campo, se haya escrito, pegado o cargado.
fn mark_variables(state: &mut TextareaState, cx: &mut Context<TextareaState>) {
    let value = state.value();
    let content = variable_ranges(&value).into_iter().try_fold(
        InputContent::new(value.clone()),
        |content, (range, variable)| {
            content.with_token(range, InlineToken::new(variable, variable))
        },
    );
    // Falla solo con el cursor dentro de una variable; el siguiente cambio lo vuelve a intentar.
    if let Ok(content) = content {
        state.set_tokens(content, cx).ok();
    }
}

/// El nombre tal como se guarda: sin espacios alrededor ni prefijo.
fn without_prefix(name: &str, prefix: &str) -> String {
    let name = name.trim();
    name.strip_prefix(prefix).unwrap_or(name).to_owned()
}

/// Filtros de las cabeceras; `None` no filtra.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Filters {
    /// `Everyone` deja los comandos sin restricción.
    role: Option<MinimumChatRole>,
    platform: Option<Platform>,
    enabled: Option<bool>,
}

/// Si `command` pasa los filtros y su nombre, algún alias o la respuesta contienen `query`.
fn is_shown(command: &ChatCommand, filters: Filters, query: &str, prefix: &str) -> bool {
    let query = without_prefix(query, prefix).to_lowercase();
    filters.role.is_none_or(|role| match role {
        MinimumChatRole::Everyone => command.allowed_roles.is_empty(),
        role => command.allowed_roles.contains(&role),
    }) && filters.platform.is_none_or(|platform| {
        command.platforms.is_empty() || command.platforms.contains(&platform)
    }) && filters
        .enabled
        .is_none_or(|enabled| command.enabled == enabled)
        && std::iter::once(&command.name)
            .chain(&command.aliases)
            .chain(&command.pattern)
            .chain(std::iter::once(&command.response))
            .any(|text| text.to_lowercase().contains(&query))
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

const NAME: usize = 0;
const RESPONSE: usize = 1;
const ALIASES: usize = 2;
const ROLE: usize = 3;
const PLATFORM: usize = 4;
const COOLDOWN: usize = 5;
const ENABLED: usize = 6;

/// Ancho de todas las columnas menos la de la respuesta, que ocupa el resto.
const OTHER_COLUMNS: f32 = 160.0 + 180.0 + 210.0 + 130.0 + 90.0 + 74.0 + 42.0;
const MIN_RESPONSE: f32 = 220.0;

fn columns(response: Pixels) -> Vec<Column> {
    let locked = |column: Column| column.resizable(false).movable(false).selectable(false);
    let pinned_right = |column: Column| locked(column).fixed_right();

    vec![
        Column::new("name", t!("commands-column-name")).width(px(160.0)),
        Column::new("response", t!("commands-response")).width(response),
        Column::new("aliases", t!("commands-column-aliases")).width(px(180.0)),
        Column::new("role", t!("commands-column-role")).width(px(210.0)),
        Column::new("platforms", t!("commands-column-platforms")).width(px(130.0)),
        locked(Column::new("cooldown", t!("commands-column-cooldown")).width(px(90.0))),
        pinned_right(Column::new("enabled", t!("commands-column-enabled")).width(px(74.0))),
        pinned_right(Column::new("options", "").width(px(42.0))),
    ]
}

/// Los roles del comando, o «Todos» si no tiene restricción.
fn shown_roles(command: &ChatCommand) -> Vec<MinimumChatRole> {
    if command.allowed_roles.is_empty() {
        vec![MinimumChatRole::Everyone]
    } else {
        command.allowed_roles.clone()
    }
}

fn role_tag(role: MinimumChatRole) -> Tag {
    let tag = match role {
        MinimumChatRole::Everyone => Tag::success(),
        MinimumChatRole::Subscriber => Tag::info(),
        MinimumChatRole::Vip => Tag::primary(),
        MinimumChatRole::Moderator => Tag::warning(),
        MinimumChatRole::Broadcaster => Tag::danger(),
    };
    tag.rounded_full().small().child(role_label(role))
}

/// De dónde sale una fila de la tabla.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Origin {
    /// Comando del usuario, con su posición en la lista completa.
    Custom(usize),
    /// Comando que trae SYON; `available` dice si su función está activada.
    Builtin {
        command: BuiltinCommand,
        available: bool,
    },
}

/// La regla que guarda lo editable de `command`.
fn rule_of(command: &ChatCommand, enabled: bool) -> BuiltinRule {
    BuiltinRule {
        enabled,
        aliases: command.aliases.clone(),
        allowed_roles: command.allowed_roles.clone(),
        platforms: command.platforms.clone(),
        cooldown_seconds: command.cooldown_seconds,
    }
}

/// Los roles que alcanzan `minimum`, para mostrar el permiso de fábrica.
fn default_roles(minimum: MinimumChatRole) -> Vec<MinimumChatRole> {
    use MinimumChatRole::{Broadcaster, Everyone, Moderator, Subscriber, Vip};
    match minimum {
        Everyone => Vec::new(),
        Subscriber => vec![Subscriber, Vip, Moderator],
        Vip => vec![Vip, Moderator],
        Moderator => vec![Moderator],
        Broadcaster => vec![Broadcaster],
    }
}

/// La fila de un comando integrado: nombre y respuesta fijos, y lo demás según su regla o de fábrica.
fn builtin(
    settings: &Settings,
    command: BuiltinCommand,
    name: &str,
    response: String,
    available: bool,
    role: MinimumChatRole,
) -> (Origin, ChatCommand) {
    let rule = settings.chat.builtins.get(&command).cloned();
    let rule = rule.unwrap_or_else(|| BuiltinRule {
        enabled: true,
        aliases: Vec::new(),
        allowed_roles: default_roles(role),
        platforms: Vec::new(),
        cooldown_seconds: if command == BuiltinCommand::Gif {
            10
        } else {
            0
        },
    });
    let row = ChatCommand {
        name: name.to_owned(),
        aliases: rule.aliases,
        response,
        enabled: available && rule.enabled,
        platforms: rule.platforms,
        allowed_roles: rule.allowed_roles,
        pattern: None,
        cooldown_seconds: rule.cooldown_seconds,
    };
    (Origin::Builtin { command, available }, row)
}

/// Los comandos de la música, los widgets, la voz y `!gif`, con los nombres de los ajustes.
fn builtin_commands(
    settings: &Settings,
    gif_role: Option<MinimumChatRole>,
) -> Vec<(Origin, ChatCommand)> {
    use BuiltinCommand as B;
    let everyone = MinimumChatRole::Everyone;
    let moderator = MinimumChatRole::Moderator;
    let names = &settings.music.commands;
    let mut rows: Vec<(Origin, ChatCommand)> = [
        (
            B::Request,
            &names.request,
            t!("commands-builtin-request"),
            everyone,
        ),
        (B::Song, &names.song, t!("commands-builtin-song"), everyone),
        (
            B::Playlist,
            &names.playlist,
            t!("commands-builtin-playlist"),
            everyone,
        ),
        (
            B::Volume,
            &names.volume,
            t!("commands-builtin-volume"),
            everyone,
        ),
        (B::Skip, &names.skip, t!("commands-builtin-skip"), moderator),
        (
            B::Pause,
            &names.pause,
            t!("commands-builtin-pause"),
            moderator,
        ),
        (
            B::Resume,
            &names.resume,
            t!("commands-builtin-resume"),
            moderator,
        ),
    ]
    .into_iter()
    .map(|(command, name, text, role)| {
        builtin(settings, command, name, text, settings.music.enabled, role)
    })
    .collect();

    let widgets = &settings.overlay.widgets;
    rows.extend(
        [
            (B::Shoutout, Widget::Shoutout, &widgets.shoutout_command),
            (B::Combo, Widget::EmoteCombo, &widgets.combo_command),
            (B::Deaths, Widget::Deaths, &widgets.death_command),
            (B::Score, Widget::Score, &widgets.score_command),
            (B::Chatters, Widget::Chatters, &widgets.chatters_command),
            (B::Timer, Widget::Timer, &widgets.timer_command),
            (B::Stopwatch, Widget::Stopwatch, &widgets.stopwatch_command),
        ]
        .into_iter()
        .map(|(command, widget, name)| {
            builtin(
                settings,
                command,
                name,
                format!("{}: {}", widget_title(widget), widget_description(widget)),
                settings.overlay.enabled && widgets.is_enabled(widget),
                widgets.minimum_role,
            )
        }),
    );
    rows.push(builtin(
        settings,
        B::Tts,
        "tts",
        t!("commands-builtin-tts"),
        settings.tts.enabled && settings.tts.use_command,
        settings.tts.min_role,
    ));
    rows.push(builtin(
        settings,
        B::Gif,
        "gif",
        t!("commands-builtin-gif"),
        gif_role.is_some(),
        gif_role.unwrap_or_default(),
    ));
    rows
}

/// Datos y dibujo de la tabla de comandos.
struct CommandsTable {
    /// Comandos visibles, cada uno con su origen.
    rows: Vec<(Origin, ChatCommand)>,
    /// Cuántos comandos hay antes de filtrar.
    total: usize,
    prefix: String,
    filters: Filters,
    view: WeakEntity<CommandsView>,
    columns: Vec<Column>,
}

impl CommandsTable {
    fn aliases(&self, command: &ChatCommand) -> String {
        if let Some(pattern) = &command.pattern {
            return format!("RegEx: {pattern}");
        }
        if command.aliases.is_empty() {
            return "-".to_owned();
        }
        let aliases: Vec<_> = command
            .aliases
            .iter()
            .map(|alias| format!("{}{alias}", self.prefix))
            .collect();
        aliases.join(", ")
    }

    /// Las opciones del filtro de una columna: cada una con los filtros que deja al elegirla.
    fn filter_options(&self, col_ix: usize) -> Option<Vec<(String, Filters)>> {
        let current = self.filters;
        let all = t!("commands-filter-all");
        match col_ix {
            ROLE => Some(
                std::iter::once((
                    all,
                    Filters {
                        role: None,
                        ..current
                    },
                ))
                .chain(ROLES.into_iter().map(|role| {
                    let filters = Filters {
                        role: Some(role),
                        ..current
                    };
                    let label = match role {
                        MinimumChatRole::Everyone => t!("commands-filter-unrestricted"),
                        role => role_label(role),
                    };
                    (label, filters)
                }))
                .collect(),
            ),
            PLATFORM => Some(
                std::iter::once((
                    all,
                    Filters {
                        platform: None,
                        ..current
                    },
                ))
                .chain(PLATFORMS.into_iter().map(|platform| {
                    let filters = Filters {
                        platform: Some(platform),
                        ..current
                    };
                    (brand(platform).0.to_owned(), filters)
                }))
                .collect(),
            ),
            ENABLED => Some(
                [
                    (all, None),
                    (t!("commands-filter-enabled"), Some(true)),
                    (t!("commands-filter-disabled"), Some(false)),
                ]
                .into_iter()
                .map(|(label, enabled)| (label, Filters { enabled, ..current }))
                .collect(),
            ),
            _ => None,
        }
    }

    fn enabled_switch(&self, index: usize, name: &str, enabled: bool) -> AnyElement {
        let view = self.view.clone();
        Switch::new(("command-enabled", index))
            .accessibility_label(t!("commands-toggle", name = name))
            .checked(enabled)
            .on_click(move |enabled: &bool, _, cx| {
                let enabled = *enabled;
                view.update(cx, |this, cx| this.set_enabled(index, enabled, cx))
                    .ok();
            })
            .into_any_element()
    }

    fn builtin_switch(
        &self,
        key: usize,
        command: BuiltinCommand,
        name: &str,
        available: bool,
        enabled: bool,
    ) -> AnyElement {
        let view = self.view.clone();
        Switch::new(("command-builtin", key))
            .accessibility_label(t!("commands-toggle", name = name))
            .checked(enabled)
            .disabled(!available)
            .on_click(move |enabled: &bool, _, cx| {
                let enabled = *enabled;
                view.update(cx, |this, cx| {
                    this.set_builtin_enabled(command, enabled, cx);
                })
                .ok();
            })
            .into_any_element()
    }

    /// Los integrados solo se editan: no se pueden eliminar.
    fn builtin_menu(&self, key: usize, command: BuiltinCommand) -> AnyElement {
        let view = self.view.clone();
        pressable(
            ("press-builtin-options", key),
            Button::new(("builtin-options", key))
                .ghost()
                .small()
                .icon(IconName::Ellipsis)
                .accessibility_label(t!("commands-options"))
                .dropdown_menu(move |menu, _, _| {
                    let edit = view.clone();
                    menu.item(PopupMenuItem::new(t!("commands-edit")).on_click(
                        move |_, window, cx| {
                            edit.update(cx, |this, cx| this.open_builtin(command, window, cx))
                                .ok();
                        },
                    ))
                }),
        )
        .into_any_element()
    }

    fn options_menu(&self, index: usize) -> AnyElement {
        let view = self.view.clone();
        pressable(
            ("press-command-options", index),
            Button::new(("command-options", index))
                .ghost()
                .small()
                .icon(IconName::Ellipsis)
                .accessibility_label(t!("commands-options"))
                .dropdown_menu(move |menu, _, _| {
                    let (edit, delete) = (view.clone(), view.clone());
                    menu.item(PopupMenuItem::new(t!("commands-edit")).on_click(
                        move |_, window, cx| {
                            edit.update(cx, |this, cx| this.open_form(Some(index), window, cx))
                                .ok();
                        },
                    ))
                    .item(
                        PopupMenuItem::new(t!("commands-delete")).danger().on_click(
                            move |_, window, cx| {
                                delete
                                    .update(cx, |this, cx| {
                                        this.confirm_delete(index, window, cx);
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

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let name = self.column(col_ix, cx).name;
        let header = h_flex().w_full().gap_1().items_center();
        let Some(options) = self.filter_options(col_ix) else {
            return header.child(name);
        };
        let (view, current) = (self.view.clone(), self.filters);
        // La opción «Todos» es la primera: si no es la actual, la columna está filtrando.
        let active = options.first().is_some_and(|(_, all)| *all != current);
        header.child(name).child(
            Button::new(("command-filter", col_ix))
                .ghost()
                .xsmall()
                .icon(Icon::new(CatalogIcon::Funnel))
                .selected(active)
                .accessibility_label(t!("commands-filter"))
                .dropdown_menu(move |mut menu, _, _| {
                    for (label, filters) in options.clone() {
                        let view = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label)
                                .checked(filters == current)
                                .on_click(move |_, _, cx| {
                                    view.update(cx, |this, cx| this.set_filters(filters, cx))
                                        .ok();
                                }),
                        );
                    }
                    menu
                }),
        )
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some((origin, command)) = self.rows.get(row_ix) else {
            return div().into_any_element();
        };
        let origin = *origin;
        // Las filas integradas no tienen posición propia: sus elementos se identifican por la fila.
        let key = match origin {
            Origin::Custom(index) => index,
            Origin::Builtin { .. } => self.total + row_ix,
        };
        let text = |text: String| div().truncate().child(SharedString::from(text));
        match col_ix {
            NAME => h_flex()
                .gap_1()
                .overflow_hidden()
                .child(text(format!("{}{}", self.prefix, command.name)).font_semibold())
                .when(matches!(origin, Origin::Builtin { .. }), |this| {
                    this.child(
                        Tag::secondary()
                            .rounded_full()
                            .small()
                            .child(t!("commands-builtin")),
                    )
                })
                .into_any_element(),
            RESPONSE => text(command.response.clone()).into_any_element(),
            ALIASES => text(self.aliases(command)).into_any_element(),
            // A toda la altura de la celda: si no, la fila de etiquetas queda pegada arriba.
            ROLE => h_flex()
                .h_full()
                .gap_1()
                .overflow_hidden()
                .children(shown_roles(command).into_iter().map(role_tag))
                .into_any_element(),
            PLATFORM => {
                let mut row = h_flex().h_full().gap_2();
                for (slot, platform) in PLATFORMS.into_iter().enumerate() {
                    if command.platforms.is_empty() || command.platforms.contains(&platform) {
                        let (name, icon, color) = brand(platform);
                        row = row.child(icon_badge(
                            ("command-platform", key * PLATFORMS.len() + slot),
                            Icon::default().path(icon).size_4(),
                            rgb(color).into(),
                            name,
                        ));
                    }
                }
                row.into_any_element()
            }
            COOLDOWN => text(format!("{} s", command.cooldown_seconds)).into_any_element(),
            ENABLED => match origin {
                Origin::Custom(index) => self.enabled_switch(index, &command.name, command.enabled),
                Origin::Builtin {
                    command: builtin,
                    available,
                } => self.builtin_switch(key, builtin, &command.name, available, command.enabled),
            },
            _ => match origin {
                Origin::Custom(index) => self.options_menu(index),
                Origin::Builtin {
                    command: builtin, ..
                } => self.builtin_menu(key, builtin),
            },
        }
    }

    fn cell_label(&self, row_ix: usize, col_ix: usize, _: &App) -> Option<SharedString> {
        let (_, command) = self.rows.get(row_ix)?;
        let label = match col_ix {
            NAME => format!("{}{}", self.prefix, command.name),
            RESPONSE => command.response.clone(),
            ALIASES => self.aliases(command),
            ROLE => shown_roles(command)
                .into_iter()
                .map(role_label)
                .collect::<Vec<_>>()
                .join(", "),
            COOLDOWN => format!("{} s", command.cooldown_seconds),
            _ => return None,
        };
        Some(label.into())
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
            .child(if self.total == 0 {
                t!("commands-empty")
            } else {
                t!("commands-no-matches")
            })
    }
}

/// Vista de la pantalla de Comandos.
pub(crate) struct CommandsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    table: Entity<TableState<CommandsTable>>,
    search: Entity<InputState>,
    filters: Filters,
    /// Ancho de la columna de respuesta, según el hueco disponible.
    response_width: Pixels,
    /// Por qué no se pudo lanzar el último guardado.
    error: Option<String>,
    _subscriptions: [Subscription; 2],
}

impl CommandsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.weak_entity();
        let response_width = px(MIN_RESPONSE);
        let delegate = CommandsTable {
            rows: Vec::new(),
            total: 0,
            prefix: String::new(),
            filters: Filters::default(),
            view,
            columns: columns(response_width),
        };
        let table = cx.new(|cx| {
            TableState::new(delegate, window, cx)
                .col_movable(false)
                .col_selectable(false)
                .sortable(false)
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("commands-search")));
        let observe = cx.observe(&state, |this, _, cx| {
            this.sync_table(cx);
            cx.notify();
        });
        let typed = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.sync_table(cx);
                cx.notify();
            }
        });
        let mut this = Self {
            state,
            bridge,
            table,
            search,
            filters: Filters::default(),
            response_width,
            error: None,
            _subscriptions: [observe, typed],
        };
        this.sync_table(cx);
        this
    }

    /// Pasa a la tabla los comandos que cumplen la búsqueda y los filtros.
    fn sync_table(&mut self, cx: &mut Context<Self>) {
        let commands = current(&self.state, cx);
        let prefix = self.state.read(cx).settings.settings.chat.prefix.clone();
        let query = self.search.read(cx).value();
        let filters = self.filters;
        let builtins = builtin_commands(
            &self.state.read(cx).settings.settings,
            self.bridge.gif_role(),
        );
        let total = commands.len() + builtins.len();
        let rows = commands
            .into_iter()
            .enumerate()
            .map(|(index, command)| (Origin::Custom(index), command))
            .chain(builtins)
            .filter(|(_, command)| is_shown(command, filters, &query, &prefix))
            .collect();
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            delegate.rows = rows;
            delegate.total = total;
            delegate.prefix = prefix;
            delegate.filters = filters;
            cx.notify();
        });
    }

    fn set_filters(&mut self, filters: Filters, cx: &mut Context<Self>) {
        self.filters = filters;
        self.sync_table(cx);
        cx.notify();
    }

    /// Da a la respuesta el ancho que dejan libre las demás columnas.
    fn fit_columns(&mut self, available: Pixels, cx: &mut Context<Self>) {
        // +6.0 absorbe los bordes exteriores de `bordered(true)` sin disparar scroll horizontal.
        let width = (available - px(OTHER_COLUMNS + 6.0)).max(px(MIN_RESPONSE));
        if width == self.response_width {
            return;
        }
        self.response_width = width;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().columns = columns(width);
            table.refresh(cx);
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

    /// La fila de un comando integrado tal como está ahora.
    fn builtin_row(&self, builtin: BuiltinCommand, cx: &App) -> Option<ChatCommand> {
        let settings = &self.state.read(cx).settings.settings;
        let mut command = builtin_commands(settings, self.bridge.gif_role())
            .into_iter()
            .find_map(|(origin, command)| match origin {
                Origin::Builtin { command: found, .. } if found == builtin => Some(command),
                _ => None,
            })?;
        // La fila muestra si responde ahora; lo que se edita es la regla.
        command.enabled = settings
            .chat
            .builtins
            .get(&builtin)
            .is_none_or(|rule| rule.enabled);
        Some(command)
    }

    fn set_builtin_enabled(
        &mut self,
        builtin: BuiltinCommand,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(command) = self.builtin_row(builtin, cx) else {
            return;
        };
        self.error = self
            .bridge
            .save_builtin(builtin, rule_of(&command, enabled))
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    fn open_builtin(
        &mut self,
        builtin: BuiltinCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(command) = self.builtin_row(builtin, cx) else {
            return;
        };
        let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
        let form = cx.new(|cx| {
            let mut form = CommandForm::new(state, bridge, None, Some(command), window, cx);
            form.builtin = Some(builtin);
            form
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(t!("commands-edit-title"))
                .width(px(560.0))
                .child(form.clone())
        });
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
                .width(px(560.0))
                .child(form.clone())
        });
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
        let (danger, muted) = (cx.theme().danger, cx.theme().muted_foreground);
        let error = self
            .error
            .clone()
            .or_else(|| self.state.read(cx).settings.reload_error.clone());
        let delegate = self.table.read(cx).delegate();
        let count = t!(
            "commands-count",
            shown = delegate.rows.len(),
            total = delegate.total
        );
        let toolbar = Toolbar::new("commands-toolbar")
            .w_full()
            .content(
                div().flex_1().child(
                    Input::new(&self.search)
                        .prefix(Icon::new(IconName::Search))
                        .cleanable(true),
                ),
            )
            .content(div().text_sm().text_color(muted).child(count))
            .when(self.filters != Filters::default(), |toolbar| {
                toolbar.content(pressable(
                    "press-command-clear-filters",
                    Button::new("command-clear-filters")
                        .ghost()
                        .label(t!("commands-clear-filters"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_filters(Filters::default(), cx);
                        })),
                ))
            })
            .content(pressable(
                "press-command-new",
                Button::new("command-new")
                    .primary()
                    .icon(IconName::Plus)
                    .label(t!("commands-new"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_form(None, window, cx);
                    })),
            ));
        let view = cx.weak_entity();
        v_flex()
            .id("commands")
            .size_full()
            .px_4()
            .pb_4()
            .gap_2()
            .child(toolbar)
            .when_some(error, |this, error| {
                this.child(div().flex_shrink_0().text_color(danger).child(error))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        DataTable::new(&self.table)
                            .bordered(true)
                            .accessibility_label(t!("commands-table-label")),
                    )
                    // Se aplica al terminar el dibujo: un cambio durante él no pide otro fotograma.
                    .on_prepaint(move |bounds, window, cx| {
                        window.defer(cx, move |_, cx| {
                            view.update(cx, |this, cx| this.fit_columns(bounds.size.width, cx))
                                .ok();
                        });
                    }),
            )
    }
}

/// Contenido del diálogo de alta y edición, en dos pestañas.
struct CommandForm {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    index: Option<usize>,
    /// El comando integrado que se edita; su nombre y su respuesta no cambian.
    builtin: Option<BuiltinCommand>,
    /// Pestaña visible: 0 es General y 1 es Avanzado.
    tab: usize,
    name: Entity<InputState>,
    aliases: Entity<InputState>,
    response: Entity<TextareaState>,
    cooldown: Entity<InputState>,
    roles: Entity<ComboboxState<Vec<SharedString>>>,
    pattern: Entity<TextareaState>,
    use_pattern: bool,
    enabled: bool,
    platforms: Vec<Platform>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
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
        let command = command.as_ref();
        let name = command.map(|c| c.name.clone()).unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let aliases = command.map(|c| c.aliases.join(", ")).unwrap_or_default();
        let aliases = cx.new(|cx| InputState::new(window, cx).default_value(aliases));
        let response = command.map(|c| c.response.clone()).unwrap_or_default();
        let response = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(5)
                .default_value(response)
        });
        let cooldown = command.map_or(5, |c| c.cooldown_seconds).to_string();
        let cooldown = cx.new(|cx| {
            InputState::new(window, cx)
                .step(1.0)
                .min(0.0)
                .max(MAX_COMMAND_COOLDOWN_SECONDS as f64)
                .default_value(cooldown)
        });
        let selected = ASSIGNABLE_ROLES
            .iter()
            .enumerate()
            .filter(|(_, role)| command.is_some_and(|c| c.allowed_roles.contains(role)))
            .map(|(row, _)| IndexPath::new(row))
            .collect();
        let labels: Vec<SharedString> = ASSIGNABLE_ROLES
            .iter()
            .map(|role| role_label(*role).into())
            .collect();
        let roles = cx.new(|cx| ComboboxState::new(labels, selected, window, cx).multiple(true));
        let saved = command.and_then(|c| c.pattern.clone());
        let use_pattern = saved.is_some();
        let pattern = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(4)
                .placeholder(r"(?i)\b(hola|buenas)\b")
                .default_value(saved.unwrap_or_default())
        });
        pattern.update(cx, highlight_pattern);
        response.update(cx, mark_variables);
        let subscriptions = vec![
            cx.subscribe(&pattern, |_, pattern, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    pattern.update(cx, highlight_pattern);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&name, window, |_, name, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    name.update(cx, |state, cx| {
                        let value = state.value();
                        let clean = sanitize_name(&value);
                        if clean.as_str() != &*value {
                            let cursor = sanitize_name(&value[..state.cursor()]).len();
                            state.set_value(clean, window, cx);
                            state.set_selected_range(cursor..cursor, cx);
                        }
                    });
                }
            }),
            cx.subscribe(&response, |_, response, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    response.update(cx, mark_variables);
                    cx.notify();
                }
            }),
        ];
        Self {
            _subscriptions: subscriptions,
            state,
            bridge,
            index,
            builtin: None,
            tab: 0,
            name,
            aliases,
            response,
            cooldown,
            roles,
            pattern,
            use_pattern,
            enabled: command.is_none_or(|c| c.enabled),
            // Sin lista guardada vale para todas: se muestran todas marcadas.
            platforms: command
                .filter(|c| !c.platforms.is_empty())
                .map_or_else(|| PLATFORMS.to_vec(), |c| c.platforms.clone()),
            error: None,
        }
    }

    /// El comando que describen los campos, o por qué no se puede armar.
    fn command(&self, cx: &App) -> Result<ChatCommand, String> {
        let cooldown_seconds = self
            .cooldown
            .read(cx)
            .value()
            .trim()
            .parse::<u64>()
            .map_err(|_| t!("commands-cooldown-invalid"))?;
        let labels = self.roles.read(cx).selected_values();
        let allowed_roles = ASSIGNABLE_ROLES
            .into_iter()
            .filter(|role| {
                labels
                    .iter()
                    .any(|label| label.as_ref() == role_label(*role))
            })
            .collect();
        if self.platforms.is_empty() {
            return Err(t!("commands-platforms-required"));
        }
        let pattern = if self.use_pattern {
            let pattern = self.pattern.read(cx).value().replace(['\r', '\n'], "");
            check_pattern(&pattern)?;
            Some(pattern)
        } else {
            None
        };
        Ok(ChatCommand {
            name: sanitize_name(self.name.read(cx).value().trim()),
            aliases: parse_aliases(&self.aliases.read(cx).value()),
            // El chat no admite saltos de línea.
            response: self
                .response
                .read(cx)
                .value()
                .replace(['\r', '\n'], " ")
                .trim()
                .to_owned(),
            enabled: self.enabled,
            // Todas marcadas se guarda como lista vacía.
            platforms: if PLATFORMS.iter().all(|p| self.platforms.contains(p)) {
                Vec::new()
            } else {
                self.platforms.clone()
            },
            allowed_roles,
            pattern,
            cooldown_seconds,
        })
    }

    /// Valida contra el resto de comandos; si todo vale, guarda y cierra el diálogo.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prefix = self.state.read(cx).settings.settings.chat.prefix.clone();
        let result = self.command(cx).and_then(|command| {
            if let Some(builtin) = self.builtin {
                return self.save_builtin(builtin, &prefix, &command, cx);
            }
            let commands = with_command(current(&self.state, cx), self.index, command);
            check_commands(&prefix, &commands)?;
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

    /// Valida los alias de un integrado contra los demás nombres y guarda su regla.
    fn save_builtin(
        &self,
        builtin: BuiltinCommand,
        prefix: &str,
        command: &ChatCommand,
        cx: &App,
    ) -> Result<(), String> {
        check_commands(prefix, std::slice::from_ref(command))?;
        let settings = &self.state.read(cx).settings.settings;
        let others: Vec<ChatCommand> = builtin_commands(settings, self.bridge.gif_role())
            .into_iter()
            .filter(|(origin, _)| {
                !matches!(origin, Origin::Builtin { command: other, .. } if *other == builtin)
            })
            .map(|(_, other)| other)
            .chain(current(&self.state, cx))
            .collect();
        let taken = command.aliases.iter().find(|alias| {
            others.iter().any(|other| {
                std::iter::once(&other.name)
                    .chain(&other.aliases)
                    .any(|name| name.eq_ignore_ascii_case(alias))
            })
        });
        if let Some(alias) = taken {
            return Err(t!("commands-builtin-alias-taken", name = alias.as_str()));
        }
        self.bridge
            .save_builtin(builtin, rule_of(command, command.enabled))
            .map_err(|error| error.to_string())
    }

    fn platform_boxes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = h_flex().gap_4();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            row = row.child(
                Checkbox::new(("command-platform-box", index))
                    .label(brand(platform).0)
                    .checked(self.platforms.contains(&platform))
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        this.platforms.retain(|other| *other != platform);
                        if *checked {
                            this.platforms.push(platform);
                        }
                        cx.notify();
                    })),
            );
        }
        row
    }

    /// Botones que insertan una variable donde está el cursor.
    fn variable_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = h_flex().gap_2().items_center().child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(t!("commands-variables")),
        );
        for (index, variable) in VARIABLES.into_iter().enumerate() {
            row = row.child(
                Button::new(("command-variable", index))
                    .outline()
                    .xsmall()
                    .label(variable)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.response.update(cx, |state, cx| {
                            let token = InlineToken::new(variable, variable);
                            state.replace_with_token(token, window, cx).ok();
                            state.focus(window, cx);
                        });
                        cx.notify();
                    })),
            );
        }
        row
    }

    /// Cómo se verá la respuesta en el chat, con las variables resaltadas.
    fn preview(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let platform = PLATFORMS
            .into_iter()
            .find(|platform| self.platforms.contains(platform))
            .map_or_else(String::new, |platform| brand(platform).0.to_lowercase());
        let (text, ranges) = preview(&self.response.read(cx).value(), &platform);
        let style = HighlightStyle {
            color: Some(theme.primary),
            font_weight: Some(FontWeight::BOLD),
            ..HighlightStyle::default()
        };
        v_flex()
            .gap_1()
            .p_2()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t!("commands-preview")),
            )
            .child(
                div().text_sm().child(
                    StyledText::new(text)
                        .with_highlights(ranges.into_iter().map(|range| (range, style))),
                ),
            )
    }

    fn general(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let prefix = self.state.read(cx).settings.settings.chat.prefix.clone();
        v_flex()
            .gap_2()
            .child(label(t!("commands-name")))
            .child(
                Input::new(&self.name)
                    .prefix(div().text_color(muted).child(prefix))
                    .disabled(self.builtin.is_some()),
            )
            .child(label(t!("commands-response")))
            .map(|this| {
                if self.builtin.is_some() {
                    let response = self.response.read(cx).value().to_string();
                    this.child(div().text_sm().text_color(muted).child(response))
                } else {
                    this.child(
                        Textarea::new(&self.response).token(|token, _, _| InputToken::new(token)),
                    )
                    .child(self.variable_buttons(cx))
                    .child(self.preview(cx))
                }
            })
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("commands-cooldown")))
                            .child(NumberInput::new(&self.cooldown)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("commands-role")))
                            .child(Combobox::new(&self.roles).placeholder(t!("commands-everyone"))),
                    ),
            )
            .child(
                Checkbox::new("command-active")
                    .label(t!("commands-active"))
                    .checked(self.enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.enabled = *checked;
                        cx.notify();
                    })),
            )
    }

    fn advanced(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let value = self.pattern.read(cx).value();
        let invalid = (!value.is_empty())
            .then(|| check_pattern(&value).err())
            .flatten();
        v_flex()
            .gap_2()
            .child(label(t!("commands-aliases")))
            .child(Input::new(&self.aliases).disabled(self.use_pattern))
            .child(label(t!("commands-platforms")))
            .child(self.platform_boxes(cx))
            .when(self.builtin.is_none(), |this| {
                this.child(
                    Checkbox::new("command-use-pattern")
                        .label(t!("commands-use-pattern"))
                        .checked(self.use_pattern)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.use_pattern = *checked;
                            cx.notify();
                        })),
                )
            })
            .when(self.use_pattern, |this| {
                this.child(Textarea::new(&self.pattern))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("commands-pattern-help")),
                    )
                    .when_some(invalid, |this, error| {
                        this.child(div().text_xs().text_color(danger).child(error))
                    })
            })
    }
}

/// Colorea la sintaxis de la expresión regular del campo.
fn highlight_pattern(state: &mut TextareaState, cx: &mut Context<TextareaState>) {
    let theme = cx.theme();
    let colors = [theme.warning, theme.info, theme.success, theme.danger];
    let decorations = pattern_spans(&state.value())
        .into_iter()
        .map(|(range, part)| {
            let style = HighlightStyle {
                color: Some(colors[part as usize]),
                ..HighlightStyle::default()
            };
            TextDecoration::new(range, style)
        })
        .collect();
    state.set_decorations(decorations, cx);
}

/// Clase de cada trozo resaltado de una expresión regular.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PatternPart {
    Escape,
    Group,
    Quantifier,
    Anchor,
}

/// Escapes, grupos, cuantificadores y anclas de `pattern`; el resto es texto literal.
fn pattern_spans(pattern: &str) -> Vec<(Range<usize>, PatternPart)> {
    let mut spans = Vec::new();
    let mut chars = pattern.char_indices();
    while let Some((start, c)) = chars.next() {
        let mut end = start + c.len_utf8();
        let part = match c {
            '\\' => {
                if let Some((at, next)) = chars.next() {
                    end = at + next.len_utf8();
                }
                PatternPart::Escape
            }
            '(' | ')' | '|' | '[' | ']' => PatternPart::Group,
            '*' | '+' | '?' | '{' | '}' => PatternPart::Quantifier,
            '^' | '$' | '.' => PatternPart::Anchor,
            _ => continue,
        };
        spans.push((start..end, part));
    }
    spans
}

fn label(text: String) -> gpui_kit::Div {
    div().text_sm().font_semibold().child(text)
}

impl Render for CommandForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let tabs = TabBar::new("command-tabs")
            .underline()
            .selected_index(self.tab)
            .child(Tab::new().label(t!("commands-tab-general")))
            .child(Tab::new().label(t!("commands-tab-advanced")))
            .on_click(cx.listener(|this, tab: &usize, _, cx| {
                this.tab = *tab;
                cx.notify();
            }));
        let body = match self.tab {
            0 => self.general(cx).into_any_element(),
            _ => self.advanced(cx).into_any_element(),
        };
        v_flex()
            .gap_3()
            .child(tabs)
            // Alto mínimo común para que el diálogo no salte al cambiar de pestaña.
            .child(div().min_h(px(460.0)).child(body))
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
    fn los_alias_se_separan_por_comas_y_se_limpian() {
        assert_eq!(parse_aliases(" !a, ,b c,"), ["a", "b_c"]);
    }

    #[test]
    fn el_nombre_solo_admite_letras_numeros_y_guion_bajo() {
        assert_eq!(sanitize_name("!mi año-2 $ok"), "mi_año2_ok");
    }

    #[test]
    fn la_previsualizacion_sustituye_y_marca_las_variables() {
        let (text, ranges) = preview("Hola {user} en {platform}", "kick");
        assert_eq!(text, "Hola Espectador en kick");
        assert_eq!(ranges, [5..15, 19..23]);
    }

    #[test]
    fn la_regex_se_trocea_por_su_sintaxis() {
        let parts = pattern_spans(r"\ba+");
        assert_eq!(
            parts,
            [(0..2, PatternPart::Escape), (3..4, PatternPart::Quantifier)]
        );
    }

    #[test]
    fn la_busqueda_y_los_filtros_se_combinan() {
        let command = ChatCommand {
            name: "discord".to_owned(),
            aliases: vec!["dc".to_owned()],
            response: "Enlace".to_owned(),
            enabled: true,
            platforms: vec![Platform::Kick],
            allowed_roles: vec![MinimumChatRole::Vip],
            pattern: None,
            cooldown_seconds: 5,
        };
        let none = Filters::default();
        assert!(is_shown(&command, none, "!DC", "!"));
        assert!(is_shown(&command, none, "enlace", "!"));
        assert!(!is_shown(&command, none, "hola", "!"));
        let twitch = Filters {
            platform: Some(Platform::Twitch),
            ..none
        };
        assert!(!is_shown(&command, twitch, "", "!"));
    }
}
