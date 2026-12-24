//! Desplazamiento para quien no puede usar la rueda del ratón: listas acotadas con barra lateral y el
//! desplazamiento automático con el botón central, como en un navegador.

use gpui_kit::component::{ActiveTheme as _, scroll::ScrollableElement as _};
use gpui_kit::{
    AnyElement, Context, DispatchPhase, Div, ElementId, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, PlatformInput, Point, Render, ScrollDelta,
    ScrollEvent, ScrollHandle, Styled, Task, Window, anchored, canvas, deferred, div, point,
    prelude::*, px,
};
use std::time::Duration;

/// Distancia al punto de anclaje dentro de la cual no se desplaza nada.
const DEAD_ZONE: f32 = 8.0;
/// Parte de la distancia que se avanza en cada paso.
const SPEED: f32 = 0.12;
const MAX_STEP: f32 = 60.0;
const TICK: Duration = Duration::from_millis(16);
const MARKER: f32 = 16.0;

/// Lista de alto máximo `max_height` con su barra lateral.
pub(crate) fn bounded(
    id: impl Into<ElementId>,
    max_height: f32,
    handle: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    div()
        .relative()
        .w_full()
        .child(
            div()
                .id(id)
                .max_h(px(max_height))
                .overflow_y_scroll()
                .track_scroll(handle)
                .pr_3()
                .child(content),
        )
        .vertical_scrollbar(handle)
}

/// Píxeles que se avanzan en un paso con el ratón a `distance` del punto de anclaje.
fn step(distance: f32) -> f32 {
    let beyond = distance.abs() - DEAD_ZONE;
    if beyond <= 0.0 {
        return 0.0;
    }
    (beyond * SPEED).min(MAX_STEP).copysign(distance)
}

/// Capa de una ventana que desplaza lo que haya bajo el punto donde se pulsó el botón central. Sirve
/// manteniéndolo pulsado y arrastrando, o con un clic para empezar y otro para terminar.
#[derive(Default)]
pub(crate) struct MiddleScroll {
    origin: Option<Point<Pixels>>,
    pointer: Point<Pixels>,
    dragged: bool,
    task: Option<Task<()>>,
}

impl MiddleScroll {
    fn start(&mut self, origin: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.origin = Some(origin);
        self.pointer = origin;
        self.dragged = false;
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let Ok(event) = this.update(cx, |this, _| this.wheel()) else {
                    break;
                };
                let Some(event) = event else { continue };
                if cx
                    .update(|window, cx| {
                        window.dispatch_event(PlatformInput::Scroll(event), cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.origin = None;
        self.task = None;
        cx.notify();
    }

    /// La rueda que equivale a la posición actual del ratón, en el eje que más se haya movido.
    fn wheel(&self) -> Option<ScrollEvent> {
        let origin = self.origin?;
        let dx = f32::from(self.pointer.x - origin.x);
        let dy = f32::from(self.pointer.y - origin.y);
        let (x, y) = if dx.abs() > dy.abs() {
            (step(dx), 0.0)
        } else {
            (0.0, step(dy))
        };
        (x != 0.0 || y != 0.0).then(|| ScrollEvent {
            position: origin,
            delta: ScrollDelta::Pixels(point(px(-x), px(-y))),
            ..ScrollEvent::default()
        })
    }
}

impl Render for MiddleScroll {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        // Se escucha en la fase de captura, para que valga también encima de diálogos y paneles.
        let listeners = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let down = this.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    down.update(cx, |layer, cx| {
                        if layer.origin.is_some() {
                            layer.stop(cx);
                        } else if event.button == MouseButton::Middle {
                            layer.start(event.position, window, cx);
                        } else {
                            return;
                        }
                        cx.stop_propagation();
                    });
                });
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    moved.update(cx, |layer, _| {
                        if let Some(origin) = layer.origin {
                            layer.pointer = event.position;
                            let dx = f32::from(event.position.x - origin.x);
                            let dy = f32::from(event.position.y - origin.y);
                            layer.dragged |= dx.abs().max(dy.abs()) > DEAD_ZONE;
                        }
                    });
                });
                let up = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Middle {
                        return;
                    }
                    up.update(cx, |layer, cx| {
                        if layer.origin.is_some() && layer.dragged {
                            layer.stop(cx);
                        }
                    });
                });
            },
        );
        let marker: Option<AnyElement> = self.origin.map(|origin| {
            deferred(
                anchored()
                    .position(point(
                        origin.x - px(MARKER / 2.0),
                        origin.y - px(MARKER / 2.0),
                    ))
                    .child(
                        div()
                            .size(px(MARKER))
                            .rounded_full()
                            .border_2()
                            .border_color(cx.theme().primary)
                            .bg(cx.theme().background.opacity(0.7)),
                    ),
            )
            .into_any_element()
        });
        div().absolute().child(listeners.size_0()).children(marker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_desplazamiento_respeta_la_zona_muerta_el_sentido_y_el_tope() {
        assert_eq!(step(0.0), 0.0);
        assert_eq!(step(-DEAD_ZONE), 0.0);
        assert!(step(50.0) > 0.0);
        assert_eq!(step(-50.0), -step(50.0));
        assert_eq!(step(10_000.0), MAX_STEP);
    }
}
