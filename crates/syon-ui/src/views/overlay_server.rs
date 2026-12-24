//! El servidor de overlays en Ajustes: encenderlo, su puerto y el token de las direcciones. El engine lo
//! arranca con SYON, así que los tres cambios se aplican al reiniciar.

use crate::bridge::EngineBridge;
use crate::confirm;
use crate::i18n::t;
use crate::models::UiState;
use crate::views::settings::{ACTION_BUTTON_WIDTH, divided};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::{
    Sizable as _, WindowExt as _,
    button::Button,
    h_flex,
    input::{Input, InputState},
    setting::{SettingField, SettingGroup, SettingItem},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, ParentElement, SharedString, Styled, Subscription,
    Window, div, px,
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
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let view = view.clone();
            confirm::destructive(alert, Icon::new(CatalogIcon::RefreshCw), cx)
                .title(t!("overlay-server-token-title"))
                .description(t!("overlay-server-token-description"))
                .ok_text(t!("overlay-server-token"))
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

    /// Añade a `group` una fila por control (encendido, puerto y token) y, si lo hay, el aviso al pie.
    pub(crate) fn rows(panel: &Entity<Self>, group: SettingGroup, cx: &App) -> SettingGroup {
        let enabled = SettingItem::new(
            t!("overlay-server-item"),
            SettingField::switch(
                {
                    let panel = panel.clone();
                    move |cx: &App| {
                        let state = panel.read(cx).state.read(cx);
                        state.settings.settings.overlay.enabled
                    }
                },
                {
                    let panel = panel.clone();
                    move |value: bool, cx: &mut App| {
                        panel.update(cx, |this, cx| {
                            this.save(|overlay| overlay.enabled = value, cx);
                        });
                    }
                },
            ),
        );
        let port = SettingItem::new(
            t!("overlay-server-port"),
            SettingField::render({
                let panel = panel.clone();
                move |_, _, cx| {
                    let input = Input::new(&panel.read(cx).port);
                    let panel = panel.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(100.0)).child(input))
                        .child(
                            Button::new("overlay-server-port-save")
                                .small()
                                .w(px(ACTION_BUTTON_WIDTH))
                                .label(t!("overlay-server-save"))
                                .on_click(move |_, _, cx| {
                                    panel.update(cx, |this, cx| this.save_port(cx));
                                }),
                        )
                }
            }),
        );
        let token = SettingItem::new(
            t!("overlay-server-token-row"),
            SettingField::render({
                let panel = panel.clone();
                move |_, _, _| {
                    let panel = panel.clone();
                    Button::new("overlay-server-token")
                        .small()
                        .w(px(ACTION_BUTTON_WIDTH))
                        .label(t!("overlay-server-token"))
                        .on_click(move |_, window, cx| {
                            panel.update(cx, |this, cx| this.confirm_token(window, cx));
                        })
                }
            }),
        )
        .description(t!("overlay-server-token-row-description"));
        let group = group.items(divided([enabled, port, token]));
        match panel.read(cx).notice.clone() {
            Some(notice) => {
                let notice = SharedString::from(notice);
                group.footer(move |_, _| div().child(notice.clone()))
            }
            None => group,
        }
    }
}
