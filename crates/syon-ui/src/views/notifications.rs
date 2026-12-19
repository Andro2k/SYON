//! Pantalla de Notificaciones: el historial de avisos de la sesión, con un botón para quitar cada uno y otro para
//! vaciarlos todos. Solo dibuja `UiState::toasts` y le manda borrar; los avisos los guarda `ToastQueue`.

use crate::{i18n::t, models::UiState, notification_log::Age, toasts::ToastLevel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*, px,
};

/// Una notificación lista para dibujar: ya con el texto en el idioma activo.
struct Row {
    id: u64,
    level: ToastLevel,
    title: String,
    message: String,
    age: String,
}

/// Cuánto hace que salió un aviso, en el idioma activo.
fn age_label(age: Age) -> String {
    match age {
        Age::JustNow => t!("notifications-age-now"),
        Age::Minutes(count) => t!("notifications-age-minutes", count = count),
        Age::Hours(count) => t!("notifications-age-hours", count = count),
        Age::Days(count) => t!("notifications-age-days", count = count),
    }
}

/// La pantalla de notificaciones.
pub(crate) struct NotificationsView {
    state: Entity<UiState>,
    _observe: Subscription,
}

impl NotificationsView {
    pub(crate) fn new(state: Entity<UiState>, cx: &mut Context<Self>) -> Self {
        // Se redibuja con cada cambio del modelo: un aviso nuevo aparece sin salir de la pantalla.
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _observe: observe,
        }
    }

    /// Quita una notificación del historial.
    fn dismiss(&self, id: u64, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            if state.toasts.dismiss(id) {
                cx.notify();
            }
        });
    }

    /// Vacía el historial.
    fn clear(&self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            if state.toasts.clear_log() > 0 {
                cx.notify();
            }
        });
    }

    /// Las notificaciones guardadas, del más nuevo al más antiguo y con los textos ya resueltos.
    fn rows(&self, cx: &Context<Self>) -> Vec<Row> {
        self.state
            .read(cx)
            .toasts
            .log()
            .newest_first()
            .map(|entry| Row {
                id: entry.id,
                level: entry.toast.level(),
                title: entry.toast.title(),
                message: entry.toast.message(),
                age: age_label(Age::of(entry.at.elapsed())),
            })
            .collect()
    }
}

impl Render for NotificationsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx);
        let (border, muted, success, warning, primary): (Hsla, Hsla, Hsla, Hsla, Hsla) = {
            let theme = cx.theme();
            (
                theme.border,
                theme.muted_foreground,
                theme.success,
                theme.warning,
                theme.primary,
            )
        };
        let empty = rows.is_empty();
        let header = h_flex()
            .w_full()
            .min_w(px(0.0))
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_semibold()
                            .child(SharedString::from(t!("notifications-title"))),
                    )
                    .child(
                        div()
                            .text_color(muted)
                            .child(SharedString::from(t!("notifications-lead"))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(SharedString::from(t!(
                                "notifications-count",
                                count = rows.len()
                            ))),
                    ),
            )
            .child(
                div().flex_none().child(
                    Button::new("notifications-clear")
                        .label(t!("notifications-clear"))
                        .disabled(empty)
                        .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
                ),
            );
        let body = if empty {
            v_flex()
                .items_center()
                .gap_2()
                .py_10()
                .text_color(muted)
                .child(Icon::new(IconName::Inbox).size_8())
                .child(
                    div()
                        .font_semibold()
                        .child(SharedString::from(t!("notifications-empty-title"))),
                )
                .child(
                    div()
                        .text_sm()
                        .child(SharedString::from(t!("notifications-empty-lead"))),
                )
        } else {
            let mut list = v_flex().gap_2();
            for (index, row) in rows.into_iter().enumerate() {
                let (glyph, tint) = match row.level {
                    ToastLevel::Info => (IconName::Info, primary),
                    ToastLevel::Success => (IconName::Check, success),
                    ToastLevel::Warning => (IconName::TriangleAlert, warning),
                };
                let id = row.id;
                list = list.child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(border)
                        .child(div().flex_none().text_color(tint).child(Icon::new(glyph)))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(div().font_semibold().child(SharedString::from(row.title)))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(SharedString::from(row.message)),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_xs()
                                .text_color(muted)
                                .child(SharedString::from(row.age)),
                        )
                        .child(
                            Button::new(("notification-dismiss", index))
                                .ghost()
                                .small()
                                .label(t!("notifications-dismiss"))
                                .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
                        ),
                );
            }
            list
        };
        v_flex()
            .id("notifications")
            .size_full()
            .overflow_y_scroll()
            .gap_4()
            .child(header)
            .child(body)
    }
}
