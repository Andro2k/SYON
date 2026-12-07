//! Arranque de la interfaz: es el único sitio que abre la aplicación y la ventana de GPUI Kit.

use crate::{
    bridge::{EngineBridge, Signal, gpui_point},
    models::UiState,
    shell::{Shell, Wiring},
};
use gpui_kit::component::Theme;
use gpui_kit::{
    App, AppContext as _, Bounds, SharedString, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use std::{rc::Rc, sync::Arc};
use syon_engine::{Engine, PlatformCredentials};

const WINDOW_TITLE: &str = "SYON";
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
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let overlay_url = engine.overlay_addr().map(|addr| format!("http://{addr}/"));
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
                overlay_url,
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
                cx.new(|cx| Shell::new(wiring, window, cx))
            }) {
                eprintln!("No se pudo abrir la ventana de SYON: {error}");
                cx.quit();
            }
        });
}
