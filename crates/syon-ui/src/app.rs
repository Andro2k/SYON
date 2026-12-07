//! Arranque de la interfaz: es el único sitio que abre la aplicación y la ventana de GPUI Kit.

use crate::spike::{SpikeView, load_meslo};
use gpui_kit::{App, AppContext as _, SharedString, TitlebarOptions, WindowOptions};
use syon_engine::Engine;

/// Título de la ventana principal.
const WINDOW_TITLE: &str = "SYON";

/// Abre la ventana de SYON con el engine dado y no vuelve hasta que se cierra la última ventana.
pub fn run(engine: Engine) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let font_status = load_meslo(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from(WINDOW_TITLE)),
                    ..TitlebarOptions::default()
                }),
                ..WindowOptions::default()
            };
            if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| SpikeView::new(engine, font_status, window, cx))
            }) {
                eprintln!("No se pudo abrir la ventana de SYON: {error}");
                cx.quit();
            }
        });
}
