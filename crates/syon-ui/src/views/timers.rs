//! Pantalla de Temporizadores (diseño 031, D7): la lista de los mensajes periódicos con un interruptor, cuánto falta para
//! el próximo envío y las plataformas, y un diálogo para crear o editar. La vista arma la lista nueva y se la entrega
//! al engine, que la valida, la guarda y la aplica; lo que se puede decidir sin dibujar está en [`crate::timer_edit`].

use super::connections::platform_name;
use crate::{
    bridge::EngineBridge,
    i18n::t,
    models::{PLATFORMS, UiState},
    press::pressable,
    timer_edit::{countdown, describe, parse_number, replace_or_push, split_messages},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputState, NumberInput, Textarea, TextareaState},
    switch::Switch,
    tag::Tag,
    toolbar::Toolbar,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Task, Window, div, prelude::*, px,
};
use std::{rc::Rc, time::Duration};
use syon_app::{
    ChatTimer, MAX_TIMER_INTERVAL_MINUTES, MAX_TIMER_LINES, MAX_TIMER_MESSAGES, MAX_TIMERS,
    MIN_TIMER_INTERVAL_MINUTES, validate_timers,
};
use syon_domain::Platform;
use syon_engine::TimerStatus;

/// Cada cuánto se redibuja la lista para mover la cuenta atrás.
const REFRESH: Duration = Duration::from_secs(1);

/// Los temporizadores guardados en este momento.
fn current(state: &Entity<UiState>, cx: &App) -> Vec<ChatTimer> {
    state.read(cx).settings.settings.chat.timers.clone()
}

/// Lo que dice la fila sobre el próximo envío de `timer`.
fn next_line(timer: &ChatTimer, status: Option<&TimerStatus>) -> String {
    if !timer.enabled {
        return t!("timers-next-off");
    }
    let Some(status) = status else {
        return t!("timers-next-unknown");
    };
    if status.remaining.is_zero() {
        return if status.lines_missing > 0 {
            t!("timers-next-lines", lines = status.lines_missing)
        } else {
            t!("timers-next-soon")
        };
    }
    let (minutes, seconds) = countdown(status.remaining);
    let line = if minutes > 0 {
        t!("timers-next-in", minutes = minutes, seconds = seconds)
    } else {
        t!("timers-next-in-seconds", seconds = seconds)
    };
    if status.lines_missing > 0 {
        format!(
            "{line} · {}",
            t!("timers-next-lines", lines = status.lines_missing)
        )
    } else {
        line
    }
}

/// Pantalla de Temporizadores.
pub(crate) struct TimersView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Por qué no se pudo guardar el último cambio.
    error: Option<String>,
    /// Redibuja la pantalla cuando cambian los ajustes.
    _changes: Subscription,
    /// Redibuja cada segundo para mover la cuenta atrás.
    _refresh: Task<()>,
}

impl TimersView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe(&state, |_, _, cx| cx.notify());
        let refresh = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            state,
            bridge,
            error: None,
            _changes: changes,
            _refresh: refresh,
        }
    }

    /// Valida y entrega `timers` al engine; guarda el motivo si no se pudo.
    fn save(&mut self, timers: Vec<ChatTimer>, cx: &mut Context<Self>) {
        self.error = validate_timers(&timers)
            .map_err(describe)
            .and_then(|()| {
                self.bridge
                    .save_timers(timers)
                    .map_err(|error| t!("timers-launch-failed", error = error.to_string()))
            })
            .err();
        cx.notify();
    }

    fn set_enabled(&mut self, index: usize, enabled: bool, cx: &mut Context<Self>) {
        let mut timers = current(&self.state, cx);
        if let Some(timer) = timers.get_mut(index) {
            timer.enabled = enabled;
            self.save(timers, cx);
        }
    }

    fn open_form(&mut self, index: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let timer = index.and_then(|index| current(&self.state, cx).into_iter().nth(index));
        let title = match &timer {
            Some(timer) => t!("timers-form-edit-title", name = timer.name.as_str()),
            None => t!("timers-form-new-title"),
        };
        let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
        let form = cx.new(|cx| TimerForm::new(state, bridge, index, timer, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .width(px(560.0))
                .child(form.clone())
        });
    }

    fn confirm_remove(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = current(&self.state, cx)
            .get(index)
            .map(|timer| timer.name.clone())
        else {
            return;
        };
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(t!("timers-remove-title", name = name.as_str()))
                .description(t!("timers-remove-description"))
                .confirm()
                .ok_text(t!("timers-remove"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("timers-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let mut timers = current(&this.state, cx);
                        if index < timers.len() {
                            timers.remove(index);
                            this.save(timers, cx);
                        }
                    });
                    true
                })
        });
    }

    fn row(
        &self,
        index: usize,
        timer: &ChatTimer,
        status: Option<&TimerStatus>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let state = if timer.enabled {
            Tag::success().child(t!("timers-status-active"))
        } else {
            Tag::secondary().child(t!("timers-status-off"))
        };
        let every = if timer.min_lines > 0 {
            t!(
                "timers-every-lines",
                minutes = timer.interval_minutes,
                lines = timer.min_lines
            )
        } else {
            t!("timers-every", minutes = timer.interval_minutes)
        };
        let mut platforms = h_flex().gap_1().flex_wrap();
        for platform in &timer.platforms {
            platforms = platforms.child(Tag::secondary().outline().child(platform_name(*platform)));
        }
        let preview = timer.messages.first().cloned().unwrap_or_default();
        let details = v_flex()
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
                            .child(SharedString::from(timer.name.clone())),
                    )
                    .child(state),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .truncate()
                    .child(SharedString::from(preview)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{every} · {}",
                        t!("timers-messages", count = timer.messages.len())
                    ))),
            )
            .child(platforms)
            .child(
                div()
                    .text_xs()
                    .child(SharedString::from(next_line(timer, status))),
            );
        h_flex()
            .gap_3()
            .items_start()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded_lg()
            .child(Icon::new(CatalogIcon::Clock).size_5().text_color(muted))
            .child(details)
            .child(
                v_flex()
                    .items_end()
                    .gap_2()
                    .child(
                        Switch::new(("timer-enabled", index))
                            .checked(timer.enabled)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.set_enabled(index, *checked, cx);
                            })),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(pressable(
                                ("press-timer-edit", index),
                                Button::new(("timer-edit", index))
                                    .small()
                                    .label(t!("timers-edit"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_form(Some(index), window, cx);
                                    })),
                            ))
                            .child(pressable(
                                ("press-timer-remove", index),
                                Button::new(("timer-remove", index))
                                    .small()
                                    .danger()
                                    .label(t!("timers-remove"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.confirm_remove(index, window, cx);
                                    })),
                            )),
                    ),
            )
    }
}

impl Render for TimersView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, danger) = (theme.muted_foreground, theme.border, theme.danger);
        let timers = current(&self.state, cx);
        let error = self
            .error
            .clone()
            .or_else(|| self.state.read(cx).settings.reload_error.clone());
        let statuses = self.bridge.timer_status();
        let full = timers.len() >= MAX_TIMERS;

        let toolbar = Toolbar::new("timers-toolbar")
            .w_full()
            .content(div().flex_1().text_sm().text_color(muted).child(t!(
                "timers-count",
                total = timers.len(),
                max = MAX_TIMERS
            )))
            .content(pressable(
                "press-timer-new",
                Button::new("timer-new")
                    .primary()
                    .icon(IconName::Plus)
                    .label(t!("timers-new"))
                    .disabled(full)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_form(None, window, cx);
                    })),
            ));

        let mut list = v_flex().gap_2();
        if timers.is_empty() {
            list = list.child(
                div()
                    .p_3()
                    .border_1()
                    .border_color(border)
                    .rounded_lg()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("timers-empty")),
            );
        }
        for (index, timer) in timers.iter().enumerate() {
            let status = statuses.iter().find(|status| status.name == timer.name);
            list = list.child(self.row(index, timer, status, cx));
        }

        v_flex()
            .id("timers")
            .size_full()
            .px_4()
            .pb_4()
            .gap_2()
            .child(toolbar)
            .when_some(error, |this, error| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .text_color(danger)
                        .child(SharedString::from(error)),
                )
            })
            .child(
                div()
                    .id("timers-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
    }
}

/// Contenido del diálogo de alta y edición.
struct TimerForm {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    /// Posición del temporizador que se edita; `None` si es nuevo.
    index: Option<usize>,
    name: Entity<InputState>,
    messages: Entity<TextareaState>,
    interval: Entity<InputState>,
    lines: Entity<InputState>,
    platforms: Vec<Platform>,
    enabled: bool,
    /// Por qué no se pudo guardar lo escrito.
    error: Option<String>,
}

impl TimerForm {
    fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        index: Option<usize>,
        timer: Option<ChatTimer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let timer = timer.unwrap_or_else(|| ChatTimer::new(String::new()));
        let name = timer.name.clone();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("timers-form-name-hint"))
                .default_value(name)
        });
        let text = timer.messages.join("\n");
        let messages = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(MAX_TIMER_MESSAGES)
                .default_value(text)
        });
        let interval = timer.interval_minutes.to_string();
        let interval = cx.new(|cx| {
            InputState::new(window, cx)
                .step(1.0)
                .min(f64::from(MIN_TIMER_INTERVAL_MINUTES))
                .max(f64::from(MAX_TIMER_INTERVAL_MINUTES))
                .default_value(interval)
        });
        let lines = timer.min_lines.to_string();
        let lines = cx.new(|cx| {
            InputState::new(window, cx)
                .step(1.0)
                .min(0.0)
                .max(f64::from(MAX_TIMER_LINES))
                .default_value(lines)
        });
        Self {
            state,
            bridge,
            index,
            name,
            messages,
            interval,
            lines,
            platforms: timer.platforms,
            enabled: timer.enabled,
            error: None,
        }
    }

    /// El temporizador que describen los campos, o por qué no se puede armar.
    fn timer(&self, cx: &App) -> Result<ChatTimer, String> {
        let interval = self.interval.read(cx).value().to_string();
        let lines = self.lines.read(cx).value().to_string();
        let messages = self.messages.read(cx).value().to_string();
        let interval_minutes =
            parse_number(&interval).ok_or_else(|| t!("timers-interval-invalid"))?;
        let min_lines = parse_number(&lines).ok_or_else(|| t!("timers-lines-invalid"))?;
        Ok(ChatTimer {
            name: self.name.read(cx).value().trim().to_owned(),
            messages: split_messages(&messages),
            interval_minutes,
            min_lines,
            platforms: PLATFORMS
                .into_iter()
                .filter(|platform| self.platforms.contains(platform))
                .collect(),
            enabled: self.enabled,
        })
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.timer(cx).and_then(|timer| {
            let timers = replace_or_push(current(&self.state, cx), self.index, timer);
            validate_timers(&timers).map_err(describe)?;
            self.bridge
                .save_timers(timers)
                .map_err(|error| t!("timers-launch-failed", error = error.to_string()))
        });
        match result {
            Ok(()) => window.close_dialog(cx),
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }
}

impl Render for TimerForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (danger, muted) = (theme.danger, theme.muted_foreground);
        let label = |text: String| div().text_sm().font_semibold().child(text);
        let hint = |text: String| div().text_xs().text_color(muted).child(text);

        let mut platforms = h_flex().gap_4();
        for (index, platform) in PLATFORMS.into_iter().enumerate() {
            platforms = platforms.child(
                Checkbox::new(("timer-platform", index))
                    .label(platform_name(platform))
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

        let mut form = v_flex()
            .gap_2()
            .child(label(t!("timers-form-name")))
            .child(Input::new(&self.name))
            .child(label(t!("timers-form-messages")))
            .child(Textarea::new(&self.messages))
            .child(hint(t!(
                "timers-form-messages-hint",
                max = MAX_TIMER_MESSAGES
            )))
            .child(label(t!("timers-form-interval")))
            .child(NumberInput::new(&self.interval))
            .child(hint(t!(
                "timers-form-interval-hint",
                min = MIN_TIMER_INTERVAL_MINUTES,
                max = MAX_TIMER_INTERVAL_MINUTES
            )))
            .child(label(t!("timers-form-lines")))
            .child(NumberInput::new(&self.lines))
            .child(hint(t!("timers-form-lines-hint")))
            .child(label(t!("timers-form-platforms")))
            .child(platforms)
            .child(
                Checkbox::new("timer-enabled-box")
                    .label(t!("timers-form-enabled"))
                    .checked(self.enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.enabled = *checked;
                        cx.notify();
                    })),
            );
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
                    "press-timer-cancel",
                    Button::new("timer-cancel")
                        .label(t!("timers-cancel"))
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                ))
                .child(pressable(
                    "press-timer-save",
                    Button::new("timer-save")
                        .primary()
                        .label(t!("timers-save"))
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                )),
        )
    }
}
