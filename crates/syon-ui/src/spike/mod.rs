//! Spike de F9 (P69, criterios 3 a 6 del ADR-0005): lista virtualizada con 10 000 mensajes sintéticos, campo de texto,
//! tipografía Meslo, iconos Lucide y apertura de la dirección de los overlays en el navegador. Es temporal: se quita al
//! decidir la puerta del spike y no forma parte de la interfaz final.

use gpui_kit::component::{
    Disableable, Icon, IconName, VirtualListScrollHandle,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputState},
    v_flex, v_virtual_list,
};
use gpui_kit::{
    App, Context, Entity, Hsla, IntoElement, ParentElement, Pixels, Render, ScrollStrategy,
    SharedString, Size, Styled, Window, div, hsla, prelude::*, px, size,
};
use std::{borrow::Cow, path::PathBuf, rc::Rc};
use syon_engine::Engine;

/// Mensajes con los que arranca la lista.
const MESSAGES: usize = 10_000;
/// Mensajes que añade el botón de ráfaga.
const BURST: usize = 1_000;
/// Alto fijo de cada fila: la lista virtual solo mide alturas.
const ROW_HEIGHT: f32 = 28.0;
/// Familia que se pide a Meslo Nerd Font (la del archivo `MesloLGSNerdFont-Regular.ttf`).
const MESLO_FAMILY: &str = "MesloLGS Nerd Font";
/// Archivo de la tipografía, que no está en el repositorio hasta revisar su licencia (diseño 016, sección 8).
const MESLO_FILE: &str = "MesloLGSNerdFont-Regular.ttf";

const AUTHORS: [&str; 8] = [
    "ana_dev",
    "Müller",
    "josé_77",
    "niño_gamer",
    "ÁngelTV",
    "xX_kick_Xx",
    "maría",
    "pingüino",
];
const TEXTS: [&str; 6] = [
    "¡Qué buena jugada!",
    "jajaja no puede ser 😂",
    "¿Alguien más escucha la canción?",
    "Pásame el cañón, por favor",
    "GG, nos vemos mañana a las 8:30",
    "Añadan la canción a la cola, ¿sí?",
];
const EMOTES: [&str; 3] = ["Kappa", "PogChamp", "LUL"];

/// Un mensaje de chat sintético, con color de autor y emotes dibujados como cajas de color.
#[derive(Clone)]
struct Message {
    author: SharedString,
    color: Hsla,
    text: SharedString,
    emotes: Vec<(SharedString, Hsla)>,
}

fn synthetic(index: usize) -> Message {
    let hue = (index * 37 % 360) as f32 / 360.0;
    let emotes = if index.is_multiple_of(3) {
        (0..=index % 2)
            .map(|n| {
                let name = EMOTES[(index + n) % EMOTES.len()];
                let tint = hsla(((index + n) * 91 % 360) as f32 / 360.0, 0.6, 0.45, 1.0);
                (SharedString::from(name), tint)
            })
            .collect()
    } else {
        Vec::new()
    };
    Message {
        author: SharedString::from(AUTHORS[index % AUTHORS.len()]),
        color: hsla(hue, 0.7, 0.6, 1.0),
        text: SharedString::from(TEXTS[index % TEXTS.len()]),
        emotes,
    }
}

fn row_size() -> Size<Pixels> {
    size(px(1.0), px(ROW_HEIGHT))
}

fn message_row(index: usize, message: &Message) -> impl IntoElement {
    h_flex()
        .h(px(ROW_HEIGHT))
        .px_2()
        .gap_2()
        .items_center()
        .child(
            div()
                .text_xs()
                .child(SharedString::from(format!("#{index}"))),
        )
        .child(
            div()
                .text_color(message.color)
                .child(message.author.clone()),
        )
        .child(div().child(message.text.clone()))
        .children(message.emotes.iter().map(|(name, tint)| {
            div()
                .px_1()
                .rounded_sm()
                .bg(*tint)
                .text_xs()
                .child(name.clone())
        }))
}

/// Registra Meslo Nerd Font si el archivo existe (en `SYON_UI_FONT` o en `crates/syon-ui/assets/fonts`) y dice qué pasó.
pub(crate) fn load_meslo(cx: &App) -> String {
    let path = std::env::var_os("SYON_UI_FONT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("assets/fonts")
                .join(MESLO_FILE)
        });
    match std::fs::read(&path) {
        Ok(bytes) => match cx.text_system().add_fonts(vec![Cow::Owned(bytes)]) {
            Ok(()) => format!("Meslo cargada desde {}", path.display()),
            Err(error) => format!("Meslo: no se pudo registrar ({error})"),
        },
        Err(_) => format!(
            "Meslo no encontrada: pon {MESLO_FILE} en {} o apunta SYON_UI_FONT al archivo",
            path.display()
        ),
    }
}

/// Vista del spike. Guarda el engine mientras la ventana siga abierta.
pub(crate) struct SpikeView {
    _engine: Engine,
    messages: Rc<Vec<Message>>,
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
    input: Entity<InputState>,
    sent: Option<SharedString>,
    font_status: String,
    overlay_url: Option<String>,
}

impl SpikeView {
    pub(crate) fn new(
        engine: Engine,
        font_status: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let overlay_url = engine.overlay_addr().map(|addr| format!("http://{addr}/"));
        Self {
            _engine: engine,
            messages: Rc::new((0..MESSAGES).map(synthetic).collect()),
            sizes: Rc::new(vec![row_size(); MESSAGES]),
            scroll: VirtualListScrollHandle::new(),
            input: cx.new(|cx| InputState::new(window, cx)),
            sent: None,
            font_status,
            overlay_url,
        }
    }

    fn add_burst(&mut self) {
        let start = self.messages.len();
        Rc::make_mut(&mut self.messages).extend((start..start + BURST).map(synthetic));
        Rc::make_mut(&mut self.sizes).extend(std::iter::repeat_n(row_size(), BURST));
        self.scroll.scroll_to_bottom();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.overlay_url.clone();
        h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("to-top")
                    .label("Inicio")
                    .on_click(cx.listener(|this, _, _, _| {
                        this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    })),
            )
            .child(
                Button::new("to-bottom")
                    .label("Final")
                    .on_click(cx.listener(|this, _, _, _| this.scroll.scroll_to_bottom())),
            )
            .child(
                Button::new("burst")
                    .label("Ráfaga +1000")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.add_burst();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("overlay")
                    .label("Abrir overlays en el navegador")
                    .disabled(open.is_none())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if let Some(url) = &open {
                            cx.open_url(url);
                        }
                    })),
            )
            .child(SharedString::from(format!(
                "{} mensajes",
                self.messages.len()
            )))
    }

    fn font_line(&self) -> impl IntoElement {
        v_flex()
            .gap_1()
            .child(SharedString::from(self.font_status.clone()))
            .child(
                div().font_family(MESLO_FAMILY).child(
                    "Meslo: \u{f0e7} \u{e0b0} \u{f121} \u{f09b} áéíóú ñ ¿? 0123456789 {}[]<>",
                ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(Icon::new(IconName::Search))
                    .child(Icon::new(IconName::Bell))
                    .child(Icon::new(IconName::Settings))
                    .child(Icon::new(IconName::Mic))
                    .child(Icon::new(IconName::Play))
                    .child("Iconos Lucide del paquete"),
            )
    }

    fn composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self
            .sent
            .clone()
            .map(|text| SharedString::from(format!("Enviado: {text}")));
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(Input::new(&self.input)))
                    .child(
                        Button::new("send")
                            .primary()
                            .icon(IconName::ArrowRight)
                            .label("Enviar")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let text = this.input.read(cx).value();
                                if text.trim().is_empty() {
                                    return;
                                }
                                this.sent = Some(text);
                                this.input
                                    .update(cx, |state, cx| state.set_value("", window, cx));
                                cx.notify();
                            })),
                    ),
            )
            .children(sent)
    }
}

impl Render for SpikeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        v_flex()
            .size_full()
            .p_2()
            .gap_2()
            .child(self.toolbar(cx))
            .child(self.font_line())
            .child(
                div().flex_1().min_h(px(0.0)).child(
                    v_virtual_list(
                        view,
                        "chat-feed",
                        self.sizes.clone(),
                        |this, range, _, _| {
                            range
                                .map(|index| {
                                    message_row(index, &this.messages[index]).into_any_element()
                                })
                                .collect::<Vec<_>>()
                        },
                    )
                    .track_scroll(&self.scroll),
                ),
            )
            .child(self.composer(cx))
    }
}
