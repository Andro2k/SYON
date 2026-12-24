//! Pantalla de Recompensas: las asociaciones recompensa → medio (alta, edición y baja), las recompensas que ya tiene
//! cada plataforma para elegir una sin escribir su título, y los canjes recientes.
//!
//! La vista solo arma lo que la persona escribió y se lo entrega al engine por el puente; las reglas (qué medio vale,
//! qué rango tiene el volumen, que no se pierda nada al guardar) son de `syon-app`. Lo que sí hay aquí, y se prueba
//! sin GPUI, es convertir el texto de los campos en esos datos.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::connections::platform_name;
use crate::views::grid_fillers;
use crate::{
    assets::brand,
    bridge::EngineBridge,
    models::{CatalogState, MappingsState, PLATFORMS, RewardActivity, UiState},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme, Colorize as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    StyledExt, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    color_picker::{ColorPickerState, ColorSelect},
    h_flex,
    input::{Input, InputEvent, InputState, NumberInput},
    select::{Select, SelectEvent, SelectState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    tag::Tag,
    toolbar::Toolbar,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Entity, Hsla, IntoElement, ObjectFit, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Subscription, Window, div, img, prelude::*,
    px,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};
use syon_app::{
    DurationChange, MappingEdit, MediaKind, NewMapping, NewReward, PlatformReward, RewardDisplay,
    RewardMapping, RewardPosition,
};
use syon_domain::Platform;

/// Medidas de las tarjetas de la cuadrícula; el ancho es el mínimo, crecen hasta llenar la fila.
const CARD_WIDTH: f32 = 280.0;
const CARD_HEIGHT: f32 = 260.0;

fn kind_label(kind: MediaKind) -> String {
    match kind {
        MediaKind::Image => t!("rewards-kind-image"),
        MediaKind::Video => t!("rewards-kind-video"),
        MediaKind::Audio => t!("rewards-kind-audio"),
    }
}

/// Nombre del archivo sin la carpeta: la lista no necesita la ruta entera.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Portada de un medio: la imagen o la miniatura del vídeo; si no hay, el icono de su tipo.
fn media_cover(kind: MediaKind, media: &Path, thumbnail: Option<&Path>, muted: Hsla) -> AnyElement {
    let icon = match kind {
        MediaKind::Image => CatalogIcon::Image,
        MediaKind::Video => CatalogIcon::Video,
        MediaKind::Audio => CatalogIcon::Volume2,
    };
    let fallback = move || {
        Icon::new(icon)
            .size_10()
            .text_color(muted)
            .into_any_element()
    };
    let picture = match kind {
        MediaKind::Image => Some(media),
        MediaKind::Video => thumbnail,
        MediaKind::Audio => None,
    };
    match picture {
        Some(path) => img(path.to_path_buf())
            .size_full()
            .rounded_t_lg()
            .object_fit(ObjectFit::Cover)
            .with_fallback(fallback)
            .into_any_element(),
        None => fallback(),
    }
}

/// Pide las miniaturas de los vídeos que aún no se han pedido.
fn request_thumbnails(
    state: &Entity<UiState>,
    bridge: &EngineBridge,
    videos: Vec<PathBuf>,
    cx: &mut App,
) -> std::io::Result<()> {
    let wanted = state.update(cx, |state, _| state.thumbnails.request(videos));
    bridge.fetch_thumbnails(wanted)
}

fn position_label(position: RewardPosition) -> String {
    match position {
        RewardPosition::At { x, y } => t!("rewards-position-at", x = x, y = y),
        RewardPosition::Random => t!("rewards-position-random"),
    }
}

/// Una línea con cómo se muestra el medio: volumen, escala, posición y, si la tiene, la duración.
fn display_summary(display: &RewardDisplay) -> String {
    let mut line = t!(
        "rewards-summary",
        volume = display.volume.to_string(),
        scale = display.scale.to_string(),
        position = position_label(display.position)
    );
    if let Some(duration) = display.duration {
        line.push_str(", ");
        line.push_str(&t!(
            "rewards-duration",
            seconds = duration.as_secs_f32().to_string()
        ));
    }
    line
}

/// Qué campo del formulario no se pudo entender.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FormError {
    /// El campo (su etiqueta) no es un número válido.
    InvalidNumber(String),
    /// Falta el archivo del medio de una asociación nueva.
    EmptyMedia,
}

impl FormError {
    fn message(&self) -> String {
        match self {
            Self::InvalidNumber(field) => t!("rewards-form-invalid-number", field = field.as_str()),
            Self::EmptyMedia => t!("rewards-form-empty-media"),
        }
    }
}

/// Lo que hay escrito en el formulario, tal cual.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FormValues {
    platform: Platform,
    title: String,
    media: String,
    volume: String,
    scale: String,
    random: bool,
    x: String,
    y: String,
}

/// Un número opcional: el campo vacío es «sin indicar».
fn optional_number<T: std::str::FromStr>(text: &str, field: &str) -> Result<Option<T>, FormError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.replace(',', ".")
        .parse()
        .map(Some)
        .map_err(|_| FormError::InvalidNumber(field.to_owned()))
}

/// La posición: aleatoria, o las dos distancias (un campo vacío vale cero). Si no se tocó nada, `None` para
/// que una edición conserve la que tenía.
fn position(values: &FormValues) -> Result<Option<RewardPosition>, FormError> {
    if values.random {
        return Ok(Some(RewardPosition::Random));
    }
    let x = optional_number::<i32>(&values.x, &t!("rewards-form-x"))?;
    let y = optional_number::<i32>(&values.y, &t!("rewards-form-y"))?;
    Ok(match (x, y) {
        (None, None) => None,
        (x, y) => Some(RewardPosition::At {
            x: x.unwrap_or(0),
            y: y.unwrap_or(0),
        }),
    })
}

/// Los datos de una asociación nueva a partir del formulario. Lo que se deja vacío toma el valor por defecto.
fn new_mapping(values: &FormValues) -> Result<NewMapping, FormError> {
    let media = values.media.trim();
    if media.is_empty() {
        return Err(FormError::EmptyMedia);
    }
    Ok(NewMapping {
        platform: values.platform,
        title: values.title.clone(),
        media: media.into(),
        volume: optional_number(&values.volume, &t!("rewards-form-volume"))?,
        scale: optional_number(&values.scale, &t!("rewards-form-scale"))?,
        position: position(values)?,
        duration: None,
    })
}

/// El cambio sobre `original` a partir del formulario. Un campo vacío deja lo que había, salvo la duración, donde
/// vaciarla es quitarla; el título solo se cambia si se escribió otro.
fn mapping_edit(original: &RewardMapping, values: &FormValues) -> Result<MappingEdit, FormError> {
    let title = values.title.trim();
    let media = values.media.trim();
    Ok(MappingEdit {
        platform: original.key().platform(),
        title: original.key().title().to_owned(),
        rename: (title != original.key().title()).then(|| title.to_owned()),
        media: (!media.is_empty()).then(|| media.into()),
        volume: optional_number(&values.volume, &t!("rewards-form-volume"))?,
        scale: optional_number(&values.scale, &t!("rewards-form-scale"))?,
        position: position(values)?,
        // El formulario no pide duración: se conserva la que tenga.
        duration: DurationChange::Keep,
    })
}

/// El color de una recompensa como lo devuelve el selector (`#rrggbb`), o vacío si no se entiende.
fn hex_color(color: Option<Hsla>) -> String {
    color.map_or_else(String::new, |color| {
        color.to_hex().chars().take(7).collect()
    })
}

/// Si lo escrito cambia algo de la recompensa tal como la tiene la plataforma.
fn reward_changed(current: &PlatformReward, draft: &NewReward) -> bool {
    let color = hex_color(gpui_kit::Hsla::parse_hex(&current.color).ok());
    draft.title != current.title.trim()
        || draft.cost != current.cost.unwrap_or(1)
        || draft.description != current.description.trim()
        || draft.requires_input != current.requires_input
        || !draft.color.eq_ignore_ascii_case(&color)
}

/// Guardado en la plataforma que aún no ha contestado.
struct Saving {
    ticket: u64,
    /// Título enviado: es el de la recompensa si la plataforma la acepta.
    title: String,
    /// Si al salir bien hay que guardar también la asociación y cerrar.
    then_save: bool,
}

/// Qué abre el formulario.
#[derive(Clone)]
enum FormTarget {
    /// Una asociación nueva, con la plataforma y el título que se le sugieren.
    New { platform: Platform, title: String },
    /// Cambiar una que existe.
    Edit(RewardMapping),
}

/// Vista de la pantalla de Recompensas.
pub(crate) struct RewardsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Por qué no se pudo lanzar la última orden (por ejemplo, no se creó el hilo).
    error: Option<String>,
    search: Entity<InputState>,
    filter: Option<Platform>,
    /// Se copió la dirección del overlay desde que se abrió la pantalla.
    copied: bool,
    _observe: Subscription,
    _search: Subscription,
}

impl RewardsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("rewards-search")));
        let typed = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let observe = cx.observe(&state, |this, _, cx| {
            this.request_thumbnails(cx);
            cx.notify();
        });
        let mut view = Self {
            state,
            bridge,
            error: None,
            search,
            filter: None,
            copied: false,
            _observe: observe,
            _search: typed,
        };
        let first = view.bridge.load_reward_mappings();
        view.note(first);
        view.request_thumbnails(cx);
        view
    }

    /// Pide las miniaturas de los vídeos asociados.
    fn request_thumbnails(&mut self, cx: &mut Context<Self>) {
        let videos: Vec<PathBuf> = match self.state.read(cx).rewards.mappings() {
            MappingsState::Loaded { mappings, .. } => mappings
                .iter()
                .filter(|mapping| mapping.kind() == MediaKind::Video)
                .map(|mapping| mapping.media().to_path_buf())
                .collect(),
            _ => Vec::new(),
        };
        let result = request_thumbnails(&self.state, &self.bridge, videos, cx);
        if let Err(error) = result {
            log::warn!("miniaturas: no se pudieron pedir: {error}");
        }
    }

    /// Anota el fallo de lanzar una orden, o borra el anterior si salió bien.
    fn note(&mut self, result: std::io::Result<()>) {
        self.error = result
            .err()
            .map(|error| t!("rewards-launch-failed", error = error.to_string()));
    }

    fn open_form(&mut self, target: FormTarget, window: &mut Window, cx: &mut Context<Self>) {
        let title = match target {
            FormTarget::New { .. } => t!("rewards-form-new-title"),
            FormTarget::Edit(_) => t!("rewards-form-edit-title"),
        };
        let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
        let form = cx.new(|cx| RewardForm::new(state, bridge, target, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .width(px(560.0))
                .child(form.clone())
        });
    }

    fn confirm_remove(
        &mut self,
        mapping: &RewardMapping,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (platform, title) = (mapping.key().platform(), mapping.key().title().to_owned());
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (view, title) = (view.clone(), title.clone());
            alert
                .title(t!("rewards-remove-title", title = title.as_str()))
                .description(t!("rewards-remove-description"))
                .confirm()
                .ok_text(t!("rewards-remove"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("rewards-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let result = this.bridge.remove_reward_mapping(platform, title.clone());
                        this.note(result);
                        cx.notify();
                    });
                    true
                })
        });
    }

    /// Panel lateral derecho con los canjes de la sesión.
    fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let history = cx.new(|cx| RewardHistory::new(self.state.clone(), cx));
        window.open_sheet(cx, move |sheet, _, _| {
            sheet
                .title(t!("rewards-section-activity"))
                .size(px(360.0))
                .child(history.clone())
        });
    }

    fn open_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = FormTarget::New {
            platform: self.filter.unwrap_or(PLATFORMS[0]),
            title: String::new(),
        };
        self.open_form(target, window, cx);
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut filters = h_flex().gap_1();
        let options = std::iter::once(None).chain(PLATFORMS.into_iter().map(Some));
        for (index, option) in options.enumerate() {
            let label = option.map_or_else(
                || t!("rewards-filter-all"),
                |platform| platform_name(platform).to_owned(),
            );
            filters = filters.child(pressable(
                ("press-reward-filter", index),
                Button::new(("reward-filter", index))
                    .ghost()
                    .label(label)
                    .selected(self.filter == option)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = option;
                        cx.notify();
                    })),
            ));
        }
        let overlays = &self.state.read(cx).overlays;
        let address = overlays
            .pages
            .iter()
            .find(|page| page.route == "rewards")
            .map(|page| page.url.clone())
            .filter(|_| overlays.enabled);
        let copied = self.copied;
        let copy = address.map(|address| {
            pressable(
                "press-reward-overlay-copy",
                Button::new("reward-overlay-copy")
                    .icon(Icon::new(CatalogIcon::Copy))
                    .label(if copied {
                        t!("rewards-overlay-copied")
                    } else {
                        t!("rewards-overlay-copy")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                        this.copied = true;
                        cx.notify();
                    })),
            )
        });
        Toolbar::new("rewards-toolbar")
            .w_full()
            .content(
                div().flex_1().child(
                    Input::new(&self.search)
                        .prefix(Icon::new(IconName::Search))
                        .cleanable(true),
                ),
            )
            .content(filters)
            .content(pressable(
                "press-reward-refresh",
                Button::new("reward-refresh")
                    .icon(Icon::new(CatalogIcon::RefreshCw))
                    .tooltip(t!("rewards-refresh"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.load_reward_mappings();
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .when_some(copy, |toolbar, copy| toolbar.content(copy))
            .content(pressable(
                "press-reward-history",
                Button::new("reward-history")
                    .icon(IconName::PanelRightOpen)
                    .tooltip(t!("rewards-section-activity"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_history(window, cx))),
            ))
            .content(pressable(
                "press-reward-new",
                Button::new("reward-new")
                    .primary()
                    .label(t!("rewards-new"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_new(window, cx))),
            ))
    }

    /// La primera tarjeta de la cuadrícula: crea una asociación.
    fn new_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, hover) = (theme.muted_foreground, theme.border, theme.secondary);
        v_flex()
            .id("reward-new-card")
            .flex_1()
            .min_w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .items_center()
            .justify_center()
            .gap_2()
            .border_1()
            .border_dashed()
            .border_color(border)
            .rounded_lg()
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(Icon::new(IconName::Plus).size_6())
            .child(div().font_semibold().child(t!("rewards-new")))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("rewards-new-hint")),
            )
            .on_click(cx.listener(|this, _, window, cx| this.open_new(window, cx)))
    }

    fn mapping_card(
        &self,
        index: usize,
        mapping: &RewardMapping,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, cover) = (theme.muted_foreground, theme.border, theme.secondary);
        let (name, _, _) = brand(mapping.key().platform());
        let thumbnail = self.state.read(cx).thumbnails.path(mapping.media());
        let picture = media_cover(mapping.kind(), mapping.media(), thumbnail, muted);
        let media = format!(
            "{} {}",
            kind_label(mapping.kind()),
            file_name(mapping.media())
        );
        let (edit, remove) = (mapping.clone(), mapping.clone());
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
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .items_center()
                    .justify_center()
                    .bg(cover)
                    .child(picture),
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
                                    .child(SharedString::from(mapping.key().title().to_owned())),
                            )
                            .child(Tag::primary().child(name)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(media)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(display_summary(&mapping.display()))),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .child(pressable(
                                ("press-reward-edit", index),
                                Button::new(("reward-edit", index))
                                    .small()
                                    .label(t!("rewards-edit"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_form(FormTarget::Edit(edit.clone()), window, cx);
                                    })),
                            ))
                            .child(pressable(
                                ("press-reward-remove", index),
                                Button::new(("reward-remove", index))
                                    .small()
                                    .ghost()
                                    .label(t!("rewards-remove"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_remove(&remove, window, cx);
                                    })),
                            )),
                    ),
            )
    }
}

fn activity_line(activity: &RewardActivity) -> String {
    format!(
        "{} «{}» · {}",
        platform_name(activity.platform),
        activity.title,
        activity.result
    )
}

/// Contenido del panel lateral: los canjes de la sesión, del más nuevo al más antiguo.
struct RewardHistory {
    state: Entity<UiState>,
    _observe: Subscription,
}

impl RewardHistory {
    fn new(state: Entity<UiState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _observe: observe,
        }
    }
}

impl Render for RewardHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let lines: Vec<String> = self
            .state
            .read(cx)
            .rewards
            .activity()
            .rev()
            .map(activity_line)
            .collect();
        v_flex()
            .gap_2()
            .when(lines.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-activity-empty")),
                )
            })
            .children(
                lines
                    .into_iter()
                    .map(|line| div().text_sm().child(SharedString::from(line))),
            )
    }
}

/// Si la asociación pasa el filtro de plataforma y la búsqueda (título o archivo, sin mirar mayúsculas).
fn is_shown(mapping: &RewardMapping, filter: Option<Platform>, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    filter.is_none_or(|platform| mapping.key().platform() == platform)
        && (mapping.key().title().to_lowercase().contains(&query)
            || file_name(mapping.media()).to_lowercase().contains(&query))
}

impl Render for RewardsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let model = self.state.read(cx).rewards.clone();

        let (mappings, warnings, read_error) = match model.mappings() {
            MappingsState::Loaded { mappings, warnings } => {
                (mappings.clone(), warnings.clone(), None)
            }
            MappingsState::Failed(reason) => (Vec::new(), Vec::new(), Some(reason.clone())),
            MappingsState::Idle => (Vec::new(), Vec::new(), None),
        };
        let error = self.error.clone();

        let query = self.search.read(cx).value().to_string();
        let mut cards = vec![self.new_card(cx).into_any_element()];
        for (index, mapping) in mappings.iter().enumerate() {
            if is_shown(mapping, self.filter, &query) {
                cards.push(self.mapping_card(index, mapping, cx).into_any_element());
            }
        }
        let no_matches = !mappings.is_empty() && cards.len() == 1;

        v_flex()
            .id("rewards")
            .size_full()
            .overflow_y_scrollbar()
            .px_4()
            .pb_4()
            .gap_2()
            .child(self.toolbar(cx))
            .when_some(error, |this, error| {
                this.child(div().text_color(danger).child(SharedString::from(error)))
            })
            .when_some(read_error, |this, reason| {
                this.child(
                    div()
                        .text_color(danger)
                        .child(t!("rewards-read-failed", reason = reason.as_str())),
                )
            })
            .children(warnings.into_iter().map(|warning| {
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("rewards-discarded", warning = warning.as_str()))
            }))
            .when(model.mappings() == &MappingsState::Idle, |this| {
                this.child(div().text_color(muted).child(t!("rewards-loading")))
            })
            .when(no_matches, |this| {
                this.child(div().text_color(muted).child(t!("rewards-no-matches")))
            })
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .children(cards)
                    .children(grid_fillers(CARD_WIDTH)),
            )
    }
}

/// Contenido del diálogo de alta y edición de una asociación.
struct RewardForm {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    original: Option<RewardMapping>,
    platform: Platform,
    /// Recompensa elegida en el menú.
    chosen: String,
    /// Opciones que tiene ahora el menú, para no rehacerlo con cada cambio del estado.
    options: Vec<SharedString>,
    rewards: Entity<SelectState<Vec<SharedString>>>,
    /// Título escrito a mano, solo si la plataforma no responde.
    title: Entity<InputState>,
    media: Entity<InputState>,
    volume: Entity<SliderState>,
    scale: Entity<InputState>,
    x: Entity<InputState>,
    y: Entity<InputState>,
    random: bool,
    /// Si se está dando de alta una recompensa nueva en la plataforma.
    creating: bool,
    /// Título enviado a crear, para elegirlo cuando la plataforma lo liste.
    pending: Option<String>,
    new_title: Entity<InputState>,
    new_cost: Entity<InputState>,
    new_description: Entity<InputState>,
    requires_input: bool,
    color: Entity<ColorPickerState>,
    /// Recompensa cuyos datos están ahora en los campos.
    filled: Option<PlatformReward>,
    saving: Option<Saving>,
    error: Option<String>,
    _subscriptions: [Subscription; 3],
}

impl RewardForm {
    fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        target: FormTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (original, platform, chosen) = match target {
            FormTarget::New { platform, title } => (None, platform, title),
            FormTarget::Edit(mapping) => {
                let (platform, title) =
                    (mapping.key().platform(), mapping.key().title().to_owned());
                (Some(mapping), platform, title)
            }
        };
        let display = original.as_ref().map(RewardMapping::display);
        let (x, y) = match display.map(|display| display.position) {
            Some(RewardPosition::At { x, y }) => (x, y),
            _ => (0, 0),
        };
        let rewards = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let title = cx.new(|cx| InputState::new(window, cx).default_value(chosen.clone()));
        let media = original
            .as_ref()
            .map(|mapping| mapping.media().display().to_string())
            .unwrap_or_default();
        let media = cx.new(|cx| InputState::new(window, cx).default_value(media));
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(1.0)
                .step(0.01)
                .default_value(display.map_or(1.0, |d| d.volume))
        });
        let scale = display.map_or(1.0, |d| d.scale).to_string();
        let scale = cx.new(|cx| {
            InputState::new(window, cx)
                .step(0.1)
                .min(0.1)
                .default_value(scale)
        });
        let mut distance = |value: i32| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .step(10.0)
                    .default_value(value.to_string())
            })
        };
        let (x, y) = (distance(x), distance(y));
        let new_title = cx.new(|cx| InputState::new(window, cx));
        let new_cost = cx.new(|cx| {
            InputState::new(window, cx)
                .step(10.0)
                .min(1.0)
                .default_value("100")
        });
        let new_description = cx.new(|cx| InputState::new(window, cx));
        let color = cx.new(|cx| ColorPickerState::new(window, cx));
        let subscriptions = [
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.finish_saving(window, cx);
                this.sync_rewards(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(
                &rewards,
                window,
                |this, _, event: &SelectEvent<Vec<SharedString>>, window, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.chosen = value.as_ref().map(ToString::to_string).unwrap_or_default();
                    this.fill_details(window, cx);
                    cx.notify();
                },
            ),
            cx.subscribe(&volume, |_, _, _: &SliderEvent, cx| cx.notify()),
        ];
        let mut form = Self {
            state,
            bridge,
            random: matches!(display.map(|d| d.position), Some(RewardPosition::Random)),
            original,
            platform,
            chosen,
            options: Vec::new(),
            rewards,
            title,
            media,
            volume,
            scale,
            x,
            y,
            creating: false,
            pending: None,
            new_title,
            new_cost,
            new_description,
            requires_input: false,
            color,
            filled: None,
            saving: None,
            error: None,
            _subscriptions: subscriptions,
        };
        form.load_rewards(false, cx);
        form.sync_rewards(window, cx);
        form
    }

    /// Pide las recompensas de la plataforma si faltan, o siempre con `force`.
    fn load_rewards(&mut self, force: bool, cx: &mut Context<Self>) {
        let missing = matches!(
            self.state.read(cx).rewards.catalog(self.platform),
            CatalogState::Idle | CatalogState::Failed(_)
        );
        if (force || missing)
            && let Err(error) = self.bridge.list_rewards(self.platform)
        {
            self.error = Some(t!("rewards-launch-failed", error = error.to_string()));
        }
    }

    fn sync_rewards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut options: Vec<SharedString> =
            match self.state.read(cx).rewards.catalog(self.platform) {
                CatalogState::Loaded(rewards) => rewards
                    .iter()
                    .map(|reward| SharedString::from(reward.title.clone()))
                    .collect(),
                _ => Vec::new(),
            };
        // La recompensa recién creada queda elegida en cuanto aparece.
        if let Some(title) = self.pending.clone()
            && options.iter().any(|option| option.as_ref() == title)
        {
            self.chosen = title;
            self.pending = None;
            self.creating = false;
            self.options.clear();
        }
        let chosen = SharedString::from(self.chosen.clone());
        // Una asociación antigua puede apuntar a un título que la plataforma ya no lista.
        if !chosen.is_empty() && !options.contains(&chosen) {
            options.push(chosen.clone());
        }
        self.fill_details(window, cx);
        if options == self.options {
            return;
        }
        self.options.clone_from(&options);
        self.rewards.update(cx, |select, cx| {
            select.set_items(options, window, cx);
            select.set_selected_value(&chosen, window, cx);
        });
    }

    fn set_platform(&mut self, platform: Platform, window: &mut Window, cx: &mut Context<Self>) {
        if self.platform != platform {
            self.platform = platform;
            self.chosen.clear();
            self.pending = None;
            self.options.clear();
            self.rewards
                .update(cx, |select, cx| select.set_items(Vec::new(), window, cx));
            self.load_rewards(false, cx);
            self.sync_rewards(window, cx);
            cx.notify();
        }
    }

    /// La recompensa elegida, tal como la lista la plataforma.
    fn selected_reward(&self, cx: &Context<Self>) -> Option<PlatformReward> {
        match self.state.read(cx).rewards.catalog(self.platform) {
            CatalogState::Loaded(rewards) => rewards
                .iter()
                .find(|reward| reward.title == self.chosen)
                .cloned(),
            _ => None,
        }
    }

    /// Copia en los campos los datos de la recompensa elegida, solo cuando cambian.
    fn fill_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.creating {
            return;
        }
        let Some(reward) = self.selected_reward(cx) else {
            return;
        };
        if self.filled.as_ref() == Some(&reward) {
            return;
        }
        let cost = reward.cost.unwrap_or(1).to_string();
        for (input, value) in [
            (&self.new_title, reward.title.clone()),
            (&self.new_description, reward.description.clone()),
            (&self.new_cost, cost),
        ] {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        if let Ok(color) = gpui_kit::Hsla::parse_hex(&reward.color) {
            self.color
                .update(cx, |state, cx| state.set_value(color, window, cx));
        }
        self.requires_input = reward.requires_input;
        self.filled = Some(reward);
        cx.notify();
    }

    /// Cambia entre usar una existente y crear una, dejando los campos acordes.
    fn set_creating(&mut self, creating: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.creating = creating;
        self.error = None;
        self.filled = None;
        if creating {
            for (input, value) in [
                (&self.new_title, ""),
                (&self.new_description, ""),
                (&self.new_cost, "100"),
            ] {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
            self.requires_input = false;
        } else {
            self.fill_details(window, cx);
        }
        cx.notify();
    }

    /// La recompensa escrita en los campos; `None` si le falta el título o el coste no es mayor que 0.
    fn draft(&self, cx: &Context<Self>) -> Option<NewReward> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let title = text(&self.new_title);
        let cost = text(&self.new_cost)
            .parse::<u64>()
            .ok()
            .filter(|c| *c > 0)?;
        (!title.is_empty()).then(|| NewReward {
            title,
            cost,
            description: text(&self.new_description),
            requires_input: self.requires_input,
            color: hex_color(self.color.read(cx).value()),
        })
    }

    /// Envía a la plataforma la recompensa de los campos: la crea, o cambia la `id`.
    fn save_reward(&mut self, id: Option<String>, then_save: bool, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        let Some(reward) = self.draft(cx) else {
            self.error = Some(t!("rewards-create-invalid"));
            cx.notify();
            return;
        };
        let title = reward.title.clone();
        match self.bridge.save_reward(self.platform, id, reward) {
            Ok(ticket) => {
                self.saving = Some(Saving {
                    ticket,
                    title,
                    then_save,
                });
                self.error = None;
            }
            Err(error) => {
                self.error = Some(t!("rewards-launch-failed", error = error.to_string()));
            }
        }
        cx.notify();
    }

    /// Recoge la respuesta de la plataforma al guardado en curso, si ya llegó.
    fn finish_saving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ticket) = self.saving.as_ref().map(|saving| saving.ticket) else {
            return;
        };
        let saved = self.state.read(cx).rewards.saved();
        let Some(outcome) = saved.filter(|outcome| outcome.ticket == ticket).cloned() else {
            return;
        };
        let Some(saving) = self.saving.take() else {
            return;
        };
        match outcome.error {
            // La plataforma rechazó la recompensa: lo local (medio, volumen, escala) se guarda igual.
            Some(reason) if saving.then_save => {
                self.error = Some(match self.launch_mapping(cx) {
                    Ok(()) => t!("rewards-saved-local", reason = reason.as_str()),
                    Err(error) => error,
                });
                cx.notify();
            }
            Some(reason) => self.error = Some(reason),
            None if saving.then_save => {
                // La asociación se identifica por el título: con el nuevo, se renombra con ella.
                self.chosen = saving.title;
                self.filled = None;
                self.save_mapping(window, cx);
            }
            None => self.pending = Some(saving.title),
        }
    }

    /// Campos de la recompensa y el botón que los envía a la plataforma.
    fn reward_fields(
        &self,
        creating: bool,
        loading: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = |text: String| div().text_sm().font_semibold().child(text);
        v_flex()
            .gap_2()
            .child(label(if creating {
                t!("rewards-create-title")
            } else {
                t!("rewards-reward-title")
            }))
            .child(Input::new(&self.new_title))
            .child(label(t!("rewards-create-description")))
            .child(Input::new(&self.new_description))
            .child(
                h_flex()
                    .gap_2()
                    .items_end()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(label(t!("rewards-create-color")))
                            .child(ColorSelect::new(&self.color)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("rewards-create-cost")))
                            .child(NumberInput::new(&self.new_cost)),
                    ),
            )
            .child(
                Switch::new("reward-requires-input")
                    .label(t!("rewards-create-requires-input"))
                    .checked(self.requires_input)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.requires_input = *checked;
                        cx.notify();
                    })),
            )
            // Los cambios de una existente los envía «Guardar»; solo crearla tiene su botón.
            .when(creating, |this| {
                this.child(
                    Button::new("reward-save-platform")
                        .label(t!("rewards-create-submit"))
                        .loading(loading || self.saving.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.save_reward(None, false, cx))),
                )
            })
    }

    fn manual(&self, cx: &Context<Self>) -> bool {
        matches!(
            self.state.read(cx).rewards.catalog(self.platform),
            CatalogState::Failed(_)
        )
    }

    fn values(&self, cx: &Context<Self>) -> FormValues {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        FormValues {
            platform: self.platform,
            // Sin terminar de crear no hay recompensa elegida, y guardar lo rechaza.
            title: if self.creating {
                String::new()
            } else if self.manual(cx) {
                text(&self.title)
            } else {
                self.chosen.clone()
            },
            media: text(&self.media),
            volume: format!("{:.2}", self.volume.read(cx).value().end()),
            scale: text(&self.scale),
            random: self.random,
            x: text(&self.x),
            y: text(&self.y),
        }
    }

    /// El «Guardar» del diálogo: si cambió algo de la recompensa, lo envía antes a su plataforma.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        // La asociación se comprueba antes de tocar la plataforma, para no dejar el cambio a medias.
        let values = self.values(cx);
        let invalid = match &self.original {
            Some(original) => mapping_edit(original, &values).err(),
            None => new_mapping(&values).err(),
        };
        if let Some(error) = invalid {
            self.error = Some(error.message());
            cx.notify();
            return;
        }
        if !self.creating
            && let Some(found) = self.selected_reward(cx).filter(|found| found.editable)
            && self
                .draft(cx)
                .is_none_or(|draft| reward_changed(&found, &draft))
        {
            self.save_reward(Some(found.id), true, cx);
            return;
        }
        self.save_mapping(window, cx);
    }

    /// Guarda la asociación y cierra el diálogo.
    fn save_mapping(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.launch_mapping(cx) {
            Ok(()) => window.close_dialog(cx),
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }

    /// Manda guardar la asociación que describen los campos.
    fn launch_mapping(&self, cx: &mut Context<Self>) -> Result<(), String> {
        let values = self.values(cx);
        let launched = match &self.original {
            Some(original) => {
                mapping_edit(original, &values).map(|edit| self.bridge.edit_reward_mapping(edit))
            }
            None => new_mapping(&values).map(|new| self.bridge.add_reward_mapping(new)),
        };
        match launched {
            Ok(result) => {
                result.map_err(|error| t!("rewards-launch-failed", error = error.to_string()))
            }
            Err(error) => Err(error.message()),
        }
    }

    /// Abre el selector de archivos del sistema y pone la ruta elegida en el campo del medio.
    fn pick_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let media = self.media.clone();
        cx.spawn_in(window, async move |_, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            if let Some(path) = paths.into_iter().next() {
                let _ = media.update_in(cx, |input, window, cx| {
                    input.set_value(path.display().to_string(), window, cx);
                });
            }
        })
        .detach();
    }
}

impl Render for RewardForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (danger, muted) = (cx.theme().danger, cx.theme().muted_foreground);
        let label = |text: String| div().text_sm().font_semibold().child(text);
        let editing = self.original.is_some();
        let mut platforms = h_flex().gap_1();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            platforms = platforms.child(pressable(
                ("press-reward-platform", index),
                Button::new(("reward-platform", index))
                    .small()
                    .label(platform_name(platform))
                    .selected(self.platform == platform)
                    // La plataforma identifica la recompensa: una asociación que existe no se pasa a otra.
                    .disabled(editing)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_platform(platform, window, cx);
                    })),
            ));
        }
        let failure = match self.state.read(cx).rewards.catalog(self.platform) {
            CatalogState::Failed(reason) => Some(reason.clone()),
            _ => None,
        };
        let loading = self.state.read(cx).rewards.catalog(self.platform) == &CatalogState::Loading;
        let placeholder = if loading {
            t!("rewards-form-loading")
        } else {
            t!("rewards-form-choose")
        };
        let selected = self.selected_reward(cx);
        let percent = format!("{:.0} %", self.volume.read(cx).value().end() * 100.0);
        let reward = h_flex()
            .gap_2()
            .child(div().flex_1().map(|this| {
                if failure.is_some() {
                    this.child(Input::new(&self.title))
                } else {
                    this.child(
                        Select::new(&self.rewards)
                            .menu_width(px(420.0))
                            .placeholder(placeholder),
                    )
                }
            }))
            .child(pressable(
                "press-reward-reload",
                Button::new("reward-reload")
                    .icon(Icon::new(CatalogIcon::RefreshCw))
                    .tooltip(t!("rewards-refresh"))
                    .disabled(loading)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.load_rewards(true, cx);
                        cx.notify();
                    })),
            ));
        v_flex()
            .gap_2()
            .child(label(t!("rewards-form-platform")))
            .child(platforms)
            .child(label(t!("rewards-form-reward")))
            // Una asociación ya hecha usa una recompensa existente: no ofrece crear otra.
            .when(self.original.is_none(), |this| {
                this.child(h_flex().gap_1().children([false, true].map(|creating| {
                    Button::new(("reward-origin", usize::from(creating)))
                        .ghost()
                        .label(if creating {
                            t!("rewards-form-new")
                        } else {
                            t!("rewards-form-existing")
                        })
                        .selected(self.creating == creating)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_creating(creating, window, cx);
                        }))
                })))
            })
            .map(|this| {
                if self.creating {
                    return this.child(self.reward_fields(true, loading, cx));
                }
                let this = this.child(reward);
                match selected {
                    Some(found) if found.editable => {
                        this.child(self.reward_fields(false, loading, cx))
                    }
                    Some(found) => this.child(
                        h_flex()
                            .gap_2()
                            .when_some(
                                gpui_kit::Hsla::parse_hex(&found.color).ok(),
                                |row, color| row.child(div().size_4().rounded_sm().bg(color)),
                            )
                            .child(div().text_sm().text_color(muted).child(t!(
                                "rewards-form-readonly",
                                cost = found.cost.unwrap_or(0).to_string()
                            ))),
                    ),
                    None => this,
                }
            })
            .when_some(failure, |this, reason| {
                this.child(div().text_sm().text_color(danger).child(reason))
            })
            .child(label(t!("rewards-form-media")))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.media)))
                    .child(pressable(
                        "press-reward-pick",
                        Button::new("reward-pick")
                            .label(t!("rewards-form-pick"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.pick_media(window, cx)),
                            ),
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("rewards-form-media-hint")),
            )
            .child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(label(t!("rewards-form-volume")))
                                    .child(div().text_sm().text_color(muted).child(percent)),
                            )
                            .child(Slider::new(&self.volume)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("rewards-form-scale")))
                            .child(NumberInput::new(&self.scale)),
                    ),
            )
            .child(
                Switch::new("reward-random")
                    .label(t!("rewards-form-random"))
                    .checked(self.random)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.random = *checked;
                        cx.notify();
                    })),
            )
            .when(!self.random, |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .child(
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .child(label(t!("rewards-form-x")))
                                .child(NumberInput::new(&self.x)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .child(label(t!("rewards-form-y")))
                                .child(NumberInput::new(&self.y)),
                        ),
                )
            })
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(pressable(
                        "press-reward-cancel",
                        Button::new("reward-cancel")
                            .label(t!("rewards-cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ))
                    .child(pressable(
                        "press-reward-save",
                        Button::new("reward-save")
                            .primary()
                            .label(t!("rewards-save"))
                            .loading(self.saving.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use syon_app::RewardKey;

    fn values() -> FormValues {
        FormValues {
            platform: Platform::Twitch,
            title: "Baile".to_owned(),
            media: "/medios/baile.mp4".to_owned(),
            volume: String::new(),
            scale: String::new(),
            random: false,
            x: String::new(),
            y: String::new(),
        }
    }

    fn mapping(duration: Option<Duration>) -> RewardMapping {
        let display = RewardDisplay {
            volume: 0.4,
            scale: 2.0,
            position: RewardPosition::At { x: 5, y: 6 },
            duration,
        };
        let media = if duration.is_some() {
            "/m/a.png"
        } else {
            "/m/a.mp4"
        };
        RewardMapping::new(
            RewardKey::new(Platform::Twitch, "Baile").unwrap(),
            media.into(),
            display,
        )
        .unwrap()
    }

    #[test]
    fn un_formulario_nuevo_solo_con_titulo_y_medio_deja_lo_demas_por_defecto() {
        let new = new_mapping(&values()).unwrap();
        assert_eq!(new.platform, Platform::Twitch);
        assert_eq!(new.title, "Baile");
        assert_eq!(new.media, std::path::PathBuf::from("/medios/baile.mp4"));
        assert_eq!(
            (new.volume, new.scale, new.position, new.duration),
            (None, None, None, None)
        );
    }

    #[test]
    fn los_numeros_aceptan_coma_decimal_y_la_posicion_completa_el_cero() {
        let mut form = values();
        form.volume = " 0,5 ".to_owned();
        form.scale = "1.5".to_owned();
        form.x = "-10".to_owned();
        let new = new_mapping(&form).unwrap();
        assert_eq!(new.volume, Some(0.5));
        assert_eq!(new.scale, Some(1.5));
        assert_eq!(new.position, Some(RewardPosition::At { x: -10, y: 0 }));
        form.random = true;
        assert_eq!(
            new_mapping(&form).unwrap().position,
            Some(RewardPosition::Random)
        );
    }

    #[test]
    fn un_campo_que_no_es_numero_o_un_medio_vacio_se_rechazan_antes_de_enviar() {
        let mut form = values();
        form.volume = "alto".to_owned();
        assert!(matches!(
            new_mapping(&form),
            Err(FormError::InvalidNumber(_))
        ));
        let mut form = values();
        form.media = "   ".to_owned();
        assert_eq!(new_mapping(&form), Err(FormError::EmptyMedia));
        assert!(!FormError::EmptyMedia.message().is_empty());
    }

    #[test]
    fn editar_sin_tocar_nada_conserva_el_titulo_y_la_duracion() {
        let original = mapping(Some(Duration::from_secs(3)));
        let mut form = values();
        form.media = String::new();
        let edit = mapping_edit(&original, &form).unwrap();
        assert_eq!(edit.rename, None);
        assert_eq!(edit.media, None);
        assert_eq!(edit.duration, DurationChange::Keep);
        assert_eq!(edit.title, "Baile");
    }

    #[test]
    fn editar_con_otro_titulo_lo_pide() {
        let original = mapping(None);
        let mut form = values();
        form.title = " Baile épico ".to_owned();
        let edit = mapping_edit(&original, &form).unwrap();
        assert_eq!(edit.rename.as_deref(), Some("Baile épico"));
    }

    #[test]
    fn el_filtro_y_la_busqueda_deciden_que_tarjetas_se_ven() {
        let mapping = mapping(None);
        let platform = mapping.key().platform();
        let title = mapping.key().title().to_uppercase();
        assert!(is_shown(&mapping, None, ""));
        assert!(is_shown(&mapping, Some(platform), &title));
        assert!(!is_shown(&mapping, None, "no existe"));
        let other = PLATFORMS.into_iter().find(|other| *other != platform);
        assert!(!is_shown(&mapping, other, ""));
    }

    #[test]
    fn el_resumen_dice_el_volumen_la_escala_la_posicion_y_la_duracion() {
        let text = display_summary(&mapping(Some(Duration::from_secs(3))).display());
        assert!(text.contains("0.4") && text.contains('2'), "{text}");
        assert!(text.contains('5') && text.contains('6'), "{text}");
        assert!(text.contains('3'), "{text}");
    }

    #[test]
    fn el_nombre_del_archivo_no_lleva_la_carpeta() {
        assert_eq!(file_name(Path::new("/medios/baile.mp4")), "baile.mp4");
    }

    fn platform_reward() -> PlatformReward {
        PlatformReward {
            id: "1".to_owned(),
            title: "Baile".to_owned(),
            cost: Some(100),
            enabled: true,
            description: String::new(),
            color: "#FF8000".to_owned(),
            requires_input: false,
            editable: true,
        }
    }

    #[test]
    fn solo_un_cambio_de_la_recompensa_se_envia_a_la_plataforma() {
        let current = platform_reward();
        let same = NewReward {
            title: current.title.clone(),
            cost: 100,
            description: String::new(),
            requires_input: false,
            color: hex_color(gpui_kit::Hsla::parse_hex(&current.color).ok()),
        };
        assert!(!reward_changed(&current, &same));

        let changes: [fn(&mut NewReward); 5] = [
            |draft| draft.title = "Salto".to_owned(),
            |draft| draft.cost = 200,
            |draft| draft.description = "Una".to_owned(),
            |draft| draft.requires_input = true,
            |draft| draft.color = "#000000".to_owned(),
        ];
        for change in changes {
            let mut draft = same.clone();
            change(&mut draft);
            assert!(reward_changed(&current, &draft), "{draft:?}");
        }
    }
}
