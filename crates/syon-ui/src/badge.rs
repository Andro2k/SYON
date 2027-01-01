//! Un icono pequeño con su texto al pasar el ratón y como etiqueta de accesibilidad. Lo usan la barra de estado y las
//! cabeceras del chat.

use gpui_kit::component::{Icon, tooltip::Tooltip};
use gpui_kit::{
    ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

/// `icon` teñido de `tint`; `tip` sale al pasar el ratón y se anuncia como etiqueta. `id` debe ser distinto para cada
/// icono de la pantalla.
pub(crate) fn icon_badge(
    id: impl Into<ElementId>,
    icon: Icon,
    tint: Hsla,
    tip: impl Into<SharedString>,
) -> impl IntoElement {
    let tip: SharedString = tip.into();
    let shown = tip.clone();
    div()
        .id(id)
        .flex()
        .items_center()
        .aria_label(tip)
        .tooltip(move |window, cx| Tooltip::new(shown.clone()).build(window, cx))
        .child(icon.text_color(tint))
}

/// Como [`icon_badge`], pero en una ficha rellena de `background`, que se distingue mejor en el chat.
pub(crate) fn solid_badge(
    id: impl Into<ElementId>,
    icon: Icon,
    background: Hsla,
    tint: Hsla,
    tip: impl Into<SharedString>,
) -> impl IntoElement {
    let tip: SharedString = tip.into();
    let shown = tip.clone();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.0))
        .rounded(px(4.0))
        .bg(background)
        .aria_label(tip)
        .tooltip(move |window, cx| Tooltip::new(shown.clone()).build(window, cx))
        .child(icon.text_color(tint))
}
