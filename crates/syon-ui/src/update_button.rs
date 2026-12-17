//! Botón de la esquina de la barra superior: aparece cuando hay una versión nueva y la instala al pulsarlo.

use crate::i18n::t;
use crate::{
    bridge::EngineBridge,
    models::{UiState, UpdateState},
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
};
use gpui_kit::{Context, Entity, IntoElement, Render, Styled as _, Subscription, Window, div};
use std::rc::Rc;
use syon_app::UpdateStatus;

/// Vista del botón: no ocupa nada mientras no haya nada que instalar.
pub(crate) struct UpdateButton {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    _observe: Subscription,
}

impl UpdateButton {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            _observe: observe,
        }
    }
}

impl Render for UpdateButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.state.read(cx).update.clone() {
            UpdateState::Done(UpdateStatus::Available(release)) => {
                let (bridge, version, page) =
                    (Rc::clone(&self.bridge), release.version, release.page);
                Button::new("update-available")
                    .primary()
                    .small()
                    .icon(IconName::Download)
                    .label(t!("update-button", version = version.to_string()))
                    .on_click(move |_, _, cx| {
                        // Solo en Windows hay instalador; en el resto se abre la página de la versión.
                        if cfg!(windows) {
                            if let Err(error) = bridge.install_update(version) {
                                log::warn!("actualizaciones: no se pudo instalar: {error}");
                            }
                        } else {
                            cx.open_url(&page);
                        }
                    })
                    .into_any_element()
            }
            UpdateState::Downloading => Button::new("update-working")
                .small()
                .icon(IconName::Download)
                .label(t!("update-working"))
                .disabled(true)
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }
}
