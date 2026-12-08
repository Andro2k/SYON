//! Pantalla de Chat: el chat unificado de Kick y Twitch con el componente `Message` de GPUI Kit (avatar, cabecera,
//! contenido y pie), filtro por plataforma y envío.
//!
//! La lista es un `MessageScroller`: pinta solo las filas visibles, mide su altura (un mensaje largo ocupa varias
//! líneas) y sigue al último mensaje mientras no se suba a leer. Los datos viven en `UiState.chat`; la vista solo
//! mantiene el número de filas del scroller al día con el modelo. Esa cuenta, el color del autor y a quién se envía
//! están en funciones puras al principio del archivo para probarlas sin GPUI.

use crate::{
    bridge::EngineBridge,
    models::{ChatFilter, ChatLine, PLATFORMS, UiState},
};
use gpui_kit::component::{
    ActiveTheme, IconName, Sizable as _, StyledExt,
    avatar::Avatar,
    bubble::{Bubble, BubbleVariant},
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputEvent, InputState},
    message::{Message, MessageAlignment, MessageContent, MessageFooter, MessageHeader},
    message_scroller::{MessageScroller, MessageScrollerState},
    v_flex,
};
use gpui_kit::{
    App, Context, Entity, Hsla, IntoElement, ParentElement, Render, Role, SharedString, Styled,
    Subscription, Window, div, prelude::*, px, rgb,
};
use std::rc::Rc;
use syon_domain::{ChatRoles, Platform};

/// Nombre de la plataforma en la interfaz.
const fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Kick => "Kick",
        Platform::Twitch => "Twitch",
    }
}

/// Plataformas a las que se envía con este filtro: la elegida, o todas.
fn send_targets(filter: ChatFilter) -> Vec<Platform> {
    match filter {
        ChatFilter::All => PLATFORMS.to_vec(),
        ChatFilter::Only(platform) => vec![platform],
    }
}

/// Qué muestra la etiqueta de destino junto al campo de texto.
fn target_label(filter: ChatFilter) -> String {
    match filter {
        ChatFilter::All => "Enviar a: todas las plataformas".to_owned(),
        ChatFilter::Only(platform) => format!("Enviar a: {}", platform_label(platform)),
    }
}

/// Color `#rrggbb` de la plataforma como número `0xrrggbb`; `None` si no tiene ese formato.
fn parse_hex_color(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

/// Roles del autor, en español y de mayor a menor peso.
fn role_labels(roles: ChatRoles) -> Vec<&'static str> {
    [
        (roles.broadcaster, "Streamer"),
        (roles.moderator, "Moderador"),
        (roles.vip, "VIP"),
        (roles.subscriber, "Suscriptor"),
    ]
    .into_iter()
    .filter_map(|(has, label)| has.then_some(label))
    .collect()
}

/// Lo que el scroller sabe del modelo: con qué filtro, cuántas filas y cuántas salieron ya por el tope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Snapshot {
    filter: ChatFilter,
    len: usize,
    evicted: u64,
}

/// Qué hay que hacerle al scroller para que vuelva a coincidir con el modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Nada: las mismas filas.
    Keep,
    /// Empezar de nuevo con esta cantidad de filas (cambió el filtro o la cuenta no cuadra).
    Reset(usize),
    /// Quitar filas por arriba (las descartó el tope) y añadir otras por abajo.
    Edit { drop_front: usize, append: usize },
}

/// Compara la última foto con la de ahora. Conservar el scroller (en vez de reiniciarlo) mantiene la posición de
/// lectura de quien subió a ver mensajes antiguos mientras siguen llegando otros.
fn plan_sync(before: Snapshot, now: Snapshot) -> Plan {
    if before.filter != now.filter {
        return Plan::Reset(now.len);
    }
    let dropped = usize::try_from(now.evicted.saturating_sub(before.evicted)).unwrap_or(usize::MAX);
    if dropped > before.len {
        return Plan::Reset(now.len);
    }
    let kept = before.len - dropped;
    if now.len < kept {
        return Plan::Reset(now.len);
    }
    let append = now.len - kept;
    if dropped == 0 && append == 0 {
        Plan::Keep
    } else {
        Plan::Edit {
            drop_front: dropped,
            append,
        }
    }
}

/// Una fila del chat: avatar, cabecera con autor, plataforma y roles, burbuja con el texto y, si la plataforma lo
/// borró, un pie que lo dice. Los mensajes de la cuenta propia van a la derecha.
fn chat_row(index: usize, line: &ChatLine, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let own = line.is_self == Some(true);
    let name_color: Option<Hsla> = line
        .color
        .as_deref()
        .and_then(parse_hex_color)
        .map(|hex| rgb(hex).into());

    let mut author = div()
        .font_semibold()
        .child(SharedString::from(line.author.clone()));
    if let Some(color) = name_color {
        author = author.text_color(color);
    }
    let mut header = MessageHeader::new()
        .child(author)
        .child(platform_label(line.platform));
    for role in role_labels(line.roles) {
        header = header.child(role);
    }

    let text = div()
        .min_w(px(0.0))
        .when(line.deleted, |this| this.line_through().text_color(muted))
        .child(SharedString::from(line.text.clone()));
    let variant = if own {
        BubbleVariant::Tinted
    } else {
        BubbleVariant::Secondary
    };

    let mut message = Message::new()
        .id(("chat-line", index))
        .role(Role::ListItem)
        .alignment(if own {
            MessageAlignment::End
        } else {
            MessageAlignment::Start
        })
        .px_3()
        .avatar(
            Avatar::new()
                .name(SharedString::from(line.author.clone()))
                .size_8(),
        )
        .header(header)
        .content(MessageContent::new().bubble(Bubble::new().with_variant(variant).child(text)));
    if line.deleted {
        message = message.footer(MessageFooter::new().child("La plataforma borró este mensaje"));
    }
    message
}

/// Vista de la pantalla de Chat.
pub(crate) struct ChatView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    scroller: Entity<MessageScrollerState>,
    /// Lo último que se le dijo al scroller.
    synced: Snapshot,
    input: Entity<InputState>,
    /// Por qué no se pudo lanzar el último envío.
    error: Option<String>,
    _observe: Subscription,
    _enter: Subscription,
}

impl ChatView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let synced = Self::snapshot(&state, cx);
        let scroller = cx.new(|cx| MessageScrollerState::new(synced.len, cx));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Escribe un mensaje…"));
        let observe = cx.observe(&state, |this, _, cx| {
            this.sync(cx);
            cx.notify();
        });
        let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter {
                secondary: false, ..
            } = event
            {
                this.send(window, cx);
            }
        });
        Self {
            state,
            bridge,
            scroller,
            synced,
            input,
            error: None,
            _observe: observe,
            _enter: enter,
        }
    }

    fn snapshot(state: &Entity<UiState>, cx: &App) -> Snapshot {
        let chat = &state.read(cx).chat;
        Snapshot {
            filter: chat.filter(),
            len: chat.visible_len(),
            evicted: chat.evicted_visible(),
        }
    }

    /// Pone el número de filas del scroller al día con el modelo.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let now = Self::snapshot(&self.state, cx);
        let plan = plan_sync(self.synced, now);
        self.synced = now;
        match plan {
            Plan::Keep => {}
            Plan::Reset(len) => self
                .scroller
                .update(cx, |scroller, cx| scroller.reset(len, cx)),
            Plan::Edit { drop_front, append } => self.scroller.update(cx, |scroller, cx| {
                if drop_front > 0 {
                    scroller.splice(0..drop_front, 0, cx);
                }
                if append > 0 {
                    scroller.append(append, cx);
                }
            }),
        }
    }

    fn set_filter(&mut self, filter: ChatFilter, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.chat.set_filter(filter);
            cx.notify();
        });
    }

    /// Envía lo escrito a las plataformas del filtro y vacía el campo. El resultado de cada una llega después al
    /// modelo y se dibuja bajo el campo.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return;
        }
        let filter = self.state.read(cx).chat.filter();
        self.error = self
            .bridge
            .send_chat(send_targets(filter), text.to_string())
            .err()
            .map(|error| format!("No se pudo lanzar el envío: {error}"));
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn filter_button(
        &self,
        id: &'static str,
        label: &'static str,
        filter: ChatFilter,
        cx: &mut Context<Self>,
    ) -> Button {
        let button = Button::new(id)
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)));
        if self.state.read(cx).chat.filter() == filter {
            button.primary()
        } else {
            button.outline()
        }
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let chat = &self.state.read(cx).chat;
        let shown = chat.visible_len();
        let evicted = chat.evicted();
        let mut count = format!("{shown} mensajes");
        if evicted > 0 {
            count.push_str(&format!(" · {evicted} antiguos descartados"));
        }
        h_flex()
            .px_3()
            .pb_2()
            .gap_2()
            .items_center()
            .child(self.filter_button("filter-all", "Todas", ChatFilter::All, cx))
            .child(self.filter_button("filter-kick", "Kick", ChatFilter::Only(Platform::Kick), cx))
            .child(self.filter_button(
                "filter-twitch",
                "Twitch",
                ChatFilter::Only(Platform::Twitch),
                cx,
            ))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(count)),
            )
    }

    fn composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger, border) = (theme.muted_foreground, theme.danger, theme.border);
        let chat = &self.state.read(cx).chat;
        let target = target_label(chat.filter());
        let failures: Vec<String> = chat
            .last_send()
            .iter()
            .filter_map(|report| {
                report.outcome.as_ref().err().map(|reason| {
                    format!(
                        "No se envió a {}: {reason}",
                        platform_label(report.platform)
                    )
                })
            })
            .chain(self.error.clone())
            .collect();
        v_flex()
            .p_3()
            .gap_1()
            .border_t_1()
            .border_color(border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(Input::new(&self.input)))
                    .child(
                        Button::new("send")
                            .primary()
                            .icon(IconName::Send)
                            .label("Enviar")
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(target)),
            )
            .children(failures.into_iter().map(|failure| {
                div()
                    .text_xs()
                    .text_color(danger)
                    .child(SharedString::from(failure))
            }))
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let feed =
            MessageScroller::new(
                "chat-feed",
                self.scroller.clone(),
                move |index, _, cx| match state.read(cx).chat.visible_at(index).cloned() {
                    Some(line) => chat_row(index, &line, cx).into_any_element(),
                    None => div().into_any_element(),
                },
            )
            .with_jump_button_label("Ir al último mensaje");
        v_flex()
            .size_full()
            .child(self.toolbar(cx))
            .child(div().flex_1().min_h(px(0.0)).child(feed))
            .child(self.composer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(filter: ChatFilter, len: usize, evicted: u64) -> Snapshot {
        Snapshot {
            filter,
            len,
            evicted,
        }
    }

    #[test]
    fn el_color_del_autor_solo_acepta_rrggbb() {
        assert_eq!(parse_hex_color("#ff8000"), Some(0xff8000));
        assert_eq!(parse_hex_color("#FF8000"), Some(0xff8000));
        for bad in ["ff8000", "#ff80", "#ff80000", "#gg0000", "", "#"] {
            assert_eq!(parse_hex_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn se_envia_a_la_plataforma_del_filtro_o_a_todas() {
        assert_eq!(
            send_targets(ChatFilter::All),
            vec![Platform::Kick, Platform::Twitch]
        );
        assert_eq!(
            send_targets(ChatFilter::Only(Platform::Twitch)),
            vec![Platform::Twitch]
        );
        assert_eq!(
            target_label(ChatFilter::Only(Platform::Kick)),
            "Enviar a: Kick"
        );
    }

    #[test]
    fn los_roles_salen_de_mayor_a_menor_peso() {
        assert!(role_labels(ChatRoles::default()).is_empty());
        let roles = ChatRoles {
            broadcaster: false,
            moderator: true,
            vip: false,
            subscriber: true,
        };
        assert_eq!(role_labels(roles), ["Moderador", "Suscriptor"]);
    }

    #[test]
    fn sin_cambios_el_scroller_se_queda_como_esta() {
        let before = snap(ChatFilter::All, 10, 0);
        assert_eq!(plan_sync(before, before), Plan::Keep);
    }

    #[test]
    fn los_mensajes_nuevos_se_anaden_por_abajo() {
        let plan = plan_sync(snap(ChatFilter::All, 10, 0), snap(ChatFilter::All, 13, 0));
        assert_eq!(
            plan,
            Plan::Edit {
                drop_front: 0,
                append: 3
            }
        );
    }

    #[test]
    fn en_el_tope_entra_uno_y_sale_otro_por_arriba() {
        let plan = plan_sync(snap(ChatFilter::All, 5, 7), snap(ChatFilter::All, 5, 8));
        assert_eq!(
            plan,
            Plan::Edit {
                drop_front: 1,
                append: 1
            }
        );
    }

    #[test]
    fn cambiar_el_filtro_reinicia_la_lista() {
        let plan = plan_sync(
            snap(ChatFilter::All, 10, 0),
            snap(ChatFilter::Only(Platform::Kick), 4, 0),
        );
        assert_eq!(plan, Plan::Reset(4));
    }

    #[test]
    fn una_cuenta_que_no_cuadra_reinicia_en_vez_de_desalinear_la_lista() {
        // Salen más filas de las que había.
        assert_eq!(
            plan_sync(snap(ChatFilter::All, 2, 0), snap(ChatFilter::All, 5, 9)),
            Plan::Reset(5)
        );
        // Quedan menos filas de las que deberían.
        assert_eq!(
            plan_sync(snap(ChatFilter::All, 10, 0), snap(ChatFilter::All, 8, 0)),
            Plan::Reset(8)
        );
    }
}
