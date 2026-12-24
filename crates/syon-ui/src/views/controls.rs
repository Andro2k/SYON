//! Controles que comparten los paneles de opciones: filas de valores fijos y la ayuda bajo un título.

use gpui_kit::component::{
    Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{Context, Div, ParentElement, Styled, div, prelude::FluentBuilder as _};

/// Una fila «título + un botón por valor»; queda marcado el valor puesto, si es uno de los ofrecidos.
pub(crate) fn choice_row<V: 'static, T: Copy + PartialEq + 'static>(
    id: &'static str,
    label: String,
    options: impl IntoIterator<Item = (String, T)>,
    current: T,
    cx: &mut Context<V>,
    pick: fn(&mut V, T, &mut Context<V>),
) -> Div {
    let mut buttons = h_flex().flex_wrap().gap_1();
    for (index, (text, value)) in options.into_iter().enumerate() {
        buttons = buttons.child(
            Button::new((id, index))
                .small()
                .selected(value == current)
                .when(value == current, |button| button.primary())
                .label(text)
                .on_click(cx.listener(move |this, _, _, cx| pick(this, value, cx))),
        );
    }
    v_flex()
        .gap_1()
        .child(div().text_sm().child(label))
        .child(buttons)
}

/// Los valores numéricos de una fila, con su propio número como texto.
pub(crate) fn numbers<T: Copy + ToString>(values: &[T]) -> impl Iterator<Item = (String, T)> + '_ {
    values.iter().map(|value| (value.to_string(), *value))
}
