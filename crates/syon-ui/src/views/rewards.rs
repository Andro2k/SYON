//! Pantalla de Recompensas: las asociaciones recompensa → medio (alta, edición y baja), las recompensas que ya tiene
//! cada plataforma para elegir una sin escribir su título, y los canjes recientes.
//!
//! La vista solo arma lo que la persona escribió y se lo entrega al engine por el puente; las reglas (qué medio vale,
//! qué rango tiene el volumen, que no se pierda nada al guardar) son de `syon-app`. Lo que sí hay aquí, y se prueba
//! sin GPUI, es convertir el texto de los campos en esos datos.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    bridge::EngineBridge,
    models::{CatalogState, MappingsState, PLATFORMS, RewardActivity, UiState},
};
use gpui_kit::component::{
    ActiveTheme, Disableable as _, Selectable as _, Sizable as _, StyledExt, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, PathPromptOptions, Render, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use std::{path::Path, rc::Rc, time::Duration};
use syon_app::{
    DurationChange, MappingEdit, MediaKind, NewMapping, PlatformReward, RewardDisplay, RewardKey,
    RewardMapping, RewardPosition,
};
use syon_domain::Platform;

/// Cuántos canjes recientes se enseñan.
const ACTIVITY_SHOWN: usize = 10;

const fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
    }
}

/// Identificador del botón de cada recompensa del catálogo; distinto por plataforma para que los índices no choquen.
const fn use_button_id(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "reward-use-kick",
        Platform::Twitch => "reward-use-twitch",
    }
}

/// Identificador de la animación de pulsación de esos mismos botones.
const fn press_button_id(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "press-reward-use-kick",
        Platform::Twitch => "press-reward-use-twitch",
    }
}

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
    duration: String,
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

/// La duración en segundos; vacía es «sin indicar».
fn duration(text: &str) -> Result<Option<Duration>, FormError> {
    let field = t!("rewards-form-duration");
    let Some(seconds) = optional_number::<f32>(text, &field)? else {
        return Ok(None);
    };
    Duration::try_from_secs_f32(seconds)
        .map(Some)
        .map_err(|_| FormError::InvalidNumber(field))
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
        duration: duration(&values.duration)?,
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
        duration: match duration(&values.duration)? {
            Some(seconds) => DurationChange::Set(seconds),
            None => DurationChange::Clear,
        },
    })
}

/// La asociación de una recompensa de la plataforma, si la tiene.
fn mapping_of<'a>(
    mappings: &'a [RewardMapping],
    platform: Platform,
    title: &str,
) -> Option<&'a RewardMapping> {
    let key = RewardKey::new(platform, title).ok()?;
    mappings.iter().find(|mapping| mapping.key() == &key)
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
    _observe: Subscription,
}

impl RewardsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        let mut view = Self {
            state,
            bridge,
            error: None,
            _observe: observe,
        };
        let first = view.bridge.load_reward_mappings();
        view.note(first);
        view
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
        let bridge = Rc::clone(&self.bridge);
        let form = cx.new(|cx| RewardForm::new(bridge, target, window, cx));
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

    fn mapping_row(
        &self,
        index: usize,
        mapping: &RewardMapping,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let platform = mapping.key().platform();
        let detail = format!(
            "{} {} · {}",
            kind_label(mapping.kind()),
            file_name(mapping.media()),
            display_summary(&mapping.display())
        );
        let (edit, remove) = (mapping.clone(), mapping.clone());
        h_flex()
            .gap_3()
            .items_center()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(Tag::secondary().child(platform_label(platform)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .font_semibold()
                            .truncate()
                            .child(SharedString::from(mapping.key().title().to_owned())),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(detail)),
                    ),
            )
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
            ))
    }

    fn catalog_row(
        &self,
        platform: Platform,
        index: usize,
        reward: &PlatformReward,
        mapping: Option<&RewardMapping>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let target = match mapping {
            Some(mapping) => FormTarget::Edit(mapping.clone()),
            None => FormTarget::New {
                platform,
                title: reward.title.clone(),
            },
        };
        let (label, associated) = if mapping.is_some() {
            (t!("rewards-edit"), true)
        } else {
            (t!("rewards-catalog-associate"), false)
        };
        h_flex()
            .gap_3()
            .items_center()
            .p_2()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .child(SharedString::from(reward.title.clone())),
            )
            .when_some(reward.cost, |this, cost| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-catalog-cost", cost = cost)),
                )
            })
            .when(!reward.enabled, |this| {
                this.child(Tag::warning().child(t!("rewards-catalog-disabled")))
            })
            .when(associated, |this| {
                this.child(Tag::success().child(t!("rewards-catalog-associated")))
            })
            .child(pressable(
                (press_button_id(platform), index),
                Button::new((use_button_id(platform), index))
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_form(target.clone(), window, cx);
                    })),
            ))
    }

    fn catalog_section(
        &self,
        platform: Platform,
        mappings: &[RewardMapping],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let catalog = self.state.read(cx).rewards.catalog(platform).clone();
        let loading = catalog == CatalogState::Loading;
        let mut section = v_flex().gap_2().child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().font_semibold().child(platform_label(platform)))
                .child(pressable(
                    SharedString::from(format!("press-catalog-{}", platform_label(platform))),
                    Button::new(SharedString::from(format!(
                        "catalog-{}",
                        platform_label(platform)
                    )))
                    .small()
                    .label(t!("rewards-catalog-load"))
                    .disabled(loading)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.list_rewards(platform);
                        this.note(result);
                        cx.notify();
                    })),
                )),
        );
        match catalog {
            CatalogState::Idle => {
                section = section.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-catalog-idle")),
                );
            }
            CatalogState::Loading => {
                section = section.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-catalog-loading")),
                );
            }
            CatalogState::Failed(reason) => {
                section = section.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(SharedString::from(reason)),
                );
            }
            CatalogState::Loaded(rewards) if rewards.is_empty() => {
                section = section.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-catalog-empty")),
                );
            }
            CatalogState::Loaded(rewards) => {
                for (index, reward) in rewards.iter().enumerate() {
                    let mapping = mapping_of(mappings, platform, &reward.title);
                    section = section.child(self.catalog_row(platform, index, reward, mapping, cx));
                }
            }
        }
        section
    }
}

fn activity_line(activity: &RewardActivity) -> String {
    format!(
        "{} «{}» · {}",
        platform_label(activity.platform),
        activity.title,
        activity.result
    )
}

impl Render for RewardsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let model = self.state.read(cx).rewards.clone();
        let heading = |text: String| div().pt_2().text_lg().font_semibold().child(text);

        let (mappings, warnings, read_error) = match model.mappings() {
            MappingsState::Loaded { mappings, warnings } => {
                (mappings.clone(), warnings.clone(), None)
            }
            MappingsState::Failed(reason) => (Vec::new(), Vec::new(), Some(reason.clone())),
            MappingsState::Idle => (Vec::new(), Vec::new(), None),
        };
        let error = self
            .error
            .clone()
            .or_else(|| model.error().map(str::to_owned));

        let mut rows = Vec::with_capacity(mappings.len());
        for (index, mapping) in mappings.iter().enumerate() {
            rows.push(self.mapping_row(index, mapping, cx).into_any_element());
        }
        let mut catalogs = Vec::with_capacity(PLATFORMS.len());
        for platform in PLATFORMS {
            catalogs.push(
                self.catalog_section(platform, &mappings, cx)
                    .into_any_element(),
            );
        }
        let activity: Vec<_> = model.activity().rev().take(ACTIVITY_SHOWN).collect();

        v_flex()
            .id("rewards")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(pressable(
                        "press-reward-new",
                        Button::new("reward-new")
                            .primary()
                            .label(t!("rewards-new"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let target = FormTarget::New {
                                    platform: PLATFORMS[0],
                                    title: String::new(),
                                };
                                this.open_form(target, window, cx);
                            })),
                    ))
                    .child(pressable(
                        "press-reward-refresh",
                        Button::new("reward-refresh")
                            .label(t!("rewards-refresh"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let result = this.bridge.load_reward_mappings();
                                this.note(result);
                                cx.notify();
                            })),
                    )),
            )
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
            .child(heading(t!("rewards-section-mappings")))
            .when(model.mappings() == &MappingsState::Idle, |this| {
                this.child(div().text_color(muted).child(t!("rewards-loading")))
            })
            .when(
                rows.is_empty() && matches!(model.mappings(), MappingsState::Loaded { .. }),
                |this| this.child(div().text_color(muted).child(t!("rewards-empty"))),
            )
            .children(rows)
            .child(heading(t!("rewards-section-catalog")))
            .children(catalogs)
            .child(heading(t!("rewards-section-activity")))
            .when(activity.is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("rewards-activity-empty")),
                )
            })
            .children(activity.into_iter().map(|item| {
                div()
                    .text_sm()
                    .child(SharedString::from(activity_line(item)))
            }))
    }
}

/// Contenido del diálogo de alta y edición de una asociación.
struct RewardForm {
    bridge: Rc<EngineBridge>,
    /// La asociación que se edita; `None` si es nueva.
    original: Option<RewardMapping>,
    platform: Platform,
    title: Entity<InputState>,
    media: Entity<InputState>,
    volume: Entity<InputState>,
    scale: Entity<InputState>,
    x: Entity<InputState>,
    y: Entity<InputState>,
    duration: Entity<InputState>,
    random: bool,
    error: Option<String>,
}

impl RewardForm {
    fn new(
        bridge: Rc<EngineBridge>,
        target: FormTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (original, platform, title) = match target {
            FormTarget::New { platform, title } => (None, platform, title),
            FormTarget::Edit(mapping) => {
                let (platform, title) =
                    (mapping.key().platform(), mapping.key().title().to_owned());
                (Some(mapping), platform, title)
            }
        };
        let display = original.as_ref().map(RewardMapping::display);
        let (x, y) = match display.map(|display| display.position) {
            Some(RewardPosition::At { x, y }) => (x.to_string(), y.to_string()),
            _ => (String::new(), String::new()),
        };
        let mut field =
            |value: String| cx.new(|cx| InputState::new(window, cx).default_value(value));
        let title = field(title);
        let media = field(
            original
                .as_ref()
                .map(|mapping| mapping.media().display().to_string())
                .unwrap_or_default(),
        );
        let volume = field(display.map(|d| d.volume.to_string()).unwrap_or_default());
        let scale = field(display.map(|d| d.scale.to_string()).unwrap_or_default());
        let (x, y) = (field(x), field(y));
        let duration = field(
            display
                .and_then(|d| d.duration)
                .map(|d| d.as_secs_f32().to_string())
                .unwrap_or_default(),
        );
        Self {
            bridge,
            random: matches!(display.map(|d| d.position), Some(RewardPosition::Random)),
            original,
            platform,
            title,
            media,
            volume,
            scale,
            x,
            y,
            duration,
            error: None,
        }
    }

    fn values(&self, cx: &Context<Self>) -> FormValues {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        FormValues {
            platform: self.platform,
            title: text(&self.title),
            media: text(&self.media),
            volume: text(&self.volume),
            scale: text(&self.scale),
            random: self.random,
            x: text(&self.x),
            y: text(&self.y),
            duration: text(&self.duration),
        }
    }

    /// Convierte el formulario en una orden; si algún campo no vale lo dice sin cerrar el diálogo. Que el engine
    /// rechace después un dato (un archivo que no es medio, un título repetido) se ve en el aviso de la pantalla.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.values(cx);
        let launched = match &self.original {
            Some(original) => {
                mapping_edit(original, &values).map(|edit| self.bridge.edit_reward_mapping(edit))
            }
            None => new_mapping(&values).map(|new| self.bridge.add_reward_mapping(new)),
        };
        match launched {
            Ok(Ok(())) => window.close_dialog(cx),
            Ok(Err(error)) => {
                self.error = Some(t!("rewards-launch-failed", error = error.to_string()));
                cx.notify();
            }
            Err(error) => {
                self.error = Some(error.message());
                cx.notify();
            }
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
            platforms = platforms.child(
                pressable(
                    ("press-reward-platform", index),
                    Button::new(("reward-platform", index))
                        .small()
                        .label(platform_label(platform))
                        .selected(self.platform == platform)
                        // La plataforma identifica la recompensa: una asociación que existe no se pasa a otra.
                        .disabled(editing),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.platform = platform;
                    cx.notify();
                })),
            );
        }
        v_flex()
            .gap_2()
            .child(label(t!("rewards-form-platform")))
            .child(platforms)
            .child(label(t!("rewards-form-title")))
            .child(Input::new(&self.title))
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
                    .gap_2()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("rewards-form-volume")))
                            .child(Input::new(&self.volume)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(label(t!("rewards-form-scale")))
                            .child(Input::new(&self.scale)),
                    ),
            )
            .child(
                Checkbox::new("reward-random")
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
                                .child(Input::new(&self.x)),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap_1()
                                .child(label(t!("rewards-form-y")))
                                .child(Input::new(&self.y)),
                        ),
                )
            })
            .child(label(t!("rewards-form-duration")))
            .child(Input::new(&self.duration))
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
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    )),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            duration: String::new(),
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
        form.duration = "2,5".to_owned();
        let new = new_mapping(&form).unwrap();
        assert_eq!(new.volume, Some(0.5));
        assert_eq!(new.scale, Some(1.5));
        assert_eq!(new.position, Some(RewardPosition::At { x: -10, y: 0 }));
        assert_eq!(new.duration, Some(Duration::from_millis(2500)));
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
        form.duration = "-3".to_owned();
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
    fn editar_sin_tocar_nada_conserva_el_titulo_y_quita_la_duracion_vacia() {
        let original = mapping(Some(Duration::from_secs(3)));
        let mut form = values();
        form.media = String::new();
        let edit = mapping_edit(&original, &form).unwrap();
        assert_eq!(edit.rename, None);
        assert_eq!(edit.media, None);
        assert_eq!(edit.duration, DurationChange::Clear);
        assert_eq!(edit.title, "Baile");
    }

    #[test]
    fn editar_con_otro_titulo_y_duracion_los_pide() {
        let original = mapping(None);
        let mut form = values();
        form.title = " Baile épico ".to_owned();
        form.duration = "4".to_owned();
        let edit = mapping_edit(&original, &form).unwrap();
        assert_eq!(edit.rename.as_deref(), Some("Baile épico"));
        assert_eq!(edit.duration, DurationChange::Set(Duration::from_secs(4)));
    }

    #[test]
    fn la_asociacion_de_una_recompensa_se_encuentra_sin_mirar_mayusculas() {
        let mappings = [mapping(None)];
        assert!(mapping_of(&mappings, Platform::Twitch, " baile ").is_some());
        assert!(mapping_of(&mappings, Platform::Kick, "Baile").is_none());
        assert!(mapping_of(&mappings, Platform::Twitch, "   ").is_none());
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
}
