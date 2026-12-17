//! Pantalla de Widgets: un carrusel de sugerencias, los once widgets del overlay en una cuadrícula y, al abrir uno, otra
//! pantalla con su configuración y una vista previa dibujada con componentes nativos (D4 del diseño 016).
//!
//! La vista solo convierte el texto de los campos en `OverlaySettings` y se lo entrega al engine, que valida los rangos y
//! guarda `settings.toml`. Esa conversión, la lista de sugerencias y los valores iniciales se prueban sin GPUI. Los
//! widgets se aplican en vivo al guardar; el servidor de overlays lee su puerto y su token al arrancar.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::grid_fillers;
use crate::{
    assets::brand,
    bridge::EngineBridge,
    models::{PLATFORMS, UiState},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Selectable as _, Sizable as _, StyledExt,
    button::{Button, ButtonVariants as _},
    carousel::{
        Carousel, CarouselContent, CarouselItem, CarouselNext, CarouselPrevious, CarouselState,
    },
    h_flex,
    input::{Input, InputEvent, InputState, NumberInput},
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, IntoElement, ParentElement,
    Render, Rgba, Styled, Subscription, WeakEntity, Window, div, prelude::*, px, rgb, rgba,
};
use std::rc::Rc;
use syon_app::{
    ChatUserFilter, MinimumChatRole, OverlayAccent, OverlayAppearanceSettings, OverlaySettings,
    OverlayTheme, OverlayWidgetStyle, OverlayWidgetsSettings, Widget,
};
use syon_domain::Platform;

/// Medidas de las tarjetas de la cuadrícula.
const CARD_WIDTH: f32 = 240.0;
const CARD_HEIGHT: f32 = 210.0;
/// Ancho de cada sugerencia del carrusel; caben varias a la vez y el resto se ve al desplazarlo.
const SUGGESTION_WIDTH: f32 = 300.0;
/// Sugerencias que muestra el carrusel como mucho.
const MAX_SUGGESTIONS: usize = 6;
/// Widgets que se sugieren cuando ya están todos activos, en este orden.
const FEATURED: [Widget; 6] = [
    Widget::Chatters,
    Widget::Poll,
    Widget::Deaths,
    Widget::Timer,
    Widget::EmoteCombo,
    Widget::Shoutout,
];
/// Roles que se pueden exigir para los comandos de los widgets, de menos a más.
const ROLES: [MinimumChatRole; 5] = [
    MinimumChatRole::Everyone,
    MinimumChatRole::Subscriber,
    MinimumChatRole::Vip,
    MinimumChatRole::Moderator,
    MinimumChatRole::Broadcaster,
];
const THEMES: [OverlayTheme; 3] = [
    OverlayTheme::Dark,
    OverlayTheme::Light,
    OverlayTheme::Minimal,
];

/// Icono de cada widget.
const fn widget_icon(widget: Widget) -> CatalogIcon {
    match widget {
        Widget::Shoutout => CatalogIcon::Megaphone,
        Widget::EmoteCombo => CatalogIcon::Flame,
        Widget::Poll => CatalogIcon::Vote,
        Widget::Deaths => CatalogIcon::Skull,
        Widget::Score => CatalogIcon::Trophy,
        Widget::Pinned => CatalogIcon::Pin,
        Widget::Chatters => CatalogIcon::Users,
        Widget::Clock => CatalogIcon::Clock,
        Widget::Timer => CatalogIcon::Hourglass,
        Widget::Stopwatch => CatalogIcon::Timer,
        Widget::EmoteExplosion => CatalogIcon::Sparkles,
    }
}

pub(crate) fn widget_title(widget: Widget) -> String {
    match widget {
        Widget::Shoutout => t!("widget-shoutout"),
        Widget::EmoteCombo => t!("widget-emote-combo"),
        Widget::Poll => t!("widget-poll"),
        Widget::Deaths => t!("widget-deaths"),
        Widget::Score => t!("widget-score"),
        Widget::Pinned => t!("widget-pinned"),
        Widget::Chatters => t!("widget-chatters"),
        Widget::Clock => t!("widget-clock"),
        Widget::Timer => t!("widget-timer"),
        Widget::Stopwatch => t!("widget-stopwatch"),
        Widget::EmoteExplosion => t!("widget-emote-explosion"),
    }
}

pub(crate) fn widget_description(widget: Widget) -> String {
    match widget {
        Widget::Shoutout => t!("widget-shoutout-description"),
        Widget::EmoteCombo => t!("widget-emote-combo-description"),
        Widget::Poll => t!("widget-poll-description"),
        Widget::Deaths => t!("widget-deaths-description"),
        Widget::Score => t!("widget-score-description"),
        Widget::Pinned => t!("widget-pinned-description"),
        Widget::Chatters => t!("widget-chatters-description"),
        Widget::Clock => t!("widget-clock-description"),
        Widget::Timer => t!("widget-timer-description"),
        Widget::Stopwatch => t!("widget-stopwatch-description"),
        Widget::EmoteExplosion => t!("widget-emote-explosion-description"),
    }
}

fn role_label(role: MinimumChatRole) -> String {
    match role {
        MinimumChatRole::Everyone => t!("widgets-role-everyone"),
        MinimumChatRole::Subscriber => t!("widgets-role-subscriber"),
        MinimumChatRole::Vip => t!("widgets-role-vip"),
        MinimumChatRole::Moderator => t!("widgets-role-moderator"),
        MinimumChatRole::Broadcaster => t!("widgets-role-broadcaster"),
    }
}

fn theme_label(theme: OverlayTheme) -> String {
    match theme {
        OverlayTheme::Dark => t!("widgets-theme-dark"),
        OverlayTheme::Light => t!("widgets-theme-light"),
        OverlayTheme::Minimal => t!("widgets-theme-minimal"),
    }
}

fn style_label(style: OverlayWidgetStyle) -> String {
    match style {
        OverlayWidgetStyle::Solid => t!("widgets-style-solid"),
        OverlayWidgetStyle::Dark => t!("widgets-style-dark"),
    }
}

fn accent_label(accent: OverlayAccent) -> String {
    match accent {
        OverlayAccent::Auto => t!("widgets-accent-auto"),
        OverlayAccent::Mint => t!("widgets-accent-mint"),
        OverlayAccent::Red => t!("widgets-accent-red"),
        OverlayAccent::Orange => t!("widgets-accent-orange"),
        OverlayAccent::Blue => t!("widgets-accent-blue"),
        OverlayAccent::Violet => t!("widgets-accent-violet"),
        OverlayAccent::Pink => t!("widgets-accent-pink"),
        OverlayAccent::Yellow => t!("widgets-accent-yellow"),
    }
}

/// Una línea del manual de un widget.
struct ManualLine {
    /// Cómo se escribe: un comando de chat o un parámetro de la dirección.
    usage: String,
    /// Para qué sirve.
    help: String,
}

/// Los comandos de chat de `widget`, con el prefijo y el nombre que haya guardados. Sin comandos, vacío.
fn manual_commands(
    widget: Widget,
    widgets: &OverlayWidgetsSettings,
    prefix: &str,
) -> Vec<ManualLine> {
    let Some(name) = command(widgets, widget) else {
        return Vec::new();
    };
    let base = format!("{prefix}{name}");
    let line = |suffix: &str, help: String| ManualLine {
        usage: if suffix.is_empty() {
            base.clone()
        } else {
            format!("{base} {suffix}")
        },
        help,
    };
    match widget {
        Widget::Timer => vec![
            line("5m", t!("widgets-help-timer-start")),
            line("pause", t!("widgets-help-timer-pause")),
            line("resume", t!("widgets-help-timer-resume")),
            line("stop", t!("widgets-help-timer-stop")),
        ],
        Widget::Stopwatch => vec![
            line("", t!("widgets-help-stopwatch-toggle")),
            line("start", t!("widgets-help-stopwatch-start")),
            line("pause", t!("widgets-help-stopwatch-pause")),
            line("resume", t!("widgets-help-stopwatch-resume")),
            line("reset", t!("widgets-help-stopwatch-reset")),
        ],
        Widget::Score => vec![
            line("", t!("widgets-help-score-show")),
            line("win 2", t!("widgets-help-score-win")),
            line("loss 2", t!("widgets-help-score-loss")),
            line("set 3 1", t!("widgets-help-score-set")),
            line("reset", t!("widgets-help-score-reset")),
        ],
        Widget::Deaths => vec![
            line("", t!("widgets-help-deaths-show")),
            line("+", t!("widgets-help-deaths-plus")),
            line("-", t!("widgets-help-deaths-minus")),
            line("add 3", t!("widgets-help-deaths-add")),
            line("set 10", t!("widgets-help-deaths-set")),
            line("reset", t!("widgets-help-deaths-reset")),
        ],
        Widget::Chatters => vec![
            line("", t!("widgets-help-chatters-show")),
            line("reset", t!("widgets-help-chatters-reset")),
        ],
        Widget::Shoutout => vec![line("canal", t!("widgets-help-shoutout"))],
        Widget::EmoteCombo => vec![line("", t!("widgets-help-combo"))],
        Widget::Poll | Widget::Pinned | Widget::Clock | Widget::EmoteExplosion => Vec::new(),
    }
}

/// Los parámetros que `widget` acepta en su dirección, además de `theme` y `size`.
fn manual_options(widget: Widget) -> Vec<ManualLine> {
    let line = |usage: &str, help: String| ManualLine {
        usage: usage.to_owned(),
        help,
    };
    match widget {
        Widget::Clock => vec![
            line("hours=12", t!("widgets-opt-hours")),
            line("seconds=0", t!("widgets-opt-seconds")),
            line("style=dark", t!("widgets-opt-style")),
        ],
        Widget::Timer | Widget::Stopwatch | Widget::Deaths => {
            vec![line("label=Texto", t!("widgets-opt-label"))]
        }
        Widget::Score => vec![
            line("wins=Nombre", t!("widgets-opt-wins")),
            line("losses=Nombre", t!("widgets-opt-losses")),
        ],
        Widget::Chatters => vec![
            line("label=Texto", t!("widgets-opt-label")),
            line("style=dark", t!("widgets-opt-style")),
        ],
        Widget::Poll | Widget::Pinned => vec![line("style=dark", t!("widgets-opt-style"))],
        Widget::Shoutout | Widget::EmoteCombo => {
            vec![line("duration=8", t!("widgets-opt-duration"))]
        }
        Widget::EmoteExplosion => Vec::new(),
    }
}

/// Lo que hace falta saber de un widget que no se controla por comandos.
fn manual_note(widget: Widget) -> Option<String> {
    match widget {
        Widget::Clock => Some(t!("widgets-note-clock")),
        Widget::Poll => Some(t!("widgets-note-poll")),
        Widget::Pinned => Some(t!("widgets-note-pinned")),
        Widget::EmoteExplosion => Some(t!("widgets-note-explosion")),
        _ => None,
    }
}

/// Sugerencias del carrusel: primero los widgets desactivados (para descubrirlos), después los destacados; sin repetir y
/// como mucho [`MAX_SUGGESTIONS`].
fn suggestions(enabled: &[Widget]) -> Vec<Widget> {
    let mut list: Vec<Widget> = Widget::ALL
        .into_iter()
        .filter(|widget| !enabled.contains(widget))
        .collect();
    for widget in FEATURED {
        if !list.contains(&widget) {
            list.push(widget);
        }
    }
    list.truncate(MAX_SUGGESTIONS);
    list
}

/// Los bots del top de chatters tras editar el campo de nombres (separados por comas). Las entradas con id no se
/// muestran en el campo y se conservan tal cual.
fn bot_users(previous: &[ChatUserFilter], names: &str) -> Vec<ChatUserFilter> {
    previous
        .iter()
        .filter(|user| user.author_id.is_some())
        .cloned()
        .chain(
            names
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(|name| ChatUserFilter {
                    author_id: None,
                    name: Some(name.to_owned()),
                }),
        )
        .collect()
}

/// Comando de chat del widget, si tiene.
fn command(widgets: &OverlayWidgetsSettings, widget: Widget) -> Option<&String> {
    match widget {
        Widget::Shoutout => Some(&widgets.shoutout_command),
        Widget::EmoteCombo => Some(&widgets.combo_command),
        Widget::Deaths => Some(&widgets.death_command),
        Widget::Score => Some(&widgets.score_command),
        Widget::Chatters => Some(&widgets.chatters_command),
        Widget::Timer => Some(&widgets.timer_command),
        Widget::Stopwatch => Some(&widgets.stopwatch_command),
        Widget::Poll | Widget::Pinned | Widget::Clock | Widget::EmoteExplosion => None,
    }
}

fn command_mut(widgets: &mut OverlayWidgetsSettings, widget: Widget) -> Option<&mut String> {
    match widget {
        Widget::Shoutout => Some(&mut widgets.shoutout_command),
        Widget::EmoteCombo => Some(&mut widgets.combo_command),
        Widget::Deaths => Some(&mut widgets.death_command),
        Widget::Score => Some(&mut widgets.score_command),
        Widget::Chatters => Some(&mut widgets.chatters_command),
        Widget::Timer => Some(&mut widgets.timer_command),
        Widget::Stopwatch => Some(&mut widgets.stopwatch_command),
        Widget::Poll | Widget::Pinned | Widget::Clock | Widget::EmoteExplosion => None,
    }
}

/// Campos de texto propios de cada widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Command,
    ShoutoutResponse,
    MinCombo,
    ComboTimeout,
    TopCount,
    RetainedDays,
    BotUsers,
    MinEmotes,
    Particles,
}

impl Field {
    fn label(self) -> String {
        match self {
            Self::Command => t!("widgets-field-command"),
            Self::ShoutoutResponse => t!("widgets-field-shoutout-response"),
            Self::MinCombo => t!("widgets-field-min-combo"),
            Self::ComboTimeout => t!("widgets-field-combo-timeout"),
            Self::TopCount => t!("widgets-field-top-count"),
            Self::RetainedDays => t!("widgets-field-retained-days"),
            Self::BotUsers => t!("widgets-field-bot-users"),
            Self::MinEmotes => t!("widgets-field-min-emotes"),
            Self::Particles => t!("widgets-field-particles"),
        }
    }

    /// Si el campo es un número (se dibuja con flechas).
    const fn is_number(self) -> bool {
        matches!(
            self,
            Self::MinCombo
                | Self::ComboTimeout
                | Self::TopCount
                | Self::RetainedDays
                | Self::MinEmotes
                | Self::Particles
        )
    }
}

/// Los campos de texto que pide cada widget, en el orden en que se muestran.
fn fields(widget: Widget) -> &'static [Field] {
    match widget {
        Widget::Shoutout => &[Field::Command, Field::ShoutoutResponse],
        Widget::EmoteCombo => &[Field::Command, Field::MinCombo, Field::ComboTimeout],
        Widget::Chatters => &[
            Field::Command,
            Field::TopCount,
            Field::RetainedDays,
            Field::BotUsers,
        ],
        Widget::Deaths | Widget::Score | Widget::Timer | Widget::Stopwatch => &[Field::Command],
        Widget::EmoteExplosion => &[Field::MinEmotes, Field::Particles],
        Widget::Poll | Widget::Pinned | Widget::Clock => &[],
    }
}

/// Lo que hay en el formulario de un widget, tal cual.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FormValues {
    enabled: bool,
    /// Texto de cada campo de [`fields`], en el mismo orden.
    texts: Vec<(Field, String)>,
    include_commands: bool,
    platforms: Vec<Platform>,
    role: MinimumChatRole,
    theme: OverlayTheme,
    size: String,
}

impl FormValues {
    fn text(&self, field: Field) -> &str {
        self.texts
            .iter()
            .find(|(f, _)| *f == field)
            .map_or("", |(_, text)| text.as_str())
    }
}

/// Qué no se pudo entender del formulario.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FormError {
    /// El campo (su etiqueta) no es un número entero válido.
    InvalidNumber(String),
    /// El campo (su etiqueta) no puede quedar vacío.
    Empty(String),
    /// La explosión necesita al menos una plataforma.
    NoPlatforms,
}

impl FormError {
    fn message(&self) -> String {
        match self {
            Self::InvalidNumber(field) => t!("widgets-form-invalid-number", field = field.as_str()),
            Self::Empty(field) => t!("widgets-form-empty", field = field.as_str()),
            Self::NoPlatforms => t!("widgets-form-no-platforms"),
        }
    }
}

fn number<T: std::str::FromStr>(text: &str, label: String) -> Result<T, FormError> {
    text.trim()
        .parse()
        .map_err(|_| FormError::InvalidNumber(label))
}

/// El texto inicial de un campo con los ajustes actuales.
fn initial_text(widget: Widget, field: Field, overlay: &OverlaySettings) -> String {
    let widgets = &overlay.widgets;
    match field {
        Field::Command => command(widgets, widget).cloned().unwrap_or_default(),
        Field::ShoutoutResponse => widgets.shoutout_response.clone(),
        Field::MinCombo => widgets.combo.min_combo.to_string(),
        Field::ComboTimeout => widgets.combo.timeout_seconds.to_string(),
        Field::TopCount => widgets.chatters.top_count.to_string(),
        Field::RetainedDays => widgets.chatters.retained_days.to_string(),
        // Solo los nombres: los filtrados por id no se ven aquí y se conservan al guardar.
        Field::BotUsers => widgets
            .chatters
            .bot_users
            .iter()
            .filter(|user| user.author_id.is_none())
            .filter_map(|user| user.name.clone())
            .collect::<Vec<_>>()
            .join(", "),
        Field::MinEmotes => overlay.emote_explosion.min_emotes.to_string(),
        Field::Particles => overlay.emote_explosion.particles.to_string(),
    }
}

/// El formulario de `widget` relleno con los ajustes actuales.
fn initial_values(widget: Widget, overlay: &OverlaySettings) -> FormValues {
    FormValues {
        enabled: overlay.widgets.is_enabled(widget),
        texts: fields(widget)
            .iter()
            .map(|field| (*field, initial_text(widget, *field, overlay)))
            .collect(),
        include_commands: overlay.widgets.chatters.include_commands,
        platforms: overlay.emote_explosion.platforms.clone(),
        role: overlay.widgets.minimum_role,
        theme: overlay.appearance.theme,
        size: overlay.appearance.size.to_string(),
    }
}

/// Devuelve una copia de `overlay` con `widget` encendido o apagado, conservando el orden de `Widget::ALL`.
fn with_widget_enabled(
    overlay: &OverlaySettings,
    widget: Widget,
    enabled: bool,
) -> OverlaySettings {
    let mut next = overlay.clone();
    next.widgets.enabled = Widget::ALL
        .into_iter()
        .filter(|other| {
            if *other == widget {
                enabled
            } else {
                overlay.widgets.is_enabled(*other)
            }
        })
        .collect();
    next
}

/// Los ajustes de los overlays tras aplicar el formulario de `widget` sobre `overlay`. Los rangos (combo de 2 a 100,
/// tamaño de 25 a 200…) los comprueba el engine al guardar; aquí solo se entiende el texto.
fn apply(
    widget: Widget,
    values: &FormValues,
    overlay: &OverlaySettings,
) -> Result<OverlaySettings, FormError> {
    let mut next = with_widget_enabled(overlay, widget, values.enabled);
    next.widgets.minimum_role = values.role;
    next.appearance.theme = values.theme;
    next.appearance.size = number(&values.size, t!("widgets-size"))?;
    for field in fields(widget) {
        let text = values.text(*field).trim();
        match field {
            Field::Command if text.trim_start_matches('!').is_empty() => {
                return Err(FormError::Empty(field.label()));
            }
            Field::ShoutoutResponse if text.is_empty() => {
                return Err(FormError::Empty(field.label()));
            }
            Field::Command => {
                if let Some(command) = command_mut(&mut next.widgets, widget) {
                    text.trim_start_matches('!').clone_into(command);
                }
            }
            Field::ShoutoutResponse => text.clone_into(&mut next.widgets.shoutout_response),
            Field::MinCombo => next.widgets.combo.min_combo = number(text, field.label())?,
            Field::ComboTimeout => {
                next.widgets.combo.timeout_seconds = number(text, field.label())?;
            }
            Field::TopCount => next.widgets.chatters.top_count = number(text, field.label())?,
            Field::RetainedDays => {
                next.widgets.chatters.retained_days = number(text, field.label())?;
            }
            Field::BotUsers => {
                next.widgets.chatters.bot_users =
                    bot_users(&overlay.widgets.chatters.bot_users, text);
            }
            Field::MinEmotes => next.emote_explosion.min_emotes = number(text, field.label())?,
            Field::Particles => next.emote_explosion.particles = number(text, field.label())?,
        }
    }
    match widget {
        Widget::Chatters => next.widgets.chatters.include_commands = values.include_commands,
        Widget::EmoteExplosion => {
            if values.platforms.is_empty() {
                return Err(FormError::NoPlatforms);
            }
            next.emote_explosion.platforms = PLATFORMS
                .into_iter()
                .filter(|platform| values.platforms.contains(platform))
                .collect();
        }
        _ => {}
    }
    Ok(next)
}

/// Dirección de la página del widget (con el token), si el engine la dio.
fn page_url(state: &UiState, widget: Widget) -> Option<String> {
    let route = format!("widgets/{}", widget.slug());
    state
        .overlays
        .pages
        .iter()
        .find(|page| page.route == route)
        .map(|page| page.url.clone())
}

/// Vista de la pantalla de Widgets: la lista o, si hay uno abierto, su configuración.
pub(crate) struct WidgetsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    carousel: Entity<CarouselState>,
    /// Configuración del widget abierto; `None` muestra la lista.
    open: Option<Entity<WidgetDetail>>,
    /// Widget cuya dirección se acaba de copiar desde la lista.
    copied: Option<Widget>,
    _observe: Subscription,
}

impl WidgetsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let count = suggestions(&state.read(cx).settings.settings.overlay.widgets.enabled).len();
        let carousel = cx.new(|_| CarouselState::new(count));
        // Activar o desactivar un widget cambia las sugerencias; el carrusel se entera aquí y no al dibujar.
        let observe = cx.observe(&state, |this, state, cx| {
            let count =
                suggestions(&state.read(cx).settings.settings.overlay.widgets.enabled).len();
            this.carousel
                .update(cx, |carousel, cx| carousel.set_item_count(count, cx));
            cx.notify();
        });
        Self {
            state,
            bridge,
            carousel,
            open: None,
            copied: None,
            _observe: observe,
        }
    }

    fn open_widget(&mut self, widget: Widget, window: &mut Window, cx: &mut Context<Self>) {
        let (state, bridge, back) = (
            self.state.clone(),
            Rc::clone(&self.bridge),
            cx.weak_entity(),
        );
        self.open = Some(cx.new(|cx| WidgetDetail::new(widget, state, bridge, back, window, cx)));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        cx.notify();
    }

    fn toggle_widget(&mut self, widget: Widget, enabled: bool, cx: &mut Context<Self>) {
        let overlay = self.state.read(cx).settings.settings.overlay.clone();
        let next = with_widget_enabled(&overlay, widget, enabled);
        if let Err(error) = self.bridge.save_overlay(next) {
            log::warn!("interfaz: no se pudo guardar el widget: {error}");
        }
        cx.notify();
    }

    /// Una línea con el estado del servidor: dónde escucha y cuántas pantallas tiene conectadas.
    fn server_line(&self, cx: &App) -> String {
        let overlays = &self.state.read(cx).overlays;
        match overlays.addr {
            Some(addr) => t!(
                "widgets-server-running",
                addr = addr.to_string(),
                count = overlays.connections
            ),
            None if overlays.enabled => t!("widgets-server-stopped"),
            None => t!("widgets-server-disabled"),
        }
    }

    fn suggestion_card(
        &self,
        index: usize,
        widget: Widget,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, border, cover, hover) = (
            theme.muted_foreground,
            theme.border,
            theme.secondary,
            theme.secondary_hover,
        );
        CarouselItem::new(("widget-suggestion", index), index, &self.carousel)
            .w(px(SUGGESTION_WIDTH))
            .child(
                h_flex()
                    .id(("widget-suggestion-card", index))
                    .h(px(96.0))
                    .gap_3()
                    .p_3()
                    .items_center()
                    .border_1()
                    .border_color(border)
                    .rounded_lg()
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .child(
                        div()
                            .flex_none()
                            .size(px(56.0))
                            .rounded_md()
                            .bg(cover)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Icon::new(widget_icon(widget)).size_6()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap_1()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .truncate()
                                            .child(widget_title(widget)),
                                    )
                                    .when(!enabled, |this| {
                                        this.child(Tag::warning().small().child(t!("widgets-off")))
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .line_clamp(2)
                                    .child(widget_description(widget)),
                            ),
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.open_widget(widget, window, cx)
                        }),
                    ),
            )
            .into_any_element()
    }

    fn suggestions_section(&self, enabled: &[Widget], cx: &mut Context<Self>) -> impl IntoElement {
        let list = suggestions(enabled);
        let items: Vec<AnyElement> = list
            .iter()
            .enumerate()
            .map(|(index, widget)| {
                self.suggestion_card(index, *widget, enabled.contains(widget), cx)
            })
            .collect();
        v_flex()
            .gap_2()
            .child(div().font_semibold().child(t!("widgets-suggestions")))
            // Los botones de anterior y siguiente se dibujan fuera del marco: el margen les deja sitio.
            .child(
                div().px_12().child(
                    Carousel::new("widgets-carousel", &self.carousel)
                        .accessibility_label(t!("widgets-suggestions"))
                        .child(CarouselContent::new(&self.carousel).children(items))
                        .child(CarouselPrevious::new(&self.carousel).small())
                        .child(CarouselNext::new(&self.carousel).small()),
                ),
            )
    }

    fn widget_card(
        &self,
        widget: Widget,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, cover) = (theme.muted_foreground, theme.border, theme.secondary);
        let index = Widget::ALL
            .iter()
            .position(|w| *w == widget)
            .unwrap_or_default();
        let url = page_url(self.state.read(cx), widget);
        let copied = self.copied == Some(widget);
        let copy = url.map(|url| {
            pressable(
                ("press-widget-copy-address", index),
                Button::new(("widget-copy-address", index))
                    .small()
                    .icon(if copied {
                        IconName::Check
                    } else {
                        IconName::Copy
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
                        this.copied = Some(widget);
                        cx.notify();
                    })),
            )
        });
        v_flex()
            .flex_1()
            .min_w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .border_1()
            .border_color(border)
            .rounded_lg()
            .overflow_hidden()
            .child(
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .bg(cover)
                    .child(Icon::new(widget_icon(widget)).size_10().text_color(muted)),
            )
            .child(
                v_flex()
                    .p_3()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .font_semibold()
                                    .truncate()
                                    .child(widget_title(widget)),
                            )
                            .child(if enabled {
                                Tag::success().small().child(t!("widgets-on"))
                            } else {
                                Tag::secondary().small().child(t!("widgets-off"))
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .truncate()
                            .child(widget_description(widget)),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                Switch::new(("widget-toggle", index))
                                    .checked(enabled)
                                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                        this.toggle_widget(widget, *checked, cx);
                                    })),
                            )
                            .child(
                                h_flex().gap_1().children(copy).child(pressable(
                                    ("press-widget-configure", index),
                                    Button::new(("widget-configure", index))
                                        .small()
                                        .label(t!("widgets-configure"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_widget(widget, window, cx);
                                        })),
                                )),
                            ),
                    ),
            )
    }
}

impl Render for WidgetsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(detail) = &self.open {
            return div().size_full().child(detail.clone()).into_any_element();
        }
        let muted = cx.theme().muted_foreground;
        let enabled = self
            .state
            .read(cx)
            .settings
            .settings
            .overlay
            .widgets
            .enabled
            .clone();
        let server = self.server_line(cx);
        let cards: Vec<AnyElement> = Widget::ALL
            .into_iter()
            .map(|widget| {
                self.widget_card(widget, enabled.contains(&widget), cx)
                    .into_any_element()
            })
            .collect();
        v_flex()
            .id("widgets")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_4()
            .child(div().text_sm().text_color(muted).child(server))
            .child(self.suggestions_section(&enabled, cx))
            .child(
                v_flex()
                    .gap_2()
                    .child(div().font_semibold().child(t!("widgets-all")))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_start()
                            .gap_4()
                            .children(cards)
                            .children(grid_fillers(CARD_WIDTH)),
                    ),
            )
            .into_any_element()
    }
}

/// Encabezado de sección en el formulario y el manual del widget.
fn section(title: String) -> impl IntoElement {
    div().text_sm().font_semibold().child(title)
}

/// Segunda pantalla: la configuración de un widget, a la izquierda, y su vista previa, a la derecha.
struct WidgetDetail {
    widget: Widget,
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    back: WeakEntity<WidgetsView>,
    enabled: bool,
    /// Un campo por cada uno de [`fields`], en el mismo orden.
    inputs: Vec<(Field, Entity<InputState>)>,
    include_commands: bool,
    platforms: Vec<Platform>,
    role: MinimumChatRole,
    theme: OverlayTheme,
    size: Entity<InputState>,
    /// Lo último que se mandó a guardar, para decir cuándo el engine ya lo aplicó.
    sent: Option<OverlaySettings>,
    error: Option<String>,
    copied: bool,
    _subscriptions: Vec<Subscription>,
}

impl WidgetDetail {
    fn new(
        widget: Widget,
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        back: WeakEntity<WidgetsView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let values = initial_values(widget, &state.read(cx).settings.settings.overlay);
        let inputs: Vec<(Field, Entity<InputState>)> = values
            .texts
            .iter()
            .map(|(field, text)| {
                let input = cx.new(|cx| {
                    let input = InputState::new(window, cx).default_value(text.clone());
                    if field.is_number() {
                        input.step(1.0).min(0.0)
                    } else {
                        input
                    }
                });
                (*field, input)
            })
            .collect();
        let size = cx.new(|cx| {
            InputState::new(window, cx)
                .step(10.0)
                .min(25.0)
                .max(200.0)
                .default_value(values.size.clone())
        });
        // La vista previa sigue lo que se escribe, sin esperar a guardar.
        let mut subscriptions: Vec<Subscription> = inputs
            .iter()
            .map(|(_, input)| input)
            .chain(std::iter::once(&size))
            .map(|input| {
                cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                })
            })
            .collect();
        subscriptions.push(cx.observe(&state, |_, _, cx| cx.notify()));
        Self {
            widget,
            state,
            bridge,
            back,
            enabled: values.enabled,
            inputs,
            include_commands: values.include_commands,
            platforms: values.platforms,
            role: values.role,
            theme: values.theme,
            size,
            sent: None,
            error: None,
            copied: false,
            _subscriptions: subscriptions,
        }
    }

    fn values(&self, cx: &App) -> FormValues {
        FormValues {
            enabled: self.enabled,
            texts: self
                .inputs
                .iter()
                .map(|(field, input)| (*field, input.read(cx).value().to_string()))
                .collect(),
            include_commands: self.include_commands,
            platforms: self.platforms.clone(),
            role: self.role,
            theme: self.theme,
            size: self.size.read(cx).value().to_string(),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let overlay = self.state.read(cx).settings.settings.overlay.clone();
        match apply(self.widget, &self.values(cx), &overlay) {
            Ok(next) => {
                self.error = self
                    .bridge
                    .save_overlay(next.clone())
                    .err()
                    .map(|error| t!("widgets-launch-failed", error = error.to_string()));
                self.sent = self.error.is_none().then_some(next);
            }
            Err(error) => {
                self.sent = None;
                self.error = Some(error.message());
            }
        }
        cx.notify();
    }

    /// Guarda el estilo o el color de los widgets al momento: se aplican en vivo, sin pasar por «Guardar».
    fn save_look(
        &mut self,
        edit: impl FnOnce(&mut OverlayAppearanceSettings),
        cx: &mut Context<Self>,
    ) {
        let mut overlay = self.state.read(cx).settings.settings.overlay.clone();
        edit(&mut overlay.appearance);
        self.error = self
            .bridge
            .save_overlay(overlay)
            .err()
            .map(|error| t!("widgets-launch-failed", error = error.to_string()));
        cx.notify();
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        self.back.update(cx, |view, cx| view.close(cx)).ok();
    }

    fn toggle_platform(&mut self, platform: Platform, cx: &mut Context<Self>) {
        if let Some(position) = self.platforms.iter().position(|p| *p == platform) {
            self.platforms.remove(position);
        } else {
            self.platforms.push(platform);
        }
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let widget = self.widget;
        h_flex()
            .gap_3()
            .items_center()
            .child(pressable(
                "press-widget-back",
                Button::new("widget-back")
                    .ghost()
                    .icon(IconName::ArrowLeft)
                    .label(t!("widgets-back"))
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            ))
            .child(Icon::new(widget_icon(widget)).size_5())
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(div().text_lg().font_semibold().child(widget_title(widget)))
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(widget_description(widget)),
                    ),
            )
    }

    /// Fila de botones para elegir una opción entre varias.
    fn choices<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[T],
        selected: T,
        label: fn(T) -> String,
        pick: fn(&mut Self, T),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut row = h_flex().gap_1().flex_wrap();
        for (index, option) in options.iter().copied().enumerate() {
            row = row.child(pressable(
                (id, index),
                Button::new((id, index + options.len()))
                    .ghost()
                    .small()
                    .label(label(option))
                    .selected(option == selected)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        pick(this, option);
                        cx.notify();
                    })),
            ));
        }
        row
    }

    fn form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (border, muted, danger) = (theme.border, theme.muted_foreground, theme.danger);
        let widget = self.widget;
        let (saved, has_command) = {
            let overlay = &self.state.read(cx).settings.settings.overlay;
            (
                self.sent.as_ref().is_some_and(|sent| sent == overlay),
                command(&overlay.widgets, widget).is_some(),
            )
        };
        let reload_error = self
            .sent
            .as_ref()
            .and(self.state.read(cx).settings.reload_error.clone());
        let rows = self.inputs.iter().map(|(field, input)| {
            v_flex()
                .gap_1()
                .child(section(field.label()))
                .child(if field.is_number() {
                    NumberInput::new(input).into_any_element()
                } else if *field == Field::Command {
                    Input::new(input).prefix("!").into_any_element()
                } else {
                    Input::new(input).into_any_element()
                })
        });
        let platforms =
            PLATFORMS
                .into_iter()
                .enumerate()
                .fold(h_flex().gap_1(), |row, (index, platform)| {
                    let (name, _, _) = brand(platform);
                    row.child(pressable(
                        ("press-widget-platform", index),
                        Button::new(("widget-platform", index))
                            .ghost()
                            .small()
                            .label(name)
                            .selected(self.platforms.contains(&platform))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_platform(platform, cx)
                            })),
                    ))
                });
        let look = self.state.read(cx).settings.settings.overlay.appearance;
        let styles = OverlayWidgetStyle::ALL.into_iter().enumerate().fold(
            h_flex().gap_1(),
            |row, (index, style)| {
                row.child(pressable(
                    ("press-widget-style", index),
                    Button::new(("widget-style", index))
                        .small()
                        .selected(look.widget_style == style)
                        .label(style_label(style))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.save_look(|appearance| appearance.widget_style = style, cx);
                        })),
                ))
            },
        );
        let accents = OverlayAccent::ALL.into_iter().enumerate().fold(
            h_flex().gap_1().flex_wrap(),
            |row, (index, accent)| {
                row.child(pressable(
                    ("press-widget-accent", index),
                    Button::new(("widget-accent", index))
                        .small()
                        .selected(look.accent == accent)
                        .label(accent_label(accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.save_look(|appearance| appearance.accent = accent, cx);
                        })),
                ))
            },
        );
        let url = page_url(self.state.read(cx), widget);
        v_flex()
            .gap_3()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(
                Switch::new("widget-enabled")
                    .label(t!("widgets-enabled"))
                    .checked(self.enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.enabled = *checked;
                        cx.notify();
                    })),
            )
            .children(rows)
            .when(widget == Widget::Chatters, |this| {
                this.child(
                    Switch::new("widget-include-commands")
                        .label(t!("widgets-field-include-commands"))
                        .checked(self.include_commands)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.include_commands = *checked;
                            cx.notify();
                        })),
                )
            })
            .when(widget == Widget::EmoteExplosion, |this| {
                this.child(
                    v_flex()
                        .gap_1()
                        .child(section(t!("widgets-field-platforms")))
                        .child(platforms),
                )
            })
            .when(has_command, |this| {
                this.child(
                    v_flex()
                        .gap_1()
                        .child(section(t!("widgets-field-role")))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(t!("widgets-shared")),
                        )
                        .child(self.choices(
                            "widget-role",
                            &ROLES,
                            self.role,
                            role_label,
                            |this, role| this.role = role,
                            cx,
                        )),
                )
            })
            .child(
                v_flex()
                    .gap_1()
                    .child(section(t!("widgets-appearance")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("widgets-shared")),
                    )
                    .child(self.choices(
                        "widget-theme",
                        &THEMES,
                        self.theme,
                        theme_label,
                        |this, theme| this.theme = theme,
                        cx,
                    ))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().text_sm().child(t!("widgets-size")))
                            .child(div().w(px(140.0)).child(NumberInput::new(&self.size))),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(section(t!("widgets-look")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("widgets-look-hint")),
                    )
                    .child(styles)
                    .child(accents),
            )
            .child(self.url_row(url, cx))
            .child(self.manual_view(widget, cx))
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(error))
            })
            .when_some(reload_error, |this, reason| {
                this.child(
                    div()
                        .text_color(danger)
                        .child(t!("widgets-save-failed", reason = reason.as_str())),
                )
            })
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(pressable(
                        "press-widget-save",
                        Button::new("widget-save")
                            .primary()
                            .label(t!("widgets-save"))
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ))
                    .when(saved, |this| {
                        this.child(div().text_sm().text_color(muted).child(t!("widgets-saved")))
                    }),
            )
    }

    /// El manual del widget: sus comandos de chat con los nombres guardados, los parámetros de la dirección y lo que
    /// haga falta saber cuando no tiene comandos.
    fn manual_view(&self, widget: Widget, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let state = self.state.read(cx);
        let prefix = state.settings.settings.chat.prefix.clone();
        let commands = manual_commands(widget, &state.settings.settings.overlay.widgets, &prefix);
        let options = manual_options(widget);
        let rows = move |lines: Vec<ManualLine>| {
            lines.into_iter().map(move |line| {
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(
                        div()
                            .w(px(210.0))
                            .flex_none()
                            .text_sm()
                            .font_semibold()
                            .child(line.usage),
                    )
                    .child(div().flex_1().text_xs().text_color(muted).child(line.help))
            })
        };
        v_flex()
            .gap_2()
            .child(div().text_sm().font_semibold().child(t!("widgets-manual")))
            .when_some(manual_note(widget), |this, note| {
                this.child(div().text_xs().text_color(muted).child(note))
            })
            .when(!commands.is_empty(), |this| {
                this.child(section(t!("widgets-manual-commands")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("widgets-manual-roles")),
                    )
                    .children(rows(commands))
            })
            .when(!options.is_empty(), |this| {
                this.child(section(t!("widgets-manual-options")))
                    .children(rows(options))
            })
    }

    /// La dirección para OBS: copiarla o abrirla en el navegador. Sin dirección (token ilegible), un aviso.
    fn url_row(&self, url: Option<String>, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let section = v_flex()
            .gap_1()
            .child(div().text_sm().font_semibold().child(t!("widgets-url")))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("widgets-url-hint")),
            );
        let Some(url) = url else {
            return section.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("widgets-url-missing")),
            );
        };
        let (copy, open) = (url.clone(), url);
        section.child(
            h_flex()
                .gap_2()
                .child(pressable(
                    "press-widget-copy",
                    Button::new("widget-copy")
                        .small()
                        .icon(IconName::Copy)
                        .label(if self.copied {
                            t!("widgets-copied")
                        } else {
                            t!("widgets-copy")
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            this.copied = true;
                            cx.notify();
                        })),
                ))
                .child(pressable(
                    "press-widget-browser",
                    Button::new("widget-browser")
                        .small()
                        .ghost()
                        .icon(IconName::ExternalLink)
                        .label(t!("widgets-open-browser"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&open))),
                )),
        )
    }
}

impl Render for WidgetDetail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let values = self.values(cx);
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        v_flex()
            .id("widget-detail")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_4()
            .child(self.header(cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .child(div().w(px(380.0)).flex_none().child(self.form(cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(320.0))
                            .gap_2()
                            .child(div().font_semibold().child(t!("widgets-preview")))
                            .child(
                                div()
                                    .h(px(360.0))
                                    .border_1()
                                    .border_color(border)
                                    .rounded_lg()
                                    .overflow_hidden()
                                    .child(preview(self.widget, &values)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(t!("widgets-preview-hint")),
                            ),
                    ),
            )
    }
}

/// Colores de las páginas de overlay (`base.css` de `syon-overlay-http`) para cada tema.
struct Palette {
    card: Rgba,
    line: Rgba,
    fg: Rgba,
    muted: Rgba,
    accent: Rgba,
}

fn palette(theme: OverlayTheme) -> Palette {
    match theme {
        OverlayTheme::Dark => Palette {
            card: rgba(0x1212_1ac7),
            line: rgba(0xffff_ff2e),
            fg: rgb(0x00ff_ffff),
            muted: rgb(0x00c9_c9d4),
            accent: rgb(0x006e_e7b7),
        },
        OverlayTheme::Light => Palette {
            card: rgba(0xffff_ffe0),
            line: rgba(0x0000_002e),
            fg: rgb(0x0017_171f),
            muted: rgb(0x0055_5566),
            accent: rgb(0x000f_766e),
        },
        OverlayTheme::Minimal => Palette {
            card: rgba(0x0000_0000),
            line: rgba(0x0000_0000),
            fg: rgb(0x00ff_ffff),
            muted: rgb(0x00c9_c9d4),
            accent: rgb(0x006e_e7b7),
        },
    }
}

/// Escala del tamaño escrito (25 a 200 %); mientras no sea un número válido, el 100 %.
fn preview_scale(size: &str) -> f32 {
    size.trim()
        .parse::<u16>()
        .ok()
        .filter(|size| (25..=200).contains(size))
        .map_or(1.0, |size| f32::from(size) / 100.0)
}

/// Aproximación de la página del widget con datos de ejemplo, sobre un fondo de escena. No es la página real: la real
/// se ve con «Abrir en el navegador».
fn preview(widget: Widget, values: &FormValues) -> AnyElement {
    let p = palette(values.theme);
    let s = preview_scale(&values.size);
    let size = |base: f32| px(base * s);
    let card = || {
        v_flex()
            .bg(p.card)
            .border_1()
            .border_color(p.line)
            .rounded(size(10.0))
            .px(size(13.0))
            .py(size(8.0))
            .gap(size(4.0))
            .text_color(p.fg)
            .text_size(size(16.0))
    };
    let label = |text: String| {
        div()
            .text_color(p.muted)
            .text_size(size(14.0))
            .font_semibold()
            .child(text)
    };
    let big = |text: String| {
        div()
            .text_size(size(38.0))
            .font_weight(FontWeight::EXTRA_BOLD)
            .line_height(size(42.0))
            .child(text)
    };
    let number =
        |field: Field, fallback: u32| values.text(field).trim().parse::<u32>().unwrap_or(fallback);
    let body: AnyElement = match widget {
        Widget::Deaths => card()
            .child(label(t!("widgets-sample-deaths")))
            .child(big("12".to_owned()))
            .into_any_element(),
        Widget::Score => card()
            .child(
                h_flex()
                    .gap(size(16.0))
                    .items_end()
                    .child(
                        v_flex()
                            .child(label(t!("widgets-sample-wins")))
                            .child(big("3".to_owned())),
                    )
                    .child(big("–".to_owned()))
                    .child(
                        v_flex()
                            .child(label(t!("widgets-sample-losses")))
                            .child(big("1".to_owned())),
                    ),
            )
            .into_any_element(),
        Widget::Clock => card().child(big("14:30".to_owned())).into_any_element(),
        Widget::Timer => card()
            .child(label(t!("widget-timer")))
            .child(big("04:59".to_owned()))
            .into_any_element(),
        Widget::Stopwatch => card()
            .child(label(t!("widget-stopwatch")))
            .child(big("00:42.3".to_owned()))
            .into_any_element(),
        Widget::Chatters => {
            let shown = number(Field::TopCount, 5).clamp(1, 6);
            let names = [
                "andro2k", "luna_dev", "pixelcat", "ruidoso", "mapache", "kiro",
            ];
            let rows = names
                .iter()
                .take(shown as usize)
                .enumerate()
                .map(|(index, name)| {
                    h_flex()
                        .gap(size(8.0))
                        .child(div().text_color(p.muted).child(format!("{}.", index + 1)))
                        .child(div().flex_1().child((*name).to_owned()))
                        .child(
                            div()
                                .text_color(p.accent)
                                .font_semibold()
                                .child((120 - index * 17).to_string()),
                        )
                });
            card()
                .min_w(size(220.0))
                .child(label(t!("widget-chatters")))
                .children(rows)
                .child(
                    div()
                        .text_color(p.muted)
                        .text_size(size(12.0))
                        .child(t!("widgets-sample-total")),
                )
                .into_any_element()
        }
        Widget::Poll => {
            let options = [("Minecraft", 0.58_f32), ("Celeste", 0.30), ("Hades", 0.12)];
            let rows = options.into_iter().map(|(name, share)| {
                v_flex()
                    .gap(size(2.0))
                    .child(
                        h_flex().justify_between().child(name.to_owned()).child(
                            div()
                                .text_color(p.muted)
                                .child(format!("{:.0} %", share * 100.0)),
                        ),
                    )
                    .child(
                        div()
                            .h(size(6.0))
                            .w(size(240.0))
                            .rounded(size(3.0))
                            .bg(p.line)
                            .child(
                                div()
                                    .h_full()
                                    .w(size(240.0 * share))
                                    .rounded(size(3.0))
                                    .bg(p.accent),
                            ),
                    )
            });
            card()
                .child(div().font_semibold().child(t!("widgets-sample-poll")))
                .child(
                    div()
                        .text_color(p.muted)
                        .text_size(size(12.0))
                        .child("0:45"),
                )
                .children(rows)
                .into_any_element()
        }
        Widget::Pinned => card()
            .max_w(size(320.0))
            .child(label(t!("widget-pinned")))
            .child(
                h_flex()
                    .gap(size(6.0))
                    .child(div().text_color(p.accent).font_semibold().child("andro2k"))
                    .child(t!("widgets-sample-pinned")),
            )
            .into_any_element(),
        Widget::Shoutout => card()
            .child(label(t!("widgets-sample-shoutout")))
            .child(
                div()
                    .text_size(size(22.0))
                    .font_semibold()
                    .child("luna_dev"),
            )
            .child(div().text_color(p.accent).child("kick.com/luna_dev"))
            .into_any_element(),
        Widget::EmoteCombo => card()
            .child(
                h_flex()
                    .gap(size(10.0))
                    .items_center()
                    .child(
                        Icon::new(CatalogIcon::Flame)
                            .size(size(34.0))
                            .text_color(p.accent),
                    )
                    .child(big(format!("×{}", number(Field::MinCombo, 3).max(2))))
                    .child(label("COMBO".to_owned())),
            )
            .into_any_element(),
        Widget::EmoteExplosion => {
            let count = number(Field::Particles, 15).clamp(1, 40);
            h_flex()
                .flex_wrap()
                .gap(size(10.0))
                .max_w(size(320.0))
                .children((0..count).map(|_| {
                    Icon::new(CatalogIcon::Sparkles)
                        .size(size(24.0))
                        .text_color(p.accent)
                }))
                .into_any_element()
        }
    };
    let opacity = if values.enabled { 1.0 } else { 0.4 };
    div()
        .size_full()
        .bg(rgb(0x002b_2f3a))
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .child(div().opacity(opacity).child(body))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_manual_uses_the_saved_command_names_and_prefix() {
        let widgets = OverlayWidgetsSettings {
            timer_command: "tiempo".into(),
            ..OverlayWidgetsSettings::default()
        };
        let lines = manual_commands(Widget::Timer, &widgets, "?");
        assert_eq!(lines[0].usage, "?tiempo 5m");
        assert!(lines.iter().all(|line| line.usage.starts_with("?tiempo")));
        // Sin argumentos, el comando solo.
        let score = manual_commands(Widget::Score, &widgets, "!");
        assert_eq!(score[0].usage, "!score");
    }

    #[test]
    fn every_widget_has_commands_or_a_note_in_its_manual() {
        let widgets = OverlayWidgetsSettings::default();
        for widget in Widget::ALL {
            let has_command = command(&widgets, widget).is_some();
            assert_eq!(
                !manual_commands(widget, &widgets, "!").is_empty(),
                has_command,
                "{widget:?}"
            );
            assert!(has_command || manual_note(widget).is_some(), "{widget:?}");
        }
    }

    use super::*;
    use std::collections::HashSet;

    #[test]
    fn las_sugerencias_empiezan_por_los_desactivados_y_no_se_repiten() {
        let enabled: Vec<Widget> = Widget::ALL
            .into_iter()
            .filter(|w| !matches!(w, Widget::Clock | Widget::Score))
            .collect();
        let list = suggestions(&enabled);
        assert_eq!(&list[..2], &[Widget::Score, Widget::Clock]);
        assert_eq!(list.len(), MAX_SUGGESTIONS);
        assert_eq!(list.iter().collect::<HashSet<_>>().len(), list.len());
    }

    #[test]
    fn con_todos_activos_se_sugieren_los_destacados() {
        assert_eq!(suggestions(&Widget::ALL), FEATURED.to_vec());
    }

    #[test]
    fn el_formulario_sin_tocar_no_cambia_nada() {
        let overlay = OverlaySettings::default();
        for widget in Widget::ALL {
            let values = initial_values(widget, &overlay);
            assert_eq!(
                apply(widget, &values, &overlay),
                Ok(overlay.clone()),
                "{widget:?}"
            );
        }
    }

    #[test]
    fn desactivar_un_widget_conserva_el_orden_de_los_demas() {
        let mut overlay = OverlaySettings::default();
        overlay.widgets.enabled = Widget::ALL.to_vec();
        let mut values = initial_values(Widget::Poll, &overlay);
        values.enabled = false;
        let next = apply(Widget::Poll, &values, &overlay).unwrap();
        let expected: Vec<Widget> = Widget::ALL
            .into_iter()
            .filter(|w| *w != Widget::Poll)
            .collect();
        assert_eq!(next.widgets.enabled, expected);
    }

    #[test]
    fn encender_y_apagar_widgets_desde_vacio_conserva_el_orden() {
        let overlay = OverlaySettings::default();
        assert!(overlay.widgets.enabled.is_empty());
        let next = with_widget_enabled(&overlay, Widget::Timer, true);
        let next = with_widget_enabled(&next, Widget::Shoutout, true);
        assert_eq!(next.widgets.enabled, vec![Widget::Shoutout, Widget::Timer]);
        let next = with_widget_enabled(&next, Widget::Shoutout, false);
        assert_eq!(next.widgets.enabled, vec![Widget::Timer]);
    }

    #[test]
    fn se_guardan_el_comando_y_los_numeros_del_combo() {
        let overlay = OverlaySettings::default();
        let mut values = initial_values(Widget::EmoteCombo, &overlay);
        values.texts = vec![
            (Field::Command, " racha ".to_owned()),
            (Field::MinCombo, "5".to_owned()),
            (Field::ComboTimeout, "9".to_owned()),
        ];
        values.theme = OverlayTheme::Minimal;
        let next = apply(Widget::EmoteCombo, &values, &overlay).unwrap();
        assert_eq!(next.widgets.combo_command, "racha");
        assert_eq!(next.widgets.combo.min_combo, 5);
        assert_eq!(next.widgets.combo.timeout_seconds, 9);
        assert_eq!(next.appearance.theme, OverlayTheme::Minimal);
    }

    #[test]
    fn un_numero_mal_escrito_o_un_comando_vacio_es_un_error() {
        let overlay = OverlaySettings::default();
        let mut values = initial_values(Widget::EmoteCombo, &overlay);
        values.texts[1].1 = "muchos".to_owned();
        assert!(matches!(
            apply(Widget::EmoteCombo, &values, &overlay),
            Err(FormError::InvalidNumber(_))
        ));
        let mut values = initial_values(Widget::Deaths, &overlay);
        values.texts[0].1 = "  ".to_owned();
        assert!(matches!(
            apply(Widget::Deaths, &values, &overlay),
            Err(FormError::Empty(_))
        ));
    }

    #[test]
    fn editar_los_bots_conserva_los_filtrados_por_id() {
        let mut overlay = OverlaySettings::default();
        let by_id = ChatUserFilter {
            author_id: Some("42".to_owned()),
            name: None,
        };
        overlay.widgets.chatters.bot_users = vec![by_id.clone()];
        let mut values = initial_values(Widget::Chatters, &overlay);
        assert_eq!(values.text(Field::BotUsers), "");
        values.texts[3].1 = "nightbot, botrix".to_owned();
        let next = apply(Widget::Chatters, &values, &overlay).unwrap();
        assert_eq!(next.widgets.chatters.bot_users.len(), 3);
        assert_eq!(next.widgets.chatters.bot_users[0], by_id);
    }

    #[test]
    fn la_explosion_necesita_al_menos_una_plataforma() {
        let overlay = OverlaySettings::default();
        let mut values = initial_values(Widget::EmoteExplosion, &overlay);
        values.platforms.clear();
        assert_eq!(
            apply(Widget::EmoteExplosion, &values, &overlay),
            Err(FormError::NoPlatforms)
        );
    }

    #[test]
    fn cada_widget_tiene_titulo_y_descripcion_propios() {
        let titles: HashSet<_> = Widget::ALL.into_iter().map(widget_title).collect();
        let descriptions: HashSet<_> = Widget::ALL.into_iter().map(widget_description).collect();
        assert_eq!(titles.len(), Widget::ALL.len());
        assert_eq!(descriptions.len(), Widget::ALL.len());
        assert!(
            titles
                .iter()
                .chain(&descriptions)
                .all(|text| !text.is_empty())
        );
    }

    #[test]
    fn la_escala_de_la_vista_previa_ignora_lo_que_no_es_un_tamano_valido() {
        assert!((preview_scale("150") - 1.5).abs() < f32::EPSILON);
        assert!((preview_scale("5") - 1.0).abs() < f32::EPSILON);
        assert!((preview_scale("abc") - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn la_lista_de_bots_parte_por_comas() {
        let bots = bot_users(&[], "a, ,b");
        let names: Vec<_> = bots
            .iter()
            .filter_map(|user| user.name.as_deref())
            .collect();
        assert_eq!(names, ["a", "b"]);
    }
}
