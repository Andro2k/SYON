//! Pantalla de ajustes con el componente Settings de GPUI Kit: las conexiones de las plataformas, el aspecto (tema e
//! idioma) y el comportamiento de la ventana (segundo plano). Lo que se elige se guarda en `[ui]` de `settings.toml`
//! (ADR-0044); el tema, el idioma y el segundo plano se aplican cuando el engine avisa de que los ajustes se
//! recargaron, así que el interruptor y el selector reflejan siempre lo guardado.

use crate::{
    appearance, bridge::EngineBridge, i18n::t, models::UiState, router::Destination, shell::Shell,
    views::connections::status_label,
};
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    setting::{SettingField, SettingGroup, SettingItem, SettingPage, Settings},
};
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    WeakEntity, Window, div,
};
use std::rc::Rc;
use syon_app::{ConnectionStatus, UiSettings};
use syon_domain::Platform;

/// Las plataformas que se muestran en la página de conexiones, en este orden.
const PLATFORMS: [(Platform, &str); 2] = [(Platform::Kick, "Kick"), (Platform::Twitch, "Twitch")];

/// Vista de la pantalla de ajustes.
pub(crate) struct SettingsView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    shell: WeakEntity<Shell>,
    /// Redibuja la pantalla cuando cambian los modelos (el estado de las conexiones y los ajustes recargados).
    _changes: Subscription,
}

impl SettingsView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        shell: WeakEntity<Shell>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            shell,
            _changes: changes,
        }
    }

    /// Una fila por plataforma, con su estado y un botón que lleva a la pantalla de conexiones.
    fn connections_page(&self) -> SettingPage {
        let items = PLATFORMS
            .into_iter()
            .enumerate()
            .map(|(ix, (platform, name))| {
                let state = self.state.clone();
                let shell = self.shell.clone();
                SettingItem::new(
                    name,
                    SettingField::render(move |_, _, cx| {
                        let status = state
                            .read(cx)
                            .connections
                            .get(platform)
                            .map_or(ConnectionStatus::Disconnected, |entry| entry.status);
                        let (label, _) = status_label(status);
                        let shell = shell.clone();
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(label),
                            )
                            .child(
                                Button::new(("settings-manage", ix))
                                    .small()
                                    .label(t!("settings-connections-manage"))
                                    .on_click(move |_, _, cx| {
                                        shell
                                            .update(cx, |shell, cx| {
                                                shell.select(Destination::Connections, cx);
                                            })
                                            .ok();
                                    }),
                            )
                    }),
                )
            });
        SettingPage::new(t!("settings-page-connections"))
            .icon(IconName::Network)
            .group(
                SettingGroup::new()
                    .title(t!("settings-connections-group"))
                    .description(t!("settings-connections-description"))
                    .items(items),
            )
    }

    /// El tema (los de la carpeta `themes` y el del sistema) y el idioma.
    fn appearance_page(&self, cx: &App) -> SettingPage {
        let theme = SettingItem::new(
            t!("settings-theme-title"),
            SettingField::dropdown(
                appearance::theme_choices(cx),
                {
                    let state = self.state.clone();
                    move |cx: &App| SharedString::from(ui_of(&state, cx).theme)
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: SharedString, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.theme = value.to_string());
                    }
                },
            ),
        )
        .description(t!("settings-theme-description"));
        let language = SettingItem::new(
            t!("settings-language-title"),
            SettingField::dropdown(
                appearance::language_choices(),
                {
                    let state = self.state.clone();
                    move |cx: &App| SharedString::from(ui_of(&state, cx).language)
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: SharedString, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.language = value.to_string());
                    }
                },
            ),
        )
        .description(t!("settings-language-description"));
        SettingPage::new(t!("settings-page-appearance"))
            .icon(IconName::Palette)
            .group(
                SettingGroup::new()
                    .title(t!("settings-theme-group"))
                    .item(theme),
            )
            .group(
                SettingGroup::new()
                    .title(t!("settings-language-group"))
                    .item(language),
            )
    }

    /// El segundo plano y el botón para salir de verdad.
    fn general_page(&self) -> SettingPage {
        let background = SettingItem::new(
            t!("settings-background-title"),
            SettingField::switch(
                {
                    let state = self.state.clone();
                    move |cx: &App| ui_of(&state, cx).keep_in_background
                },
                {
                    let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
                    move |value: bool, cx: &mut App| {
                        save(&state, &bridge, cx, |ui| ui.keep_in_background = value);
                    }
                },
            ),
        )
        .description(t!("settings-background-description"));
        let quit = SettingItem::new(
            t!("settings-quit-title"),
            SettingField::render(|_, _, _| {
                Button::new("settings-quit")
                    .small()
                    .danger()
                    .label(t!("settings-quit-button"))
                    .on_click(|_, window, cx| crate::app::ask_to_quit(window, cx))
            }),
        )
        .description(t!("settings-quit-description"));
        SettingPage::new(t!("settings-page-general"))
            .icon(IconName::Settings)
            .group(
                SettingGroup::new()
                    .title(t!("settings-window-group"))
                    .items([background, quit]),
            )
    }
}

/// Los ajustes de la interfaz que tiene guardados el modelo.
fn ui_of(state: &Entity<UiState>, cx: &App) -> UiSettings {
    state.read(cx).settings.settings.ui.clone()
}

/// Cambia un ajuste de la interfaz sobre lo que hay guardado y lo manda guardar; si no se puede, lo deja en el registro.
fn save(
    state: &Entity<UiState>,
    bridge: &EngineBridge,
    cx: &mut App,
    edit: impl FnOnce(&mut UiSettings),
) {
    let mut ui = ui_of(state, cx);
    edit(&mut ui);
    if let Err(error) = bridge.save_ui(ui) {
        log::warn!("ajustes: no se pudo guardar la interfaz: {error}");
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(Settings::new("syon-settings").pages([
                self.connections_page(),
                self.appearance_page(cx),
                self.general_page(),
            ]))
    }
}
