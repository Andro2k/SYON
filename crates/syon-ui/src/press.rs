//! Animación al pulsar un botón: mientras se mantiene pulsado baja un poco y se atenúa, y al soltar vuelve.
//!
//! GPUI no escala un `div`, así que el efecto es de desplazamiento y opacidad. El envoltorio no cambia de identidad
//! durante la animación, para que el botón no pierda el clic. La transición respeta la preferencia de movimiento
//! reducido, y un botón deshabilitado no se mueve porque detiene el evento del ratón.

use gpui_kit::base::motion::{Transition, transition};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, RenderOnce, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use std::time::Duration;

/// Lo que tarda en bajar y en volver.
const DURATION: Duration = Duration::from_millis(90);
/// Píxeles que baja el botón pulsado.
const SINK: f32 = 2.0;
/// Opacidad que pierde el botón pulsado.
const DIM: f32 = 0.2;

/// Un botón envuelto con la animación de pulsación; se crea con [`pressable`].
#[derive(IntoElement)]
pub(crate) struct Pressable {
    id: ElementId,
    button: AnyElement,
    full_width: bool,
}

/// Envuelve `button` con la animación. `id` debe ser distinto para cada botón de la pantalla.
pub(crate) fn pressable(id: impl Into<ElementId>, button: impl IntoElement) -> Pressable {
    Pressable {
        id: id.into(),
        button: button.into_any_element(),
        full_width: false,
    }
}

/// Como [`pressable`], pero el envoltorio ocupa todo el ancho, para botones en una lista vertical.
pub(crate) fn pressable_block(id: impl Into<ElementId>, button: impl IntoElement) -> Pressable {
    Pressable {
        full_width: true,
        ..pressable(id, button)
    }
}

impl RenderOnce for Pressable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let held = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let target: f32 = if *held.read(cx) { 1.0 } else { 0.0 };
        let amount = transition(
            (self.id, "press"),
            target,
            Transition::new(DURATION),
            window,
            cx,
        );
        let (down, up) = (held.clone(), held.clone());
        div()
            .flex()
            .flex_shrink_0()
            .when(self.full_width, |this| this.w_full())
            .relative()
            .top(px(SINK * amount))
            .opacity(1.0 - DIM * amount)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                set_held(&down, true, cx);
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| set_held(&up, false, cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                set_held(&held, false, cx);
            })
            .child(self.button)
    }
}

fn set_held(held: &Entity<bool>, value: bool, cx: &mut App) {
    held.update(cx, |held, cx| {
        if *held != value {
            *held = value;
            cx.notify();
        }
    });
}
