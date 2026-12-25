//! Selector del dispositivo de salida de un audio.

use std::rc::Rc;

use gpui_kit::component::{
    IconName, Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui_kit::{IntoElement, SharedString};

use crate::i18n::t;

/// Botón que despliega los dispositivos conectados en ese momento. `current` vacío es el predeterminado; `save` recibe
/// el nombre elegido.
pub(crate) fn output_device_picker(
    id: &'static str,
    current: String,
    save: impl Fn(String) + 'static,
) -> impl IntoElement {
    let label = if current.is_empty() {
        SharedString::from(t!("audio-output-default"))
    } else {
        SharedString::from(current.clone())
    };
    let save = Rc::new(save);
    Button::new(id)
        .outline()
        .small()
        .icon(IconName::ChevronDown)
        .label(label)
        .dropdown_menu(move |menu, _, _| {
            let choices = std::iter::once(String::new()).chain(syon_engine::audio_output_devices());
            choices.fold(menu, |menu, name| {
                let save = Rc::clone(&save);
                let title = if name.is_empty() {
                    SharedString::from(t!("audio-output-default"))
                } else {
                    SharedString::from(name.clone())
                };
                menu.item(
                    PopupMenuItem::new(title)
                        .checked(current == name)
                        .on_click(move |_, _, _| save(name.clone())),
                )
            })
        })
}
