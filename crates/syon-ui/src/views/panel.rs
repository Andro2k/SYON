//! Marco de un widget de las rejillas del panel y de la música: la cabecera es el asa para
//! arrastrarlo y el contenido se desplaza dentro, así que el widget no cambia de tamaño con él.

use gpui_kit::MouseButton;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme, Icon, StyledExt,
    grid_layout::{GridItem, GridLayoutState, grid_drag_handle},
    v_flex,
};
use gpui_kit::{
    App, Entity, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px,
};

/// El widget `id` de `grid`, con su icono y su título en la cabecera.
pub(crate) fn panel(
    grid: &Entity<GridLayoutState>,
    id: &'static str,
    icon: IconName,
    title: String,
    content: impl IntoElement,
    cx: &App,
) -> GridItem {
    let theme = cx.theme();
    let radius = theme.radius_lg;
    let header = grid_drag_handle(grid, id)
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1p5()
        .cursor_grab()
        .child(Icon::new(icon).size_4().text_color(theme.muted_foreground))
        .child(
            div()
                .flex_1()
                .truncate()
                .font_semibold()
                .child(title.clone()),
        )
        .child(
            Icon::new(IconName::GripVertical)
                .size_4()
                .text_color(theme.muted_foreground),
        );
    GridItem::new(id)
        .drag_handle_only(true)
        .accessibility_label(title)
        .rounded(radius)
        .child(
            v_flex()
                .size_full()
                .overflow_hidden()
                .p_1()
                .gap_1()
                .rounded(radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .child(header)
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-body")))
                        // La rejilla se queda con el foco al pulsar un widget; sin parar aquí el clic, los campos
                        // de texto de dentro lo pierden en el acto. El widget se selecciona por su cabecera.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .flex_1()
                        .min_h(px(0.0))
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .child(
                            div()
                                .size_full()
                                .p_3()
                                .child(content)
                                .overflow_y_scrollbar()
                                .id(SharedString::from(format!("{id}-scroll"))),
                        ),
                ),
        )
}
