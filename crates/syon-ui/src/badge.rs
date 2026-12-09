//! Un icono pequeño con su texto al pasar el ratón y como etiqueta de accesibilidad. Lo usan la barra de estado y las
//! cabeceras del chat.

use gpui_kit::component::{Icon, tooltip::Tooltip};
use gpui_kit::{
    ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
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
