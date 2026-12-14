//! Pantalla de Registro: muestra `syon.log` con filtros por ejecución, nivel, origen y texto. Lee en
//! segundo plano y solo mientras está abierta.

use crate::i18n::t;
use gpui_kit::component::{
    ActiveTheme, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, IntoElement, ParentElement, Render, ScrollStrategy,
    Styled, Subscription, Task, UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};
use log::{Level, LevelFilter};
use std::{
    collections::BTreeSet,
    fs, io,
    ops::Range,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use syon_engine::{LogEntry, LogFilter, read_log};

/// Cada cuánto se mira si el archivo cambió.
const POLL: Duration = Duration::from_secs(1);
/// Alto de cada fila de la lista.
const ROW_HEIGHT: f32 = 24.0;

/// Tamaño y fecha del archivo actual, para releer solo cuando cambia.
type Stamp = Option<(u64, SystemTime)>;

pub(crate) struct LogsView {
    path: PathBuf,
    runs: Vec<Vec<LogEntry>>,
    /// Ejecuciones hacia atrás desde la actual, que es la 0.
    age: usize,
    filter: LogFilter,
    /// Índices de la ejecución elegida que pasan el filtro.
    visible: Vec<usize>,
    selected: Option<LogEntry>,
    follow: bool,
    error: Option<String>,
    search: Entity<InputState>,
    scroll: UniformListScrollHandle,
    /// Tarea de lectura; soltarla la detiene.
    watcher: Option<Task<()>>,
    _typed: Subscription,
}

impl LogsView {
    pub(crate) fn new(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("logs-search")));
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter.text = search.read(cx).value().to_string();
                this.refresh(cx);
            }
        });
        Self {
            path,
            runs: Vec::new(),
            age: 0,
            filter: LogFilter::default(),
            visible: Vec::new(),
            selected: None,
            follow: true,
            error: None,
            search,
            scroll: UniformListScrollHandle::new(),
            watcher: None,
            _typed: typed,
        }
    }

    /// Empieza o detiene la lectura según la pantalla esté a la vista.
    pub(crate) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if !active {
            self.watcher = None;
        } else if self.watcher.is_none() {
            self.watcher = Some(self.watch(cx));
        }
    }

    fn watch(&self, cx: &mut Context<Self>) -> Task<()> {
        let path = self.path.clone();
        cx.spawn(async move |this, cx| {
            let mut seen: Option<Stamp> = None;
            loop {
                let file = path.clone();
                let changed = cx
                    .background_executor()
                    .spawn(async move { load(&file, seen) })
                    .await;
                if let Some((stamp, result)) = changed {
                    seen = Some(stamp);
                    if this.update(cx, |this, cx| this.loaded(result, cx)).is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(POLL).await;
            }
        })
    }

    fn loaded(&mut self, result: io::Result<Vec<Vec<LogEntry>>>, cx: &mut Context<Self>) {
        match result {
            Ok(runs) => {
                self.runs = runs;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    fn run(&self) -> &[LogEntry] {
        self.runs
            .len()
            .checked_sub(self.age + 1)
            .and_then(|index| self.runs.get(index))
            .map_or(&[], Vec::as_slice)
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let visible: Vec<usize> = self
            .run()
            .iter()
            .enumerate()
            .filter(|(_, entry)| self.filter.matches(entry))
            .map(|(index, _)| index)
            .collect();
        self.visible = visible;
        if self.follow && !self.visible.is_empty() {
            self.scroll
                .scroll_to_item(self.visible.len() - 1, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn row(&self, row: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let entry = self.run().get(*self.visible.get(row)?)?.clone();
        let theme = cx.theme();
        let color = match entry.level {
            Level::Error => theme.danger,
            Level::Warn => theme.warning,
            _ => theme.muted_foreground,
        };
        let (muted, accent) = (theme.muted_foreground, theme.accent);
        let selected = self.selected.as_ref() == Some(&entry);
        let time = entry.time.get(11..23).unwrap_or(&entry.time).to_owned();
        let line = entry.message.lines().next().unwrap_or_default().to_owned();
        Some(
            h_flex()
                .id(("log-row", row))
                .w_full()
                .h(px(ROW_HEIGHT))
                .px_2()
                .gap_3()
                .text_sm()
                .cursor_pointer()
                .when(selected, |this| this.bg(accent))
                .child(div().w(px(96.0)).text_color(muted).child(time))
                .child(
                    div()
                        .w(px(48.0))
                        .text_color(color)
                        .child(entry.level.to_string()),
                )
                .child(
                    div()
                        .w(px(160.0))
                        .truncate()
                        .text_color(muted)
                        .child(entry.origin().to_owned()),
                )
                .child(div().flex_1().min_w(px(0.0)).truncate().child(line))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = Some(entry.clone());
                    // Quien elige una línea la está leyendo: la lista deja de moverse.
                    this.follow = false;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// Copia la entrada elegida o, si no hay ninguna, todas las que se ven.
    fn copy(&self, cx: &mut Context<Self>) {
        let text = match &self.selected {
            Some(entry) => entry.to_text(),
            None => self
                .visible
                .iter()
                .filter_map(|index| self.run().get(*index))
                .map(LogEntry::to_text)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn run_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let age = self.age;
        let labels: Vec<String> = self.runs.iter().rev().map(|run| run_label(run)).collect();
        let current = labels.get(age).cloned().unwrap_or_else(|| t!("logs-run"));
        Button::new("logs-run")
            .outline()
            .small()
            .label(current)
            .dropdown_menu(move |mut menu, _, _| {
                for (index, label) in labels.iter().enumerate() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label.clone())
                            .checked(index == age)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    this.age = index;
                                    this.selected = None;
                                    this.refresh(cx);
                                })
                                .ok();
                            }),
                    );
                }
                menu
            })
    }

    fn level_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let current = self.filter.level;
        let options = [
            (LevelFilter::Trace, t!("logs-level-all")),
            (LevelFilter::Info, t!("logs-level-info")),
            (LevelFilter::Warn, t!("logs-level-warn")),
            (LevelFilter::Error, t!("logs-level-error")),
        ];
        let label = options
            .iter()
            .find(|(level, _)| *level == current)
            .map(|(_, label)| label.clone())
            .unwrap_or_default();
        Button::new("logs-level")
            .outline()
            .small()
            .label(label)
            .dropdown_menu(move |mut menu, _, _| {
                for (level, label) in options.clone() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(level == current)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    this.filter.level = level;
                                    this.refresh(cx);
                                })
                                .ok();
                            }),
                    );
                }
                menu
            })
    }

    fn origin_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let current = self.filter.origin.clone();
        let origins: BTreeSet<String> = self
            .run()
            .iter()
            .map(|entry| entry.origin().to_owned())
            .collect();
        let options: Vec<(Option<String>, String)> = std::iter::once((None, t!("logs-origin-all")))
            .chain(origins.into_iter().map(|o| (Some(o.clone()), o)))
            .collect();
        let label = current.clone().unwrap_or_else(|| t!("logs-origin-all"));
        Button::new("logs-origin")
            .outline()
            .small()
            .label(label)
            .dropdown_menu(move |mut menu, _, _| {
                for (origin, label) in options.clone() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .checked(origin == current)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    this.filter.origin = origin.clone();
                                    this.refresh(cx);
                                })
                                .ok();
                            }),
                    );
                }
                menu
            })
    }
}

impl Render for LogsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
        let folder = self.path.parent().map(Path::to_path_buf);
        let toolbar = h_flex()
            .gap_2()
            .flex_wrap()
            .child(self.run_menu(cx))
            .child(self.level_menu(cx))
            .child(self.origin_menu(cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.0))
                    .child(Input::new(&self.search).cleanable(true)),
            )
            .child(
                Button::new("logs-follow")
                    .ghost()
                    .small()
                    .label(t!("logs-follow"))
                    .selected(self.follow)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.follow = !this.follow;
                        if this.follow {
                            this.selected = None;
                        }
                        this.refresh(cx);
                    })),
            )
            .child(
                Button::new("logs-copy")
                    .ghost()
                    .small()
                    .icon(IconName::Copy)
                    .label(t!("logs-copy"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
            )
            .child(
                Button::new("logs-folder")
                    .ghost()
                    .small()
                    .label(t!("logs-folder"))
                    .on_click(move |_, _, cx| {
                        if let Some(folder) = &folder {
                            cx.reveal_path(folder);
                        }
                    }),
            );
        let message = match &self.error {
            Some(error) => Some(error.clone()),
            None if self.visible.is_empty() => Some(t!("logs-empty")),
            None => None,
        };
        let list = uniform_list(
            "logs-list",
            self.visible.len(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                range
                    .filter_map(|row| this.row(row, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        v_flex()
            .size_full()
            .p_3()
            .gap_2()
            .child(toolbar)
            .children(message.map(|text| div().text_sm().text_color(muted).child(text)))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .border_1()
                    .border_color(border)
                    .rounded_md()
                    .child(list),
            )
            .children(self.selected.as_ref().map(|entry| {
                div()
                    .id("logs-detail")
                    .max_h(px(160.0))
                    .overflow_y_scroll()
                    .p_2()
                    .border_1()
                    .border_color(border)
                    .rounded_md()
                    .text_sm()
                    .child(entry.to_text())
            }))
    }
}

/// Lee el registro si el archivo cambió desde `seen`.
fn load(path: &Path, seen: Option<Stamp>) -> Option<(Stamp, io::Result<Vec<Vec<LogEntry>>>)> {
    let stamp = fs::metadata(path)
        .ok()
        .and_then(|meta| Some((meta.len(), meta.modified().ok()?)));
    (seen != Some(stamp)).then(|| (stamp, read_log(path)))
}

/// Fecha y hora de arranque de una ejecución.
fn run_label(run: &[LogEntry]) -> String {
    run.first()
        .and_then(|entry| entry.time.get(..19))
        .map_or_else(|| t!("logs-run"), |time| time.replace('T', " "))
}
