//! La conexión con OBS en Ajustes → Conexiones (diseño 032): encenderla, su puerto y su contraseña.

use crate::bridge::EngineBridge;
use crate::i18n::t;
use crate::models::UiState;
use crate::views::settings::{ACTION_BUTTON_WIDTH, divided};
use gpui_kit::component::{
    Sizable as _,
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
use syon_app::{ObsSettings, ObsStatus};

/// Controles de la conexión con OBS.
pub(crate) struct ObsPanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    saved: ObsSettings,
    port: Entity<InputState>,
    password: Entity<InputState>,
    /// Lo que falló al guardar, para decirlo bajo los controles.
    problem: Option<String>,
    _observe: Subscription,
}

impl ObsPanel {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved = bridge.obs_settings().unwrap_or_default();
        let port = cx.new(|cx| InputState::new(window, cx));
        port.update(cx, |input, cx| {
            input.set_value(saved.port.to_string(), window, cx)
        });
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        password.update(cx, |input, cx| {
            input.set_value(saved.password.clone(), window, cx)
        });
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            saved,
            port,
            password,
            problem: None,
            _observe: observe,
        }
    }

    /// Guarda el puerto y la contraseña escritos, con la conexión encendida o apagada.
    fn save(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let Some(port) = self
            .port
            .read(cx)
            .value()
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 0)
        else {
            self.problem = Some(t!("overlay-server-bad-port"));
            cx.notify();
            return;
        };
        let settings = ObsSettings {
            enabled,
            port,
            password: self.password.read(cx).value().to_string(),
        };
        self.problem = self
            .bridge
            .save_obs(settings.clone())
            .err()
            .map(|error| error.to_string());
        if self.problem.is_none() {
            self.saved = settings;
        }
        cx.notify();
    }

    fn status_text(&self, cx: &App) -> String {
        match self.state.read(cx).obs {
            ObsStatus::Off => t!("obs-status-off"),
            ObsStatus::Waiting => t!("obs-status-waiting"),
            ObsStatus::BadPassword => t!("obs-status-bad-password"),
            ObsStatus::Connected { refreshed } => {
                t!("obs-status-connected", count = refreshed)
            }
        }
    }

    /// Añade a `group` una fila por control y, al pie, cómo va la conexión.
    pub(crate) fn rows(panel: &Entity<Self>, group: SettingGroup, cx: &App) -> SettingGroup {
        let enabled = SettingItem::new(
            t!("obs-enabled"),
            SettingField::switch(
                {
                    let panel = panel.clone();
                    move |cx: &App| panel.read(cx).saved.enabled
                },
                {
                    let panel = panel.clone();
                    move |value: bool, cx: &mut App| {
                        panel.update(cx, |this, cx| this.save(value, cx));
                    }
                },
            ),
        );
        let port = SettingItem::new(
            t!("obs-port"),
            SettingField::render({
                let panel = panel.clone();
                move |_, _, cx| div().w(px(100.0)).child(Input::new(&panel.read(cx).port))
            }),
        );
        let password = SettingItem::new(
            t!("obs-password"),
            SettingField::render({
                let panel = panel.clone();
                move |_, _, cx| {
                    let input = Input::new(&panel.read(cx).password).mask_toggle();
                    let panel = panel.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(200.0)).child(input))
                        .child(
                            Button::new("obs-save")
                                .small()
                                .w(px(ACTION_BUTTON_WIDTH))
                                .label(t!("overlay-server-save"))
                                .on_click(move |_, _, cx| {
                                    panel.update(cx, |this, cx| {
                                        let enabled = this.saved.enabled;
                                        this.save(enabled, cx);
                                    });
                                }),
                        )
                }
            }),
        )
        .description(t!("obs-password-description"));
        let this = panel.read(cx);
        let footer =
            SharedString::from(this.problem.clone().unwrap_or_else(|| this.status_text(cx)));
        group
            .items(divided([enabled, port, password]))
            .footer(move |_, _| div().child(footer.clone()))
    }
}
