//! Webhooks salientes dentro de Ajustes → Conexiones (diseño 014 y diseño 016): no es una pantalla de la barra lateral
//! sino un panel que cuelga de la página de conexiones de [`crate::views::settings`].
//!
//! El panel lista los destinos de `webhooks.toml` con su estado, su interruptor, el envío de prueba y la baja, y abre un
//! diálogo para añadir uno. Nunca dibuja la dirección ni el secreto de un destino guardado: solo el host. El secreto de
//! un destino nuevo se genera en el formulario y se ve ahí, una sola vez, para copiarlo en el receptor. Las reglas de qué
//! es un destino válido y los cambios sobre el archivo están en [`crate::webhook_admin`].

use crate::{
    bridge::EngineBridge,
    i18n::t,
    models::{UiState, WebhookRow, WebhookTestState, WebhooksState},
    press::pressable,
    webhook_admin::{self, EditWebhook, NewWebhook, SecretChange},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _,
    WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState},
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, px,
};
use std::{collections::BTreeSet, io, rc::Rc};
use syon_app::{SUBSCRIBABLE_WEBHOOK_EVENTS, WebhookEventType, WebhookFormat, WebhookPlatform};
use syon_engine::generate_webhook_secret;

/// Orígenes que puede pedir un destino, en el orden en que se muestran.
const PLATFORMS: [WebhookPlatform; 3] = [
    WebhookPlatform::Kick,
    WebhookPlatform::Twitch,
    WebhookPlatform::App,
];

/// Formatos de carga, en el orden en que se muestran.
const FORMATS: [WebhookFormat; 2] = [WebhookFormat::Generic, WebhookFormat::Discord];

/// Nombre del origen en la interfaz.
fn platform_label(platform: WebhookPlatform) -> String {
    match platform {
        WebhookPlatform::Kick => "Kick".to_owned(),
        WebhookPlatform::Twitch => "Twitch".to_owned(),
        WebhookPlatform::App => t!("webhooks-platform-app"),
    }
}

/// Nombre del formato en la interfaz.
fn format_label(format: WebhookFormat) -> String {
    match format {
        WebhookFormat::Generic => t!("webhooks-format-generic"),
        WebhookFormat::Discord => "Discord".to_owned(),
    }
}

/// Nombre del evento en la interfaz.
fn event_label(kind: WebhookEventType) -> String {
    match kind {
        WebhookEventType::Subscription => t!("webhooks-event-subscription"),
        WebhookEventType::SubGift => t!("webhooks-event-sub-gift"),
        WebhookEventType::Follow => t!("webhooks-event-follow"),
        WebhookEventType::Followers => t!("webhooks-event-followers"),
        WebhookEventType::Reward => t!("webhooks-event-reward"),
        WebhookEventType::StreamStarted => t!("webhooks-event-stream-started"),
        WebhookEventType::StreamEnded => t!("webhooks-event-stream-ended"),
        WebhookEventType::Chat => t!("webhooks-event-chat"),
        WebhookEventType::Music => t!("webhooks-event-music"),
        WebhookEventType::Test => t!("webhooks-event-test"),
    }
}

/// Cuándo y cómo salió la última prueba de un destino, en una línea; `true` si fue bien.
fn test_line(state: &WebhookTestState) -> (String, Option<bool>) {
    match state {
        WebhookTestState::Sending => (t!("webhooks-test-sending"), None),
        WebhookTestState::Done(report) if report.ok => (
            t!(
                "webhooks-test-ok",
                status = report.status,
                millis = report.millis.to_string()
            ),
            Some(true),
        ),
        WebhookTestState::Done(report) => {
            let reason = match (&report.detail, report.status) {
                (Some(detail), _) => detail.clone(),
                (None, status) => t!("webhooks-test-status", status = status),
            };
            (
                t!(
                    "webhooks-test-failed",
                    millis = report.millis.to_string(),
                    reason = reason
                ),
                Some(false),
            )
        }
    }
}

/// Panel de webhooks de la página de conexiones de Ajustes.
pub(crate) struct WebhooksPanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Por qué no se pudo lanzar la última orden al engine (el hilo no arrancó).
    launch_error: Option<String>,
    /// Redibuja el panel cuando cambian los modelos.
    _changes: Subscription,
}

impl WebhooksPanel {
    /// Crea el panel y pide la lectura de `webhooks.toml`.
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe(&state, |_, _, cx| cx.notify());
        let mut panel = Self {
            state,
            bridge,
            launch_error: None,
            _changes: changes,
        };
        let result = panel.bridge.load_webhooks();
        panel.note(result);
        panel
    }

    /// Guarda el motivo si la orden no se pudo lanzar; si salió, borra el anterior.
    fn note(&mut self, result: io::Result<()>) {
        self.launch_error = result
            .err()
            .map(|error| t!("webhooks-launch-failed", error = error.to_string()));
    }

    fn open_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bridge = Rc::clone(&self.bridge);
        let form = cx.new(|cx| WebhookForm::new(bridge, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(t!("webhooks-form-title"))
                .width(px(560.0))
                .child(form.clone())
        });
    }

    /// Abre el formulario con lo que ya tiene el destino `row`. La dirección y el secreto guardados no se muestran: lo
    /// que se deje vacío se conserva.
    fn open_edit(&mut self, row: &WebhookRow, window: &mut Window, cx: &mut Context<Self>) {
        let bridge = Rc::clone(&self.bridge);
        let row = row.clone();
        let form = cx.new(|cx| WebhookForm::edit(bridge, &row, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(t!("webhooks-edit-title", name = row.name.as_str()))
                .width(px(560.0))
                .child(form.clone())
        });
    }

    fn confirm_remove(
        &mut self,
        id: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (view, id) = (view.clone(), id.clone());
            alert
                .title(t!("webhooks-remove-title", name = name.as_str()))
                .description(t!("webhooks-remove-description"))
                .confirm()
                .ok_text(t!("webhooks-remove"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("webhooks-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let result = this.bridge.remove_webhook(id.clone());
                        this.note(result);
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn row(&self, index: usize, row: &WebhookRow, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, danger, success) = (
            theme.muted_foreground,
            theme.border,
            theme.danger,
            theme.success,
        );
        let test = self.state.read(cx).webhooks.test(&row.id).map(test_line);
        let transport = if row.https {
            Tag::success().outline().child("https")
        } else if row.format == WebhookFormat::Discord {
            Tag::danger().outline().child("http")
        } else {
            Tag::warning().outline().child("http")
        };
        let status = if row.enabled {
            Tag::success().child(t!("webhooks-status-active"))
        } else {
            Tag::secondary().child(t!("webhooks-status-disabled"))
        };
        let signed = if row.signed {
            t!("webhooks-signed")
        } else {
            t!("webhooks-unsigned")
        };
        let mut origins = h_flex().gap_1().flex_wrap();
        for platform in &row.platforms {
            origins = origins.child(Tag::secondary().outline().child(platform_label(*platform)));
        }
        let mut events = h_flex().gap_1().flex_wrap();
        for kind in &row.events {
            events = events.child(Tag::secondary().child(event_label(*kind)));
        }
        let (id_toggle, id_test, id_remove) = (row.id.clone(), row.id.clone(), row.id.clone());
        let name_remove = row.name.clone();
        let row_edit = row.clone();
        let mut details = v_flex()
            .flex_1()
            .min_w(px(0.0))
            .gap_1p5()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .font_semibold()
                            .truncate()
                            .child(SharedString::from(row.name.clone())),
                    )
                    .child(Tag::secondary().child(format_label(row.format)))
                    .child(transport)
                    .child(status),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .truncate()
                    .child(SharedString::from(format!("{} · {signed}", row.host))),
            )
            .child(origins)
            .child(events);
        if let Some((line, outcome)) = test {
            let color = match outcome {
                Some(true) => success,
                Some(false) => danger,
                None => muted,
            };
            details = details.child(
                div()
                    .text_xs()
                    .text_color(color)
                    .child(SharedString::from(line)),
            );
        }
        h_flex()
            .gap_3()
            .items_start()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(Icon::new(CatalogIcon::Webhook).size_5().text_color(muted))
            .child(details)
            .child(
                v_flex()
                    .items_end()
                    .gap_2()
                    .child(
                        Switch::new(("webhook-enabled", index))
                            .checked(row.enabled)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                let result =
                                    this.bridge.set_webhook_enabled(id_toggle.clone(), *checked);
                                this.note(result);
                                cx.notify();
                            })),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(pressable(
                                ("press-webhook-test", index),
                                Button::new(("webhook-test", index))
                                    .small()
                                    .label(t!("webhooks-test"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let result = this.bridge.test_webhook(id_test.clone());
                                        this.note(result);
                                        cx.notify();
                                    })),
                            ))
                            .child(pressable(
                                ("press-webhook-edit", index),
                                Button::new(("webhook-edit", index))
                                    .small()
                                    .label(t!("webhooks-edit"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_edit(&row_edit, window, cx);
                                    })),
                            ))
                            .child(pressable(
                                ("press-webhook-remove", index),
                                Button::new(("webhook-remove", index))
                                    .small()
                                    .danger()
                                    .label(t!("webhooks-remove"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_remove(
                                            id_remove.clone(),
                                            name_remove.clone(),
                                            window,
                                            cx,
                                        );
                                    })),
                            )),
                    ),
            )
    }
}

impl Render for WebhooksPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, danger) = (theme.muted_foreground, theme.border, theme.danger);
        let webhooks = self.state.read(cx).webhooks.clone();
        let error = webhooks
            .error()
            .map(str::to_owned)
            .or_else(|| self.launch_error.clone());

        let toolbar = h_flex()
            .gap_2()
            .justify_end()
            .child(pressable(
                "press-webhooks-refresh",
                Button::new("webhooks-refresh")
                    .small()
                    .label(t!("webhooks-refresh"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.load_webhooks();
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-webhooks-add",
                Button::new("webhooks-add")
                    .small()
                    .primary()
                    .icon(IconName::Plus)
                    .label(t!("webhooks-add"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_form(window, cx))),
            ));

        let note = |text: String| {
            div()
                .p_3()
                .border_1()
                .border_color(border)
                .rounded_lg()
                .text_sm()
                .text_color(muted)
                .child(SharedString::from(text))
        };
        let mut list = v_flex().gap_2();
        match webhooks.state() {
            WebhooksState::Idle => list = list.child(note(t!("webhooks-loading"))),
            WebhooksState::Failed(reason) => {
                list = list.child(note(t!("webhooks-read-failed", reason = reason.as_str())));
            }
            WebhooksState::Loaded(rows) if rows.is_empty() => {
                list = list.child(note(t!("webhooks-empty")));
            }
            WebhooksState::Loaded(rows) => {
                for (index, row) in rows.iter().enumerate() {
                    list = list.child(self.row(index, row, cx));
                }
            }
        }

        let mut panel = v_flex().w_full().gap_3().child(toolbar);
        if let Some(error) = error {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(SharedString::from(error)),
            );
        }
        panel.child(list)
    }
}

/// Diálogo con el formulario de un destino nuevo.
struct WebhookForm {
    bridge: Rc<EngineBridge>,
    name: Entity<InputState>,
    url: Entity<InputState>,
    secret: Entity<InputState>,
    format: WebhookFormat,
    events: BTreeSet<WebhookEventType>,
    platforms: BTreeSet<WebhookPlatform>,
    /// Qué se está haciendo: crear un destino o cambiar uno que ya existe.
    mode: FormMode,
    /// Dejar de firmar (solo al editar un destino firmado).
    remove_secret: bool,
    /// Por qué no se pudo guardar lo escrito.
    error: Option<String>,
}

/// Para qué se abrió el formulario.
enum FormMode {
    /// Un destino nuevo.
    New,
    /// Los cambios del destino `id`, que `signed` dice si firma.
    Edit { id: String, signed: bool },
}

impl WebhookForm {
    fn new(bridge: Rc<EngineBridge>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("webhooks-form-name-hint")));
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("https://"));
        let secret =
            cx.new(|cx| InputState::new(window, cx).default_value(generate_webhook_secret()));
        Self {
            bridge,
            name,
            url,
            secret,
            format: WebhookFormat::Generic,
            events: BTreeSet::new(),
            platforms: PLATFORMS.into_iter().collect(),
            mode: FormMode::New,
            remove_secret: false,
            error: None,
        }
    }

    /// El formulario con lo que ya tiene `row`. Dirección y secreto empiezan vacíos y, vacíos, se conservan.
    fn edit(
        bridge: Rc<EngineBridge>,
        row: &WebhookRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = row.name.clone();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let keep_url = t!("webhooks-form-url-keep", host = row.host.as_str());
        let url = cx.new(|cx| InputState::new(window, cx).placeholder(keep_url));
        let keep_secret = if row.signed {
            t!("webhooks-form-secret-keep")
        } else {
            t!("webhooks-form-secret-none")
        };
        let secret = cx.new(|cx| InputState::new(window, cx).placeholder(keep_secret));
        Self {
            bridge,
            name,
            url,
            secret,
            format: row.format,
            events: row.events.iter().copied().collect(),
            platforms: row.platforms.iter().copied().collect(),
            mode: FormMode::Edit {
                id: row.id.clone(),
                signed: row.signed,
            },
            remove_secret: false,
            error: None,
        }
    }

    /// Los cambios que la persona hizo sobre un destino que ya existe.
    fn edit_values(&self, cx: &Context<Self>) -> EditWebhook {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let url = text(&self.url);
        let secret = text(&self.secret);
        EditWebhook {
            name: text(&self.name),
            url: (!url.is_empty()).then_some(url),
            format: self.format,
            events: self.events.clone(),
            platforms: self.platforms.clone(),
            secret: if self.remove_secret {
                SecretChange::Remove
            } else if secret.is_empty() {
                SecretChange::Keep
            } else {
                SecretChange::Set(secret)
            },
        }
    }

    /// Lo que la persona escribió y eligió.
    fn values(&self, cx: &Context<Self>) -> NewWebhook {
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        NewWebhook {
            name: text(&self.name),
            url: text(&self.url),
            format: self.format,
            events: self.events.clone(),
            platforms: self.platforms.clone(),
            secret: text(&self.secret),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Se comprueba aquí lo que se puede saber sin leer el archivo, para avisar sin cerrar el diálogo.
        let launched = match &self.mode {
            FormMode::New => {
                let new = self.values(cx);
                if let Err(error) = webhook_admin::build_endpoint(new.clone(), "nuevo".to_owned()) {
                    self.error = Some(error.to_string());
                    cx.notify();
                    return;
                }
                self.bridge.add_webhook(new)
            }
            FormMode::Edit { id, .. } => {
                let edit = self.edit_values(cx);
                if let Err(error) = webhook_admin::precheck_edit(&edit) {
                    self.error = Some(error.to_string());
                    cx.notify();
                    return;
                }
                self.bridge.edit_webhook(id.clone(), edit)
            }
        };
        match launched {
            Ok(()) => window.close_dialog(cx),
            Err(error) => {
                self.error = Some(t!("webhooks-launch-failed", error = error.to_string()));
                cx.notify();
            }
        }
    }
}

impl Render for WebhookForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (danger, muted) = (theme.danger, theme.muted_foreground);
        let label = |text: String| div().text_sm().font_semibold().child(text);

        let mut formats = h_flex().gap_1();
        for (index, format) in FORMATS.into_iter().enumerate() {
            formats = formats.child(pressable(
                ("press-webhook-format", index),
                Button::new(("webhook-format", index))
                    .small()
                    .label(format_label(format))
                    .selected(self.format == format)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.format = format;
                        cx.notify();
                    })),
            ));
        }
        let mut events = h_flex().gap_x_4().gap_y_1().flex_wrap();
        for (index, kind) in SUBSCRIBABLE_WEBHOOK_EVENTS.into_iter().enumerate() {
            events = events.child(
                Checkbox::new(("webhook-event", index))
                    .label(event_label(kind))
                    .checked(self.events.contains(&kind))
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        if *checked {
                            this.events.insert(kind);
                        } else {
                            this.events.remove(&kind);
                        }
                        cx.notify();
                    })),
            );
        }
        let mut platforms = h_flex().gap_x_4().gap_y_1().flex_wrap();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            platforms = platforms.child(
                Checkbox::new(("webhook-platform", index))
                    .label(platform_label(platform))
                    .checked(self.platforms.contains(&platform))
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        if *checked {
                            this.platforms.insert(platform);
                        } else {
                            this.platforms.remove(&platform);
                        }
                        cx.notify();
                    })),
            );
        }

        let mut form = v_flex()
            .gap_2()
            .child(label(t!("webhooks-form-name")))
            .child(Input::new(&self.name))
            .child(label(t!("webhooks-form-url")))
            .child(Input::new(&self.url))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(if matches!(self.mode, FormMode::New) {
                        t!("webhooks-form-url-hint")
                    } else {
                        t!("webhooks-form-url-edit-hint")
                    }),
            )
            .child(label(t!("webhooks-form-format")))
            .child(formats);
        if self.format == WebhookFormat::Generic {
            let secret = self.secret.clone();
            let (hint, signed) = match &self.mode {
                FormMode::New => (t!("webhooks-form-secret-hint"), false),
                FormMode::Edit { signed, .. } => (t!("webhooks-form-secret-edit-hint"), *signed),
            };
            let mut secret_row = h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&self.secret)))
                .child(pressable(
                    "press-webhook-secret-new",
                    Button::new("webhook-secret-new")
                        .label(t!("webhooks-form-secret-generate"))
                        .on_click(move |_, window, cx| {
                            secret.update(cx, |input, cx| {
                                input.set_value(generate_webhook_secret(), window, cx);
                            });
                        }),
                ));
            if signed {
                secret_row = secret_row.child(
                    Checkbox::new("webhook-secret-remove")
                        .label(t!("webhooks-form-secret-remove"))
                        .checked(self.remove_secret)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.remove_secret = *checked;
                            cx.notify();
                        })),
                );
            }
            form = form
                .child(label(t!("webhooks-form-secret")))
                .child(secret_row)
                .child(div().text_xs().text_color(muted).child(hint));
        }
        form = form
            .child(label(t!("webhooks-form-events")))
            .child(events)
            .child(label(t!("webhooks-form-platforms")))
            .child(platforms);
        if let Some(error) = &self.error {
            form = form.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(SharedString::from(error.clone())),
            );
        }
        form.child(
            h_flex()
                .justify_end()
                .gap_2()
                .child(pressable(
                    "press-webhook-cancel",
                    Button::new("webhook-cancel")
                        .label(t!("webhooks-cancel"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ))
                .child(pressable(
                    "press-webhook-save",
                    Button::new("webhook-save")
                        .primary()
                        .label(t!("webhooks-save"))
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                )),
        )
    }
}
