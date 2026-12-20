//! Pantalla de Reportes (diseño 019): un formulario para contar qué pasó, con la ejecución actual del registro y hasta
//! tres capturas. «Enviar» arma el reporte y enseña lo que saldrá antes de confirmar; «Guardar .zip» lo deja en disco
//! sin enviar nada. Armar, guardar y enviar los hace el engine (`syon_engine::Reports`) en segundo plano.

use crate::{
    i18n::t, models::UiState, press::pressable, toasts::Toast, views::push_toast,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, PathPromptOptions, Render, Styled, Subscription,
    Window, div, prelude::*, px,
};
use std::{path::PathBuf, sync::Arc};
use syon_app::{MAX_REPORT_DESCRIPTION_CHARS, MAX_REPORT_IMAGES, Report, ReportError, ReportKind};
use syon_engine::{ReportDraft, Reports};

/// Nombre con el que se propone guardar el `.zip`.
const SUGGESTED_NAME: &str = "syon-reporte.zip";

/// En qué paso está el reporte.
enum Phase {
    /// Rellenando el formulario.
    Editing,
    /// Armando, guardando o enviando: los botones no responden.
    Working(Work),
    /// El reporte armado, esperando a que la persona confirme el envío.
    Review(Arc<Report>),
    /// Enviado.
    Sent,
}

/// Lo que se está haciendo en segundo plano.
#[derive(Clone, Copy)]
enum Work {
    Building,
    Saving,
    Sending,
}

/// Resultado de la última acción, que se muestra bajo el formulario.
enum Notice {
    /// Se guardó el `.zip` con este nombre.
    Saved(String),
    /// No se pudo; el texto es el error.
    Failed(String),
}

pub(crate) struct ReportsView {
    reports: Reports,
    /// El modelo de la interfaz, para dejar avisos arriba a la derecha.
    state: Entity<UiState>,
    kind: ReportKind,
    description: Entity<TextareaState>,
    contact: Entity<InputState>,
    include_log: bool,
    images: Vec<PathBuf>,
    phase: Phase,
    notice: Option<Notice>,
    /// Vuelve a dibujar el contador de caracteres al escribir.
    _typed: Subscription,
}

impl ReportsView {
    pub(crate) fn new(
        reports: Reports,
        state: Entity<UiState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (description, contact, typed) = Self::fields(window, cx);
        Self {
            reports,
            state,
            kind: ReportKind::Bug,
            description,
            contact,
            include_log: true,
            images: Vec::new(),
            phase: Phase::Editing,
            notice: None,
            _typed: typed,
        }
    }

    /// Los campos de texto del formulario, nuevos y vacíos, y la suscripción que repinta el contador.
    fn fields(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<TextareaState>, Entity<InputState>, Subscription) {
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(6)
                .placeholder(t!("reports-description-placeholder"))
        });
        let contact =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("reports-contact-placeholder")));
        let typed = cx.subscribe(&description, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        (description, contact, typed)
    }

    /// Pone una línea del registro en la descripción, a continuación de lo que ya hubiera escrito, para reportarla.
    /// Si el reporte estaba enviado empieza otro; si estaba en revisión vuelve a la edición; si se está armando,
    /// guardando o enviando, no toca nada.
    pub(crate) fn add_log_line(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Working(_) => return,
            Phase::Sent => self.start_over(window, cx),
            Phase::Review(_) => self.phase = Phase::Editing,
            Phase::Editing => {}
        }
        let current = self.description.read(cx).value().to_string();
        let text = with_log_line(
            &current,
            &t!("reports-log-line-intro"),
            line,
            MAX_REPORT_DESCRIPTION_CHARS,
        );
        self.description
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    /// Empieza otro reporte con el formulario vacío.
    fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (description, contact, typed) = Self::fields(window, cx);
        self.description = description;
        self.contact = contact;
        self._typed = typed;
        self.kind = ReportKind::Bug;
        self.include_log = true;
        self.images.clear();
        self.phase = Phase::Editing;
        self.notice = None;
        cx.notify();
    }

    fn draft(&self, cx: &Context<Self>) -> ReportDraft {
        ReportDraft {
            kind: self.kind,
            description: self.description.read(cx).value().to_string(),
            contact: self.contact.read(cx).value().to_string(),
            include_log: self.include_log,
            images: self.images.clone(),
        }
    }

    /// El borrador, o `None` (con el aviso puesto) si falta contar qué pasó: así no se pide dónde guardar ni se arma
    /// nada para nada.
    fn ready_draft(&mut self, cx: &mut Context<Self>) -> Option<ReportDraft> {
        let draft = self.draft(cx);
        if draft.description.trim().is_empty() {
            self.notice = Some(Notice::Failed(ReportError::EmptyDescription.to_string()));
            cx.notify();
            return None;
        }
        Some(draft)
    }

    /// Abre el selector de archivos y añade las imágenes elegidas, sin pasar de [`MAX_REPORT_IMAGES`].
    fn pick_images(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for path in paths {
                    if this.images.len() < MAX_REPORT_IMAGES && !this.images.contains(&path) {
                        this.images.push(path);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Arma el reporte en segundo plano y pasa a revisarlo.
    fn review(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.ready_draft(cx) else {
            return;
        };
        let reports = self.reports.clone();
        self.phase = Phase::Working(Work::Building);
        self.notice = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let built = cx
                .background_executor()
                .spawn(async move { reports.build_blocking(&draft) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match built {
                    Ok(report) => this.phase = Phase::Review(Arc::new(report)),
                    Err(error) => {
                        let error = error.to_string();
                        this.phase = Phase::Editing;
                        push_toast(
                            &this.state,
                            Toast::ReportFailed {
                                error: error.clone(),
                            },
                            cx,
                        );
                        this.notice = Some(Notice::Failed(error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Manda el reporte que se revisó.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Phase::Review(report) = &self.phase else {
            return;
        };
        let report = Arc::clone(report);
        let reports = self.reports.clone();
        self.phase = Phase::Working(Work::Sending);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { reports.send_blocking(&report) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.phase = Phase::Sent;
                        push_toast(&this.state, Toast::ReportSent, cx);
                    }
                    Err(error) => {
                        let error = error.to_string();
                        this.phase = Phase::Editing;
                        push_toast(
                            &this.state,
                            Toast::ReportFailed {
                                error: error.clone(),
                            },
                            cx,
                        );
                        this.notice = Some(Notice::Failed(error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Pide dónde guardar y, si la persona elige, arma el reporte y escribe el `.zip`. No envía nada.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.ready_draft(cx) else {
            return;
        };
        let picked = cx.prompt_for_new_path(self.reports.save_dir(), Some(SUGGESTED_NAME));
        let reports = self.reports.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.phase = Phase::Working(Work::Saving);
                this.notice = None;
                cx.notify();
            });
            let result = cx
                .background_executor()
                .spawn(async move {
                    let report = reports.build_blocking(&draft)?;
                    reports.save_zip_blocking(&report, &path)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.phase = Phase::Editing;
                this.notice = Some(match result {
                    Ok(()) => {
                        push_toast(
                            &this.state,
                            Toast::ReportSaved { name: name.clone() },
                            cx,
                        );
                        Notice::Saved(name)
                    }
                    Err(error) => {
                        let error = error.to_string();
                        push_toast(
                            &this.state,
                            Toast::ReportFailed {
                                error: error.clone(),
                            },
                            cx,
                        );
                        Notice::Failed(error)
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Los tres botones de tipo.
    fn kinds(&self, busy: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = h_flex().gap_1();
        for (index, kind) in ReportKind::ALL.into_iter().enumerate() {
            row = row.child(pressable(
                ("press-report-kind", index),
                Button::new(("report-kind", index))
                    .small()
                    .label(kind_label(kind))
                    .selected(self.kind == kind)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.kind = kind;
                        cx.notify();
                    })),
            ));
        }
        row
    }

    /// Las capturas elegidas, con un botón para quitar cada una, y el botón de añadir.
    fn attachments(&self, busy: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let mut list = v_flex().gap_1();
        for (index, path) in self.images.iter().enumerate() {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            list = list.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::FileText).size_4().text_color(muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_sm()
                            .child(name),
                    )
                    .child(
                        Button::new(("report-image-remove", index))
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::CircleX))
                            .tooltip(t!("reports-remove-image"))
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index < this.images.len() {
                                    this.images.remove(index);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        v_flex()
            .gap_2()
            .child(label(t!(
                "reports-images",
                count = self.images.len(),
                max = MAX_REPORT_IMAGES
            )))
            .child(list)
            .child(
                h_flex().child(pressable(
                    "press-report-add-image",
                    Button::new("report-add-image")
                        .outline()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .label(t!("reports-add-image"))
                        .disabled(busy || self.images.len() >= MAX_REPORT_IMAGES)
                        .on_click(cx.listener(|this, _, _, cx| this.pick_images(cx))),
                )),
            )
    }

    /// Lo que se enviará, para que la persona lo vea antes de confirmar.
    fn review_panel(&self, report: &Report, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
        let row = |name: String, value: String| {
            h_flex()
                .justify_between()
                .gap_3()
                .child(div().text_sm().text_color(muted).child(name))
                .child(div().text_sm().child(value))
        };
        let mut panel = v_flex()
            .gap_1()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_md()
            .child(label(t!("reports-review-title")))
            .child(row(t!("reports-review-kind"), kind_label(report.kind)))
            .child(row(t!("reports-review-version"), report.version.clone()))
            .child(row(t!("reports-review-system"), report.system.clone()));
        if let Some(contact) = &report.contact {
            panel = panel.child(row(t!("reports-review-contact"), contact.clone()));
        }
        let log = report
            .log
            .as_ref()
            .map_or_else(|| t!("reports-none"), |log| size(log.len()));
        panel = panel.child(row(t!("reports-review-log"), log));
        let images = if report.images.is_empty() {
            t!("reports-none")
        } else {
            let total = report.images.iter().map(|image| image.bytes.len()).sum();
            format!(
                "{} · {}",
                t!("reports-images-count", count = report.images.len()),
                size(total)
            )
        };
        panel
            .child(row(t!("reports-review-images"), images))
            .child(row(t!("reports-review-total"), size(report.size())))
            .child(
                div()
                    .pt_1()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("reports-privacy")),
            )
    }
}

impl Render for ReportsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (danger, success, muted) = {
            let theme = cx.theme();
            (theme.danger, theme.success, theme.muted_foreground)
        };
        let busy = matches!(self.phase, Phase::Working(_));
        let count = self.description.read(cx).value().chars().count();
        let counter_color = if count > MAX_REPORT_DESCRIPTION_CHARS {
            danger
        } else {
            muted
        };
        let can_send = self.reports.can_send();
        let status = match &self.phase {
            Phase::Working(Work::Building) => Some(t!("reports-working-building")),
            Phase::Working(Work::Saving) => Some(t!("reports-working-saving")),
            Phase::Working(Work::Sending) => Some(t!("reports-working-sending")),
            _ => None,
        };
        let mut page = v_flex()
            .id("reports-view")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .child(div().text_sm().text_color(muted).child(t!("reports-intro")));
        if matches!(self.phase, Phase::Sent) {
            return page
                .child(div().text_color(success).child(t!("reports-sent")))
                .child(
                    h_flex().child(pressable(
                        "press-report-again",
                        Button::new("report-again")
                            .outline()
                            .small()
                            .label(t!("reports-again"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.start_over(window, cx)),
                            ),
                    )),
                );
        }
        page = page
            .child(
                v_flex()
                    .gap_1()
                    .child(label(t!("reports-kind")))
                    .child(self.kinds(busy, cx)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(label(t!("reports-description")))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(counter_color)
                                    .child(format!("{count}/{MAX_REPORT_DESCRIPTION_CHARS}")),
                            ),
                    )
                    .child(Textarea::new(&self.description)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(t!("reports-contact")))
                    .child(Input::new(&self.contact).small()),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        Switch::new("report-include-log")
                            .label(t!("reports-attach-log"))
                            .checked(self.include_log)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.include_log = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("reports-privacy")),
                    ),
            )
            .child(self.attachments(busy, cx));
        if let Phase::Review(report) = &self.phase {
            let report = Arc::clone(report);
            page = page.child(self.review_panel(&report, cx)).child(
                h_flex()
                    .gap_2()
                    .child(pressable(
                        "press-report-confirm",
                        Button::new("report-confirm")
                            .primary()
                            .small()
                            .icon(Icon::new(IconName::ArrowRight))
                            .label(t!("reports-confirm"))
                            .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
                    ))
                    .child(pressable(
                        "press-report-back",
                        Button::new("report-back")
                            .outline()
                            .small()
                            .icon(Icon::new(IconName::ArrowLeft))
                            .label(t!("reports-back"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.phase = Phase::Editing;
                                cx.notify();
                            })),
                    )),
            );
        } else {
            page = page.child(
                h_flex()
                    .gap_2()
                    .child(pressable(
                        "press-report-send",
                        Button::new("report-send")
                            .primary()
                            .small()
                            .icon(Icon::new(IconName::ArrowRight))
                            .label(t!("reports-send"))
                            .disabled(busy || !can_send)
                            .on_click(cx.listener(|this, _, _, cx| this.review(cx))),
                    ))
                    .child(pressable(
                        "press-report-save",
                        Button::new("report-save")
                            .outline()
                            .small()
                            .icon(Icon::new(IconName::Download))
                            .label(t!("reports-save"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    )),
            );
            if !can_send {
                page = page.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(t!("reports-send-unavailable")),
                );
            }
        }
        page.children(status.map(|text| div().text_sm().text_color(muted).child(text)))
            .children(self.notice.as_ref().map(|notice| {
                match notice {
                    Notice::Saved(name) => div()
                        .text_sm()
                        .text_color(success)
                        .child(t!("reports-saved", name = name.as_str())),
                    Notice::Failed(error) => div()
                        .text_sm()
                        .text_color(danger)
                        .child(t!("reports-failed", error = error.as_str())),
                }
            }))
    }
}

/// La descripción con la línea del registro añadida tras una frase que la presenta, recortada a `max` caracteres.
fn with_log_line(current: &str, intro: &str, line: &str, max: usize) -> String {
    let block = format!("{intro}\n{line}");
    let text = if current.trim().is_empty() {
        block
    } else {
        format!("{}\n\n{block}", current.trim_end())
    };
    text.chars().take(max).collect()
}

/// Título de un campo.
fn label(text: String) -> impl IntoElement {
    div().text_sm().font_semibold().child(text)
}

/// Nombre del tipo en la interfaz.
fn kind_label(kind: ReportKind) -> String {
    match kind {
        ReportKind::Bug => t!("reports-kind-bug"),
        ReportKind::Suggestion => t!("reports-kind-suggestion"),
        ReportKind::Other => t!("reports-kind-other"),
    }
}

/// Un tamaño en KB, redondeado hacia arriba para que nunca salga «0 KB» de algo que existe.
fn size(bytes: usize) -> String {
    t!("reports-size", kb = bytes.div_ceil(1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_tamano_pequeno_no_sale_como_cero() {
        assert_eq!(size(1), "1 KB");
        assert_eq!(size(1024), "1 KB");
        assert_eq!(size(1025), "2 KB");
    }

    #[test]
    fn la_linea_del_registro_se_presenta_sola_en_una_descripcion_vacia() {
        assert_eq!(
            with_log_line("", "Línea:", "WARN algo", 100),
            "Línea:\nWARN algo"
        );
        assert_eq!(
            with_log_line("  \n ", "Línea:", "WARN algo", 100),
            "Línea:\nWARN algo"
        );
    }

    #[test]
    fn la_linea_del_registro_va_despues_de_lo_ya_escrito() {
        assert_eq!(
            with_log_line("Se cerró solo.\n", "Línea:", "ERROR x", 100),
            "Se cerró solo.\n\nLínea:\nERROR x"
        );
    }

    #[test]
    fn la_descripcion_no_pasa_del_maximo_ni_parte_un_caracter() {
        let text = with_log_line("", "ñ:", "ááááá", 5);
        assert_eq!(text, "ñ:\náá");
        assert_eq!(text.chars().count(), 5);
    }

    #[test]
    fn cada_tipo_tiene_su_texto() {
        let labels: Vec<_> = ReportKind::ALL.into_iter().map(kind_label).collect();
        assert_eq!(labels, ["Error", "Sugerencia", "Otro"]);
    }
}
