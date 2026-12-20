//! Importación de MiniKick (diseño 030, D1 a D4): Ajustes tiene un botón que elige el respaldo y, una vez leído, se abre un
//! diálogo con lo que entra y lo que no (una casilla por categoría) y, al confirmar, se aplica con copia de `settings.toml`.
//! Leer, contar y escribir se hace en segundo plano con [`ImportAccess`]; lo que se puede decidir sin dibujar está en
//! [`crate::import_edit`].

use crate::{
    bridge::{EngineBridge, ImportAccess},
    i18n::t,
    import_edit::{CATEGORIES, can_apply, set_included, tally_of},
    models::UiState,
    press::pressable,
    toasts::Toast,
    views::push_toast,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, StyledExt as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex, v_flex,
};
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, PathPromptOptions, Render, SharedString,
    Styled, Window, div, prelude::*, px,
};
use std::{path::PathBuf, rc::Rc, sync::Arc};
use syon_app::{
    ImportCategory, ImportIssue, ImportIssueKind, ImportOptions, ImportOutcome, ImportPlan,
    LeftOut, LeftOutKind,
};

/// Líneas de «Del respaldo no entran» que se muestran antes del «y N más».
const ISSUES_SHOWN: usize = 6;

/// Ancho del diálogo.
const DIALOG_WIDTH: f32 = 640.0;

/// Alto máximo del cuerpo del diálogo; si el contenido lo pasa, el cuerpo se desplaza y el pie se queda a la vista.
const BODY_MAX_HEIGHT: f32 = 420.0;

/// Las secciones informativas que se pliegan.
#[derive(Clone, Copy)]
enum Section {
    /// «Del respaldo no entran».
    Issues = 0,
    /// «No se importa».
    LeftOut = 1,
    /// «Avisos».
    Notes = 2,
}

/// Qué secciones están abiertas al abrir el diálogo: solo los avisos.
const OPEN_AT_START: [bool; 3] = [false, false, true];

fn category_label(category: ImportCategory) -> String {
    match category {
        ImportCategory::Rewards => t!("import-category-rewards"),
        ImportCategory::Commands => t!("import-category-commands"),
        ImportCategory::Builtins => t!("import-category-builtins"),
        ImportCategory::Timers => t!("import-category-timers"),
    }
}

fn issue_line(issue: &ImportIssue) -> String {
    let reason = match &issue.kind {
        ImportIssueKind::NoEquivalent => t!("import-issue-no-equivalent"),
        ImportIssueKind::InvalidPattern(detail) => {
            t!("import-issue-invalid-pattern", detail = detail.as_str())
        }
        ImportIssueKind::Invalid(detail) => detail.clone(),
        ImportIssueKind::Repeated => t!("import-issue-repeated"),
    };
    t!(
        "import-issue-line",
        category = category_label(issue.category),
        item = issue.item.as_str(),
        reason = reason
    )
}

fn left_out_line(left: LeftOut) -> String {
    let count = left.count;
    match left.kind {
        LeftOutKind::Settings => t!("import-left-settings", count = count),
        LeftOutKind::Widgets => t!("import-left-widgets", count = count),
        LeftOutKind::Playlists => t!("import-left-playlists", count = count),
        LeftOutKind::Alerts => t!("import-left-alerts", count = count),
        LeftOutKind::SpamFilters => t!("import-left-spam-filters", count = count),
        LeftOutKind::Schedules => t!("import-left-schedules", count = count),
        LeftOutKind::Webhooks => t!("import-left-webhooks", count = count),
    }
}

/// Lo que muestra el diálogo ahora.
enum Stage {
    /// Sin respaldo elegido.
    Idle,
    /// Leyendo el respaldo y contando lo que entraría; el diálogo aún no está abierto.
    Reading,
    /// Vista previa, con las casillas.
    Preview(Box<Preview>),
    /// Importación aplicada.
    Done(Box<Done>),
}

struct Preview {
    file: String,
    plan: Arc<ImportPlan>,
    options: ImportOptions,
    outcome: ImportOutcome,
}

struct Done {
    outcome: ImportOutcome,
    backup: Option<PathBuf>,
    /// Por qué no se pudieron aplicar los cambios al momento, si no se pudo.
    reload_error: Option<String>,
}

/// Contenido del diálogo «Importar de MiniKick»; Ajustes lo abre con [`ImportPanel::pick`].
pub(crate) struct ImportPanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    stage: Stage,
    /// Hay un trabajo en segundo plano (contar con otras casillas o aplicar).
    busy: bool,
    /// Qué secciones plegables están abiertas, en el orden de [`Section`].
    open: [bool; 3],
}

impl ImportPanel {
    pub(crate) fn new(state: Entity<UiState>, bridge: Rc<EngineBridge>) -> Self {
        Self {
            state,
            bridge,
            stage: Stage::Idle,
            busy: false,
            open: OPEN_AT_START,
        }
    }

    /// Deja un fallo como aviso arriba a la derecha.
    fn fail(&self, error: String, cx: &mut Context<Self>) {
        push_toast(&self.state, Toast::ImportFailed { error }, cx);
    }

    /// Abre el selector de archivos y, si la persona elige uno, lo lee y abre el diálogo.
    pub(crate) fn pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.stage, Stage::Reading) || self.busy {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| this.read(path, window, cx));
        })
        .detach();
    }

    /// Lee el respaldo y cuenta lo que entraría con todas las categorías marcadas. Si se puede leer, abre el diálogo; si no,
    /// avisa del fallo y no abre nada.
    fn read(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Reading;
        cx.notify();
        let access = self.bridge.import_access();
        let options = ImportOptions::default();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let plan = ImportAccess::read_blocking(&path)?;
                    let outcome = access.preview_blocking(&plan, options)?;
                    let file = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    Ok::<_, String>((file, plan, outcome))
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok((file, plan, outcome)) => {
                        this.stage = Stage::Preview(Box::new(Preview {
                            file,
                            plan: Arc::new(plan),
                            options,
                            outcome,
                        }));
                        this.open = OPEN_AT_START;
                        this.open_dialog(window, cx);
                    }
                    Err(error) => {
                        this.stage = Stage::Idle;
                        this.fail(error, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Abre el diálogo con esta vista como contenido.
    fn open_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let content = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(SharedString::from(t!("import-dialog-title")))
                .width(px(DIALOG_WIDTH))
                .child(content.clone())
        });
    }

    /// Cambia las opciones y vuelve a contar lo que entraría.
    fn change_options(&mut self, change: impl FnOnce(&mut ImportOptions), cx: &mut Context<Self>) {
        let Stage::Preview(preview) = &mut self.stage else {
            return;
        };
        change(&mut preview.options);
        let (plan, options) = (Arc::clone(&preview.plan), preview.options);
        let access = self.bridge.import_access();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { access.preview_blocking(&plan, options) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match (result, &mut this.stage) {
                    (Ok(outcome), Stage::Preview(preview)) => preview.outcome = outcome,
                    (Err(error), _) => this.fail(error, cx),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Aplica la importación y pide al engine que recargue los ajustes.
    fn apply(&mut self, cx: &mut Context<Self>) {
        let Stage::Preview(preview) = &self.stage else {
            return;
        };
        if self.busy || !can_apply(&preview.outcome) {
            return;
        }
        let (plan, options) = (Arc::clone(&preview.plan), preview.options);
        let access = self.bridge.import_access();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { access.apply_blocking(&plan, options) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(report) => {
                        let reload_error = this.bridge.reload_settings().err().map(|error| {
                            t!("import-done-reload-failed", error = error.to_string())
                        });
                        this.stage = Stage::Done(Box::new(Done {
                            outcome: report.outcome,
                            backup: report.backup,
                            reload_error,
                        }));
                    }
                    Err(error) => this.fail(error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Cierra el diálogo y deja la vista lista para otro respaldo.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage = Stage::Idle;
        cx.notify();
        window.close_dialog(cx);
    }

    /// Una sección que se despliega al pulsar su título; el título lleva cuántas líneas trae.
    fn section(
        &self,
        section: Section,
        title: String,
        lines: Div,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let index = section as usize;
        let open = self.open[index];
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .id(("import-section", index))
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open[index] = !this.open[index];
                        cx.notify();
                    }))
                    .child(
                        Icon::new(if open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .size_3()
                        .text_color(muted),
                    )
                    .child(div().font_semibold().child(SharedString::from(title))),
            )
            .when(open, |this| this.child(lines))
    }

    fn preview_body(&self, preview: &Preview, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let plan = &preview.plan;
        let source = match &plan.source_version {
            Some(version) => t!("import-source", version = version.as_str()),
            None => t!("import-source-unknown"),
        };
        let mut body = v_flex()
            .gap_2()
            .child(div().font_semibold().child(SharedString::from(source)))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(t!(
                        "import-file",
                        name = preview.file.as_str()
                    ))),
            );
        for (index, category) in CATEGORIES.into_iter().enumerate() {
            let tally = tally_of(&preview.outcome, category);
            body = body.child(
                v_flex()
                    .gap_0p5()
                    .child(
                        Checkbox::new(("import-category", index))
                            .label(category_label(category))
                            .checked(preview.options.includes(category))
                            .disabled(self.busy)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                let checked = *checked;
                                this.change_options(
                                    move |options| set_included(options, category, checked),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .pl_6()
                            .text_sm()
                            .text_color(muted)
                            .child(SharedString::from(t!(
                                "import-tally",
                                added = tally.added,
                                replaced = tally.replaced,
                                skipped = tally.skipped,
                                total = plan.count(category)
                            ))),
                    ),
            );
        }
        body = body
            .child(
                Checkbox::new("import-replace")
                    .label(t!("import-replace"))
                    .checked(preview.options.replace)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.change_options(move |options| options.replace = checked, cx);
                    })),
            )
            .child(
                div()
                    .pl_6()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("import-replace-hint")),
            );

        let missing = plan.missing_media().len();
        if missing > 0 {
            body = body.child(div().text_sm().child(SharedString::from(t!(
                "import-missing-media",
                missing = missing,
                total = plan.rewards.len()
            ))));
        }
        if !plan.issues.is_empty() {
            let mut list = v_flex().gap_0p5().pl_4();
            for issue in plan.issues.iter().take(ISSUES_SHOWN) {
                list = list.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(issue_line(issue))),
                );
            }
            if plan.issues.len() > ISSUES_SHOWN {
                list = list.child(div().text_sm().text_color(muted).child(t!(
                    "import-issues-more",
                    count = plan.issues.len() - ISSUES_SHOWN
                )));
            }
            let title = format!("{} ({})", t!("import-issues-title"), plan.issues.len());
            body = body.child(self.section(Section::Issues, title, list, cx));
        }
        if !plan.left_out.is_empty() {
            let mut list = v_flex().gap_0p5().pl_4();
            for left in &plan.left_out {
                list = list.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(left_out_line(*left))),
                );
            }
            let title = format!("{} ({})", t!("import-left-out-title"), plan.left_out.len());
            body = body.child(self.section(Section::LeftOut, title, list, cx));
        }
        let notes: Vec<&String> = plan.warnings.iter().chain(&preview.outcome.notes).collect();
        if !notes.is_empty() {
            let title = format!("{} ({})", t!("import-notes-title"), notes.len());
            let mut list = v_flex().gap_0p5().pl_4();
            for note in notes {
                list = list.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(note.clone())),
                );
            }
            body = body.child(self.section(Section::Notes, title, list, cx));
        }
        if !can_apply(&preview.outcome) {
            body = body.child(div().text_sm().child(t!("import-nothing")));
        }
        body
    }

    /// El pie de la vista previa, siempre a la vista: cancelar e importar.
    fn preview_footer(&self, preview: &Preview, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        h_flex()
            .gap_2()
            .pt_3()
            .justify_end()
            .border_t_1()
            .border_color(border)
            .child(pressable(
                "press-import-cancel",
                Button::new("import-cancel")
                    .label(t!("import-cancel"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            ))
            .child(pressable(
                "press-import-apply",
                Button::new("import-apply")
                    .primary()
                    .label(t!("import-apply"))
                    .disabled(self.busy || !can_apply(&preview.outcome))
                    .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
            ))
    }

    fn done_body(&self, done: &Done, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let mut body = v_flex()
            .gap_1p5()
            .child(div().font_semibold().child(t!("import-done-title")));
        for category in CATEGORIES {
            let tally = tally_of(&done.outcome, category);
            body = body.child(div().text_sm().child(SharedString::from(format!(
                "{}: {}",
                category_label(category),
                t!(
                    "import-tally-done",
                    added = tally.added,
                    replaced = tally.replaced,
                    skipped = tally.skipped
                )
            ))));
        }
        if let Some(backup) = &done.backup {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(t!(
                        "import-done-backup",
                        path = backup.display().to_string()
                    ))),
            );
        }
        for note in &done.outcome.notes {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(note.clone())),
            );
        }
        if let Some(error) = &done.reload_error {
            let danger = cx.theme().danger;
            body = body.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(SharedString::from(error.clone())),
            );
        }
        body
    }

    /// El pie del resultado: cerrar.
    fn done_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        h_flex()
            .pt_3()
            .justify_end()
            .border_t_1()
            .border_color(border)
            .child(pressable(
                "press-import-close",
                Button::new("import-close")
                    .primary()
                    .label(t!("import-close"))
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            ))
    }
}

impl Render for ImportPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (body, footer) = match &self.stage {
            Stage::Idle => (div().into_any_element(), None),
            Stage::Reading => (
                div()
                    .text_sm()
                    .child(t!("import-reading"))
                    .into_any_element(),
                None,
            ),
            Stage::Preview(preview) => (
                self.preview_body(preview, cx).into_any_element(),
                Some(self.preview_footer(preview, cx).into_any_element()),
            ),
            Stage::Done(done) => (
                self.done_body(done, cx).into_any_element(),
                Some(self.done_footer(cx).into_any_element()),
            ),
        };
        v_flex()
            .gap_3()
            .w_full()
            .child(
                div()
                    .id("import-body")
                    .w_full()
                    .max_h(px(BODY_MAX_HEIGHT))
                    .overflow_y_scroll()
                    .child(body),
            )
            .when(self.busy, |this| {
                this.child(div().text_sm().child(t!("import-working")))
            })
            .when_some(footer, |this, footer| this.child(footer))
    }
}
