//! El aspecto común de los diálogos que confirman una acción sin vuelta atrás: icono destacado, centrado y con el botón
//! de confirmar en rojo. Cada pantalla pone su título, su explicación, sus botones y lo que se hace al aceptar.

use gpui_kit::component::{ActiveTheme as _, Icon, button::ButtonVariant, dialog::AlertDialog};
use gpui_kit::{App, ParentElement as _, Styled as _, div, px};

/// Ancho de los diálogos de confirmación.
const WIDTH: f32 = 440.0;

/// Viste `alert` como confirmación de una acción destructiva, con `icon` sobre un círculo del color de peligro.
pub(crate) fn destructive(alert: AlertDialog, icon: Icon, cx: &App) -> AlertDialog {
    let danger = cx.theme().danger;
    let badge = div()
        .flex_none()
        .size(px(40.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(danger.opacity(0.15))
        .child(icon.size_5().text_color(danger));
    alert
        .icon(badge)
        .width(px(WIDTH))
        .centered()
        .confirm()
        .ok_variant(ButtonVariant::Danger)
}
