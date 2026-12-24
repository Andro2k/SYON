//! Arranque de la interfaz: es el único sitio que abre la aplicación y la ventana de GPUI Kit.

use crate::i18n::t;
use crate::views::chat::popout;
use crate::{
    appearance,
    bridge::{EngineBridge, Signal, gpui_point},
    models::UiState,
    shell::{Shell, Wiring},
    tray::{Tray, TrayAction},
    views::settings::AppInfo,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Theme, WindowExt as _, button::ButtonVariant,
};
use gpui_kit::{
    App, AppContext as _, Bounds, SharedString, Styled as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};
use syon_engine::{Engine, PlatformCredentials};

pub(crate) const WINDOW_TITLE: &str = "SYON";
const INITIAL_WIDTH: f32 = 1200.0;
const INITIAL_HEIGHT: f32 = 800.0;
const MIN_WIDTH: f32 = 800.0;
const MIN_HEIGHT: f32 = 600.0;
/// Cada cuánto se atiende lo pedido desde el icono de la bandeja.
const TRAY_POLL: Duration = Duration::from_millis(200);

/// Abre la ventana de SYON con el engine dado y no vuelve hasta que se cierra la última ventana. `credentials` son las
/// credenciales de la aplicación de cada plataforma, ya resueltas por el binario, para iniciar sesión desde la ventana.
pub fn run(engine: Engine, credentials: PlatformCredentials, version: &'static str) {
    gpui_kit::application()
        .with_assets(crate::assets::AppAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            crate::i18n::init();
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            // Las rutas de la aplicación y la carpeta de temas (junto a `settings.toml`) hay que tomarlas antes de
            // entregar el engine al puente.
            let info = AppInfo {
                paths: engine.paths().clone(),
                version,
            };
            appearance::watch_themes(engine.paths().config_dir().join("themes"), cx);
            let signal = Arc::new(Signal::new());
            let (bridge, receiver, settings) = match EngineBridge::start(engine, signal.clone()) {
                Ok(started) => started,
                Err(error) => {
                    eprintln!("No se pudo arrancar el puente con el engine: {error}");
                    cx.quit();
                    return;
                }
            };
            let ui = settings.ui.clone();
            // Lo que quedó conectado la última vez se reconecta al abrir (ADR-0045).
            let reconnect = settings.kick.enabled || settings.twitch.enabled;
            let state = cx.new(|_| UiState::new(settings));
            let pump = gpui_point::attach(cx, &state, receiver, signal);
            let wiring = Wiring {
                bridge: Rc::new(bridge),
                state,
                pump,
                credentials,
                info,
            };
            if reconnect
                && let Err(error) = wiring.bridge.start_platforms(wiring.credentials.clone())
            {
                log::warn!("conexiones: no se pudo lanzar la reconexión automática: {error}");
            }
            // La búsqueda de versiones nuevas del arranque se puede desactivar en Ajustes (diseño 020, D3).
            if ui.check_updates
                && let Err(error) = wiring
                    .bridge
                    .check_update_on_start(version, ui.auto_install_updates)
            {
                log::warn!("actualizaciones: no se pudo lanzar la búsqueda del arranque: {error}");
            }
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
            let open_task = gpui_kit::open_window(options, cx, move |window, cx| {
                // El tema, el idioma y el segundo plano salen de `[ui]`; por defecto el tema sigue al del sistema (D6).
                appearance::apply(&ui, Some(&mut *window), cx);
                // En Linux el tema real llega después de abrir la ventana, desde el portal del escritorio; sin observarlo
                // se queda en claro. También sigue los cambios hechos con la aplicación en marcha, pero solo si no se
                // eligió un tema concreto.
                window
                    .observe_window_appearance(|window, cx| {
                        if appearance::follows_system_theme(cx) {
                            Theme::sync_system_appearance(Some(window), cx);
                        }
                    })
                    .detach();
                window.on_window_should_close(cx, confirm_exit);
                cx.new(|cx| Shell::new(wiring, window, cx))
            });
            // La bandeja se suelta al salir: si no, Windows deja el icono hasta pasar el ratón por encima.
            let tray = Rc::new(RefCell::new(None));
            let tray_on_quit = Rc::clone(&tray);
            cx.on_app_quit(move |_| {
                tray_on_quit.borrow_mut().take();
                async {}
            })
            .detach();
            cx.spawn(async move |cx| {
                let window = match open_task.await {
                    Ok((window, _)) => window,
                    Err(error) => {
                        eprintln!("No se pudo abrir la ventana de SYON: {error}");
                        cx.update(|cx| cx.quit());
                        return;
                    }
                };
                match Tray::new(WINDOW_TITLE, &t!("app-tray-open"), &t!("app-tray-quit")) {
                    Ok(Some(created)) => *tray.borrow_mut() = Some(created),
                    Ok(None) => return,
                    Err(error) => {
                        log::warn!("interfaz: no se pudo crear el icono de la bandeja: {error}");
                        return;
                    }
                }
                loop {
                    cx.background_executor().timer(TRAY_POLL).await;
                    let action = tray.borrow().as_ref().and_then(Tray::poll);
                    let Some(action) = action else { continue };
                    let handled = window.update(cx, |_, window, cx| {
                        cx.activate(true);
                        window.activate_window();
                        if action == TrayAction::Quit {
                            ask_to_quit(window, cx);
                        }
                    });
                    if handled.is_err() {
                        break;
                    }
                }
            })
            .detach();
        });
}

/// Se llama cuando se pide cerrar la ventana y devuelve `false` para que la ventana siga abierta. Con el segundo plano
/// activado la minimiza y SYON sigue funcionando; si no, pide confirmar la salida.
pub(crate) fn confirm_exit(window: &mut Window, cx: &mut App) -> bool {
    if appearance::keeps_in_background(cx) {
        window.minimize_window();
    } else {
        ask_to_quit(window, cx);
    }
    false
}

/// Abre un aviso con icono para confirmar la salida. Solo al confirmar se cierra la ventana, y al cerrarse la última
/// ventana termina la aplicación.
pub(crate) fn ask_to_quit(window: &mut Window, cx: &mut App) {
    // Pedir salir con el aviso ya abierto no apila otro.
    if !window.has_active_dialog(cx) {
        window.open_alert_dialog(cx, |alert, _, cx| {
            alert
                .icon(
                    Icon::new(IconName::TriangleAlert)
                        .size_8()
                        .text_color(cx.theme().warning),
                )
                .title(t!("app-quit-title"))
                .description(t!("app-quit-description"))
                .confirm()
                .ok_text(t!("app-quit-confirm"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(t!("app-quit-cancel"))
                .on_ok(|_, window, cx| {
                    popout::close(cx);
                    window.remove_window();
                    true
                })
        });
    }
}
