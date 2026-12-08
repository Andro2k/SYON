//! Arranque de la interfaz: es el único sitio que abre la aplicación y la ventana de GPUI Kit.

use crate::{
    bridge::{EngineBridge, Signal, gpui_point},
    models::UiState,
    shell::{Shell, Wiring},
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Theme, WindowExt as _, button::ButtonVariant,
};
use gpui_kit::{
    App, AppContext as _, Bounds, SharedString, Styled as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};
use rust_i18n::t;
use std::{rc::Rc, sync::Arc};
use syon_engine::{Engine, PlatformCredentials};

pub(crate) const WINDOW_TITLE: &str = "SYON";
const INITIAL_WIDTH: f32 = 1200.0;
const INITIAL_HEIGHT: f32 = 800.0;
const MIN_WIDTH: f32 = 800.0;
const MIN_HEIGHT: f32 = 600.0;

/// Abre la ventana de SYON con el engine dado y no vuelve hasta que se cierra la última ventana. `credentials` son las
/// credenciales de la aplicación de cada plataforma, ya resueltas por el binario, para iniciar sesión desde la ventana.
pub fn run(engine: Engine, credentials: PlatformCredentials) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            crate::i18n::init();
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let signal = Arc::new(Signal::new());
            let (bridge, receiver, settings) = match EngineBridge::start(engine, signal.clone()) {
                Ok(started) => started,
                Err(error) => {
                    eprintln!("No se pudo arrancar el puente con el engine: {error}");
                    cx.quit();
                    return;
                }
            };
            let state = cx.new(|_| UiState::new(settings));
            let pump = gpui_point::attach(cx, &state, receiver, signal);
            let wiring = Wiring {
                bridge: Rc::new(bridge),
                state,
                pump,
                credentials,
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)),
                    cx,
                ))),
                window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from(WINDOW_TITLE)),
                    ..TitlebarOptions::default()
                }),
                ..WindowOptions::default()
            };
            if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
                // D6: el tema sigue al del sistema.
                Theme::sync_system_appearance(Some(&mut *window), cx);
                // En Linux el tema real llega después de abrir la ventana, desde el portal del escritorio; sin observarlo
                // se queda en claro. También sigue los cambios hechos con la aplicación en marcha.
                window
                    .observe_window_appearance(|window, cx| {
                        Theme::sync_system_appearance(Some(window), cx);
                    })
                    .detach();
                window.on_window_should_close(cx, confirm_exit);
                cx.new(|cx| Shell::new(wiring, window, cx))
            }) {
                eprintln!("No se pudo abrir la ventana de SYON: {error}");
                cx.quit();
            }
        });
}

/// Se llama cuando se pide cerrar la ventana: abre un aviso con icono y devuelve `false` para que la ventana siga
/// abierta. Solo al confirmar se cierra, y al cerrarse la última ventana termina la aplicación.
pub(crate) fn confirm_exit(window: &mut Window, cx: &mut App) -> bool {
    // Pedir cerrar con el aviso ya abierto no apila otro.
    if !window.has_active_dialog(cx) {
        window.open_alert_dialog(cx, |alert, _, cx| {
            alert
                .icon(
                    Icon::new(IconName::TriangleAlert)
                        .size_8()
                        .text_color(cx.theme().warning),
                )
                .title(t!("app.quit_title").into_owned())
                .description(t!("app.quit_description").into_owned())
                .confirm()
                .ok_text(t!("app.quit_confirm").into_owned())
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("app.quit_cancel").into_owned())
                .on_ok(|_, window, _| {
                    window.remove_window();
                    true
                })
        });
    }
    false
}
