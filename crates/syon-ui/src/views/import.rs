//! Sección «Importar de MiniKick» de Ajustes (diseño 030, D1 a D4): se elige el respaldo, se ve qué entra y qué no con una
//! casilla por categoría y, al confirmar, se aplica con copia de `settings.toml`. Leer, contar y escribir se hace en segundo
//! plano con [`ImportAccess`]; lo que se puede decidir sin dibujar está en [`crate::import_edit`].

use crate::{
    bridge::{EngineBridge, ImportAccess},
    i18n::t,
    import_edit::{CATEGORIES, can_apply, set_included, tally_of},
    press::pressable,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex, v_flex,
};
use gpui_kit::{
    Context, IntoElement, ParentElement, PathPromptOptions, Render, SharedString, Styled, Window,
    div, prelude::*,
};
use std::{path::PathBuf, rc::Rc, sync::Arc};
use syon_app::{
    ImportCategory, ImportIssue, ImportIssueKind, ImportOptions, ImportOutcome, ImportPlan,
    LeftOut, LeftOutKind,
};

/// Líneas de «Del respaldo no entran» que se muestran antes del «y N más».
const ISSUES_SHOWN: usize = 6;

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

/// Lo que se ve ahora en la sección.
enum Stage {
    /// Sin respaldo elegido.
    Idle,
    /// Leyendo el respaldo y contando lo que entraría.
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
}

/// Sección «Importar de MiniKick».
pub(crate) struct ImportPanel {
    bridge: Rc<EngineBridge>,
    stage: Stage,
    /// Hay un trabajo en segundo plano (contar con otras casillas o aplicar).
    busy: bool,
    /// Por qué falló lo último que se intentó.
    notice: Option<String>,
}

impl ImportPanel {
    pub(crate) fn new(bridge: Rc<EngineBridge>) -> Self {
        Self {
            bridge,
            stage: Stage::Idle,
            busy: false,
            notice: None,
        }
    }

    /// Abre el selector de archivos y, si la persona elige uno, lo lee.
    fn pick(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.read(path, cx));
        })
        .detach();
    }

    /// Lee el respaldo y cuenta lo que entraría con todas las categorías marcadas.
    fn read(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.stage = Stage::Reading;
        self.notice = None;
        cx.notify();
        let access = self.bridge.import_access();
        let options = ImportOptions::default();
        cx.spawn(async move |this, cx| {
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
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((file, plan, outcome)) => {
                        this.stage = Stage::Preview(Box::new(Preview {
                            file,
                            plan: Arc::new(plan),
                            options,
                            outcome,
                        }));
                    }
                    Err(error) => {
                        this.stage = Stage::Idle;
                        this.notice = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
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
        self.notice = None;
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
                    (Err(error), _) => this.notice = Some(error),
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
        self.notice = None;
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
                        this.notice = this.bridge.reload_settings().err().map(|error| {
                            t!("import-done-reload-failed", error = error.to_string())
                        });
                        this.stage = Stage::Done(Box::new(Done {
                            outcome: report.outcome,
                            backup: report.backup,
                        }));
                    }
                    Err(error) => this.notice = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::Idle;
        self.notice = None;
        cx.notify();
    }

    fn choose_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        pressable(
            "press-import-choose",
            Button::new("import-choose")
                .primary()
                .label(t!("import-choose"))
                .on_click(cx.listener(|this, _, _, cx| this.pick(cx))),
        )
    }

    fn preview_body(&self, preview: &Preview, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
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
            let mut list = v_flex()
                .gap_0p5()
                .child(div().font_semibold().child(t!("import-issues-title")));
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
            body = body.child(list);
        }
        if !plan.left_out.is_empty() {
            let mut list = v_flex()
                .gap_0p5()
                .child(div().font_semibold().child(t!("import-left-out-title")));
            for left in &plan.left_out {
                list = list.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(left_out_line(*left))),
                );
            }
            body = body.child(list);
        }
        let notes: Vec<&String> = plan.warnings.iter().chain(&preview.outcome.notes).collect();
        if !notes.is_empty() {
            let mut list = v_flex()
                .gap_0p5()
                .child(div().font_semibold().child(t!("import-notes-title")));
            for note in notes {
                list = list.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(note.clone())),
                );
            }
            body = body.child(list);
        }
        if !can_apply(&preview.outcome) {
            body = body.child(div().text_sm().child(t!("import-nothing")));
        }
        body.child(
            h_flex()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(border)
                .child(pressable(
                    "press-import-apply",
                    Button::new("import-apply")
                        .primary()
                        .label(t!("import-apply"))
                        .disabled(self.busy || !can_apply(&preview.outcome))
                        .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
                ))
                .child(pressable(
                    "press-import-cancel",
                    Button::new("import-cancel")
                        .label(t!("import-cancel"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|this, _, _, cx| this.reset(cx))),
                )),
        )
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
        body.child(pressable(
            "press-import-another",
            Button::new("import-another")
                .small()
                .label(t!("import-another"))
                .on_click(cx.listener(|this, _, _, cx| this.reset(cx))),
        ))
    }
}

impl Render for ImportPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let danger = cx.theme().danger;
        let content = match &self.stage {
            Stage::Idle => v_flex()
                .items_start()
                .child(self.choose_button(cx))
                .into_any_element(),
            Stage::Reading => div()
                .text_sm()
                .child(t!("import-reading"))
                .into_any_element(),
            Stage::Preview(preview) => self.preview_body(preview, cx).into_any_element(),
            Stage::Done(done) => self.done_body(done, cx).into_any_element(),
        };
        v_flex()
            .gap_2()
            .w_full()
            .child(content)
            .when(self.busy, |this| {
                this.child(div().text_sm().child(t!("import-working")))
            })
            .when_some(self.notice.clone(), |this, notice| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(SharedString::from(notice)),
                )
            })
    }
}
