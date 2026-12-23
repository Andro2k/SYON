//! El servidor de overlays en Ajustes: encenderlo, su puerto y el token de las direcciones. El engine lo
//! arranca con SYON, así que los tres cambios se aplican al reiniciar.

use crate::bridge::EngineBridge;
use crate::i18n::t;
use crate::models::UiState;
use gpui_kit::component::{
    ActiveTheme, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariant},
    h_flex,
    input::{Input, InputState},
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::OverlaySettings;

/// Controles del servidor de overlays.
pub(crate) struct OverlayServerPanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    port: Entity<InputState>,
    /// Lo último que se pidió o falló, para decirlo bajo los controles.
    notice: Option<String>,
    _observe: Subscription,
}

impl OverlayServerPanel {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved = state.read(cx).settings.settings.overlay.port.to_string();
        let port = cx.new(|cx| InputState::new(window, cx));
        port.update(cx, |input, cx| input.set_value(saved, window, cx));
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            port,
            notice: None,
            _observe: observe,
        }
    }

    fn save(&mut self, edit: impl FnOnce(&mut OverlaySettings), cx: &mut Context<Self>) {
        let mut overlay = self.state.read(cx).settings.settings.overlay.clone();
        edit(&mut overlay);
        let result = self.bridge.save_overlay(overlay);
        self.note(result, cx);
    }

    fn save_port(&mut self, cx: &mut Context<Self>) {
        match self.port.read(cx).value().trim().parse::<u16>() {
            Ok(port) if port > 0 => self.save(|overlay| overlay.port = port, cx),
            _ => {
                self.notice = Some(t!("overlay-server-bad-port"));
                cx.notify();
            }
        }
    }

    fn note(&mut self, result: std::io::Result<()>, cx: &mut Context<Self>) {
        self.notice = Some(match result {
            Ok(()) => t!("overlay-server-restart"),
            Err(error) => error.to_string(),
        });
        cx.notify();
    }

    /// Pregunta antes de cambiar el token: las direcciones pegadas en OBS dejan de servir.
    fn confirm_token(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let view = view.clone();
            alert
                .title(t!("overlay-server-token-title"))
                .description(t!("overlay-server-token-description"))
                .confirm()
                .ok_text(t!("overlay-server-token"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("overlay-server-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let result = this.bridge.regenerate_overlay_token();
                        this.note(result, cx);
                    });
                    true
                })
        });
    }
}

impl Render for OverlayServerPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let enabled = self.state.read(cx).settings.settings.overlay.enabled;
        v_flex()
            .gap_2()
            .items_end()
            .child(
                Switch::new("overlay-server-enabled")
                    .label(t!("overlay-server-enabled"))
                    .checked(enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.save(|overlay| overlay.enabled = checked, cx);
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().child(t!("overlay-server-port")))
                    .child(div().w(px(100.0)).child(Input::new(&self.port)))
                    .child(
                        Button::new("overlay-server-port-save")
                            .small()
                            .label(t!("overlay-server-save"))
                            .on_click(cx.listener(|this, _, _, cx| this.save_port(cx))),
                    ),
            )
            .child(
                Button::new("overlay-server-token")
                    .small()
                    .label(t!("overlay-server-token"))
                    .on_click(cx.listener(|this, _, window, cx| this.confirm_token(window, cx))),
            )
            .when_some(self.notice.clone(), |this, notice| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(SharedString::from(notice)),
                )
            })
    }
}
