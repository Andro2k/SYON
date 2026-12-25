//! Centro de notificaciones: la ventanita que abre la campana, con el historial de avisos de la sesión, un botón para
//! quitar cada uno y otro para vaciarlos todos. Solo dibuja `UiState::toasts` y le manda borrar; los avisos los guarda
//! `ToastQueue`.

use crate::{i18n::t, models::UiState, notification_log::Age, scroll::bounded, toasts::ToastLevel};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, ParentElement, Render, ScrollHandle, SharedString, Styled,
    Subscription, Window, div, px,
};

/// Ancho de la ventanita y de los avisos emergentes, para que queden alineados.
pub(crate) const PANEL_WIDTH: f32 = 384.0;
/// Alto máximo de la lista; con más avisos se desplaza.
const LIST_MAX_HEIGHT: f32 = 400.0;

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

/// El contenido de la ventanita de notificaciones.
pub(crate) struct NotificationsView {
    state: Entity<UiState>,
    scroll: ScrollHandle,
    _observe: Subscription,
}

impl NotificationsView {
    pub(crate) fn new(state: Entity<UiState>, cx: &mut Context<Self>) -> Self {
        // Se redibuja con cada cambio del modelo: un aviso nuevo aparece con la ventanita abierta.
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            scroll: ScrollHandle::new(),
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
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .font_semibold()
                    .child(SharedString::from(t!("notifications-title"))),
            )
            .child(
                Button::new("notifications-clear")
                    .small()
                    .label(t!("notifications-clear"))
                    .disabled(empty)
                    .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
            );
        let body = if empty {
            v_flex()
                .items_center()
                .gap_2()
                .py_6()
                .text_color(muted)
                .child(Icon::new(IconName::Inbox).size_6())
                .child(
                    div()
                        .text_sm()
                        .child(SharedString::from(t!("notifications-empty-title"))),
                )
                .into_any_element()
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
                        .items_start()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(border)
                        .child(div().flex_none().text_color(tint).child(Icon::new(glyph)))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_sm()
                                .child(div().font_semibold().child(SharedString::from(row.title)))
                                .child(div().child(SharedString::from(row.message)))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(SharedString::from(row.age)),
                                ),
                        )
                        .child(
                            Button::new(("notification-dismiss", index))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .accessibility_label(t!("notifications-dismiss"))
                                .on_click(cx.listener(move |this, _, _, cx| this.dismiss(id, cx))),
                        ),
                );
            }
            bounded("notifications-list", LIST_MAX_HEIGHT, &self.scroll, list).into_any_element()
        };
        v_flex().w_full().gap_3().child(header).child(body)
    }
}
