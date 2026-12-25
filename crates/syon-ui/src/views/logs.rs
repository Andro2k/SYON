//! Pantalla de Registro: muestra `syon.log` con filtros por ejecución, nivel, origen y texto. Lee en
//! segundo plano y solo mientras está abierta.

use crate::scroll::bounded;
use crate::{i18n::t, models::UiState, shell::Shell, toasts::Toast, views::push_toast};
use gpui_kit::ScrollHandle;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme, Icon, Selectable as _, Side, Sizable as _,
    button::{Button, ButtonVariants as _},
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    pagination::Pagination,
    v_flex,
};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, IntoElement, ParentElement, Render, ScrollStrategy,
    Styled, Subscription, Task, UniformListScrollHandle, WeakEntity, Window, div, prelude::*, px,
    uniform_list,
};
use jiff::civil::Date;
use log::{Level, LevelFilter};
use std::{
    collections::BTreeSet,
    fs, io,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};
use syon_engine::{LogEntry, LogFilter, read_log};

/// Cada cuánto se mira si el archivo cambió.
const POLL: Duration = Duration::from_secs(1);
/// Alto de cada fila de la lista.
const ROW_HEIGHT: f32 = 24.0;

/// Tamaño y fecha del archivo actual, para releer solo cuando cambia.
type Stamp = Option<(u64, SystemTime)>;

/// Centraliza los iconos de la vista usando únicamente assets verificados en el binario.
struct LogsIcons;

impl LogsIcons {
    const RUN: IconName = IconName::Clock;
    const LEVEL_ALL: IconName = IconName::Search;
    const LEVEL_INFO: IconName = IconName::Info;
    const LEVEL_WARN: IconName = IconName::TriangleAlert;
    const LEVEL_ERROR: IconName = IconName::CircleX;
    const ORIGIN_ALL: IconName = IconName::FolderOpen;
    const ORIGIN_ITEM: IconName = IconName::Info;
    const SEARCH: IconName = IconName::Search;
    const FOLLOW: IconName = IconName::Clock;
    const COPY: IconName = IconName::Copy;
    const REPORT: IconName = IconName::TriangleAlert;
    const FOLDER: IconName = IconName::FolderOpen;
}

pub(crate) struct LogsView {
    path: PathBuf,
    /// El armazón, para abrir la pantalla de Reportes con una línea ya incluida.
    shell: WeakEntity<Shell>,
    /// El modelo de la interfaz, para dejar avisos arriba a la derecha.
    state: Entity<UiState>,
    runs: Vec<Vec<LogEntry>>,
    /// Ejecuciones hacia atrás desde la actual, que es la 0.
    age: usize,
    filter: LogFilter,
    /// Índices de la ejecución elegida que pasan el filtro.
    visible: Vec<usize>,
    /// Orígenes únicos cacheados para la ejecución y día mostrados.
    origins: Vec<String>,
    selected: Option<LogEntry>,
    follow: bool,
    error: Option<String>,
    search: Entity<InputState>,
    date: Entity<DatePickerState>,
    /// Día elegido en el calendario; `None` muestra las ejecuciones de todos los días.
    day: Option<Date>,
    /// Días en que arrancó alguna ejecución: el calendario solo deja elegir estos.
    days: Arc<Mutex<BTreeSet<Date>>>,
    _picked: Subscription,
    scroll: UniformListScrollHandle,
    detail_scroll: ScrollHandle,
    /// Tarea de lectura; soltarla la detiene.
    watcher: Option<Task<()>>,
    _typed: Subscription,
}

impl LogsView {
    pub(crate) fn new(
        path: PathBuf,
        shell: WeakEntity<Shell>,
        state: Entity<UiState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("logs-search")));
        let typed = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter.text = search.read(cx).value().to_string();
                this.refresh(cx);
            }
        });
        let days = Arc::new(Mutex::new(BTreeSet::new()));
        let enabled = Arc::clone(&days);
        let date = cx.new(|cx| {
            DatePickerState::new(window, cx)
                .date_format("%d/%m/%Y")
                // El calendario deshabilita lo que este cierre da por verdadero: todo día sin registros.
                .disabled_matcher(move |day: &Date| {
                    !enabled
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .contains(day)
                })
        });
        let picked = cx.subscribe(&date, |this, _, event: &DatePickerEvent, cx| {
            let DatePickerEvent::Change(value) = event;
            this.pick_day(value.start().map(|start| start.date()), cx);
        });
        Self {
            shell,
            state,
            date,
            day: None,
            days,
            _picked: picked,
            path,
            runs: Vec::new(),
            age: 0,
            filter: LogFilter::default(),
            visible: Vec::new(),
            origins: Vec::new(),
            selected: None,
            follow: true,
            error: None,
            search,
            scroll: UniformListScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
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
        *self.days.lock().unwrap_or_else(PoisonError::into_inner) =
            self.runs.iter().filter_map(|run| run_day(run)).collect();
        self.rebuild_origins();
        self.refresh(cx);
    }

    fn run(&self) -> &[LogEntry] {
        self.runs
            .len()
            .checked_sub(self.age + 1)
            .and_then(|index| self.runs.get(index))
            .map_or(&[], Vec::as_slice)
    }

    /// Limita las ejecuciones a las de `day` y salta a la más reciente de ese día.
    fn pick_day(&mut self, day: Option<Date>, cx: &mut Context<Self>) {
        self.day = day;
        if let Some(target_day) = day {
            // Al quitar la fecha se conserva la ejecución que se estaba leyendo.
            if let Some(age) = self
                .runs
                .iter()
                .rev()
                .position(|run| run_day(run) == Some(target_day))
            {
                self.age = age;
            }
        }
        self.selected = None;
        self.rebuild_origins();
        self.refresh(cx);
    }

    /// Lo que se muestra: la ejecución elegida, salvo que no sea del día elegido.
    fn shown(&self) -> &[LogEntry] {
        let run = self.run();
        match self.day {
            Some(day) if run_day(run) != Some(day) => &[],
            _ => run,
        }
    }

    /// Recalcula los orígenes únicos solo cuando cambian las entradas mostradas.
    fn rebuild_origins(&mut self) {
        let unique: BTreeSet<String> = self
            .shown()
            .iter()
            .map(|entry| entry.origin().to_owned())
            .collect();
        self.origins = unique.into_iter().collect();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let visible: Vec<usize> = self
            .shown()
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
        let entry = self.shown().get(*self.visible.get(row)?)?.clone();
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

    /// Abre la pantalla de Reportes con la entrada elegida ya incluida; sin entrada elegida no hace nada.
    fn report(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = &self.selected else {
            return;
        };
        let text = entry.to_text();
        let shell = self.shell.clone();
        // Se difiere para soltar antes el préstamo de `LogsView` que mantiene `cx.listener`:
        // si `Shell::select` vuelve a actualizar `LogsView` (p. ej. al salir del Registro),
        // llamarlo de forma síncrona provoca un pánico por reentrada en GPUI.
        window.defer(cx, move |window, cx| {
            // Si el armazón ya no existe, la ventana se está cerrando y no hay a dónde ir.
            shell
                .update(cx, |shell, cx| shell.report_log_line(&text, window, cx))
                .ok();
        });
    }

    /// Copia la entrada elegida; sin entrada elegida no hace nada.
    fn copy(&self, cx: &mut Context<Self>) {
        let Some(entry) = &self.selected else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(entry.to_text()));
        push_toast(&self.state, Toast::LogCopied, cx);
    }

    /// Las ejecuciones que se pueden elegir, de la más reciente a la más antigua y como su `age`: todas, o las
    /// del día elegido. Cada una es una página del paginador.
    fn run_ages(&self) -> Vec<usize> {
        self.runs
            .iter()
            .rev()
            .enumerate()
            .filter(|(_, run)| self.day.is_none_or(|day| run_day(run) == Some(day)))
            .map(|(age, _)| age)
            .collect()
    }

    /// Pasa a la ejecución de la página `page` (desde 1) del paginador.
    fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(age) = page
            .checked_sub(1)
            .and_then(|index| self.run_ages().get(index).copied())
        else {
            return;
        };
        self.age = age;
        self.selected = None;
        self.rebuild_origins();
        self.refresh(cx);
    }

    /// Pie de la lista: cuándo arrancó la ejecución que se lee y, si hay más de una, el paginador entre ejecuciones.
    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let ages = self.run_ages();
        let page = ages
            .iter()
            .position(|age| *age == self.age)
            .map_or(1, |index| index + 1);
        let view = cx.weak_entity();
        h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .text_color(muted)
                    .child(Icon::new(LogsIcons::RUN).size_4())
                    .child(run_label(self.run())),
            )
            .children((ages.len() > 1).then(|| {
                Pagination::new("logs-pages")
                    .small()
                    .current_page(page)
                    .total_pages(ages.len())
                    .on_click(move |page, _, cx| {
                        let page = *page;
                        view.update(cx, |this, cx| this.go_to_page(page, cx)).ok();
                    })
            }))
    }

    fn level_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let current = self.filter.level;
        let options = [
            (
                LevelFilter::Trace,
                t!("logs-level-all"),
                LogsIcons::LEVEL_ALL,
            ),
            (
                LevelFilter::Info,
                t!("logs-level-info"),
                LogsIcons::LEVEL_INFO,
            ),
            (
                LevelFilter::Warn,
                t!("logs-level-warn"),
                LogsIcons::LEVEL_WARN,
            ),
            (
                LevelFilter::Error,
                t!("logs-level-error"),
                LogsIcons::LEVEL_ERROR,
            ),
        ];
        let (label, icon) = options
            .iter()
            .find(|(level, _, _)| *level == current)
            .map(|(_, label, icon)| (label.clone(), *icon))
            .unwrap_or((String::new(), LogsIcons::LEVEL_ALL));
        Button::new("logs-level")
            .outline()
            .small()
            .icon(Icon::new(icon))
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.check_side(Side::Right);
                for (level, label, icon) in options.clone() {
                    let view = view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .icon(Icon::new(icon))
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
        let options: Vec<(Option<String>, String)> = std::iter::once((None, t!("logs-origin-all")))
            .chain(self.origins.iter().cloned().map(|o| (Some(o.clone()), o)))
            .collect();
        let label = current.clone().unwrap_or_else(|| t!("logs-origin-all"));
        Button::new("logs-origin")
            .outline()
            .small()
            .icon(Icon::new(LogsIcons::ORIGIN_ITEM))
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.check_side(Side::Right).scrollable(true);
                for (origin, label) in options.clone() {
                    let view = view.clone();
                    let icon = if origin.is_some() {
                        LogsIcons::ORIGIN_ITEM
                    } else {
                        LogsIcons::ORIGIN_ALL
                    };
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .icon(Icon::new(icon))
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
            .items_center()
            .child(
                div().w(px(160.0)).child(
                    DatePicker::new(&self.date)
                        .small()
                        .cleanable(true)
                        .placeholder(t!("logs-date")),
                ),
            )
            .child(self.level_menu(cx))
            .child(self.origin_menu(cx))
            .child(
                div().flex_1().min_w(px(160.0)).child(
                    Input::new(&self.search)
                        .small()
                        .prefix(Icon::new(LogsIcons::SEARCH).size_4().text_color(muted))
                        .cleanable(true),
                ),
            )
            .child(
                Button::new("logs-follow")
                    .ghost()
                    .small()
                    .icon(Icon::new(LogsIcons::FOLLOW))
                    .tooltip(t!("logs-follow"))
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
                Button::new("logs-folder")
                    .ghost()
                    .small()
                    .icon(Icon::new(LogsIcons::FOLDER))
                    .tooltip(t!("logs-folder"))
                    .on_click(move |_, _, cx| {
                        if let Some(folder) = &folder {
                            cx.reveal_path(folder);
                        }
                    }),
            );
        let message = match &self.error {
            Some(error) => Some(error.clone()),
            None if self.day.is_some() && self.shown().is_empty() => Some(t!("logs-no-runs-day")),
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
        let footer = self.footer(cx);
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
                    .relative()
                    .child(list)
                    .vertical_scrollbar(&self.scroll),
            )
            .child(footer)
            .children(self.selected.as_ref().map(|entry| {
                h_flex()
                    .items_end()
                    .gap_2()
                    .p_2()
                    .border_1()
                    .border_color(border)
                    .rounded_md()
                    .child(div().flex_1().min_w(px(0.0)).text_sm().child(bounded(
                        "logs-detail",
                        160.0,
                        &self.detail_scroll,
                        entry.to_text(),
                    )))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .child(
                                Button::new("logs-copy")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(LogsIcons::COPY))
                                    .tooltip(t!("logs-copy"))
                                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
                            )
                            .child(
                                Button::new("logs-report")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(LogsIcons::REPORT))
                                    .tooltip(t!("logs-report"))
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.report(window, cx)),
                                    ),
                            ),
                    )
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

/// Día en que arrancó una ejecución.
fn run_day(run: &[LogEntry]) -> Option<Date> {
    run.first()?.time.get(..10)?.parse().ok()
}

/// Fecha y hora de arranque de una ejecución.
fn run_label(run: &[LogEntry]) -> String {
    run.first()
        .and_then(|entry| entry.time.get(..19))
        .map_or_else(|| t!("logs-run"), |time| time.replace('T', " "))
}
