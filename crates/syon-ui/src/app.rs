//! Arranque de la interfaz: es el único sitio que abre la aplicación y la ventana de GPUI Kit.

use gpui_kit::{
    App, Context, IntoElement, Render, SharedString, TitlebarOptions, Window, WindowOptions, div,
    prelude::*,
};
use syon_engine::Engine;

/// Título de la ventana principal.
const WINDOW_TITLE: &str = "SYON";

/// Vista raíz. Guarda el engine mientras la ventana siga abierta; al cerrarla, el engine se detiene.
struct MainView {
    _engine: Engine,
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

/// Abre la ventana de SYON con el engine dado y no vuelve hasta que se cierra la última ventana.
pub fn run(engine: Engine) {
    gpui_kit::application().run(move |cx: &mut App| {
        gpui_kit::init(cx);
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
        if let Err(error) = gpui_kit::open_window(options, cx, |_, cx| {
            cx.new(|_| MainView { _engine: engine })
        }) {
            eprintln!("No se pudo abrir la ventana de SYON: {error}");
            cx.quit();
        }
    });
}
