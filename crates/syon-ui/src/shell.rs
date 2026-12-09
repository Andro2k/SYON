//! El armazón de la ventana: un riel de iconos a la izquierda que se despliega con el botón de la cabecera de la
//! página, y el contenido dentro de un marco con miga de pan, título y subtítulo. Las pantallas que aún no existen
//! muestran un esqueleto con lo que harán.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    app::{WINDOW_TITLE, confirm_exit},
    bridge::EngineBridge,
    models::UiState,
    router::Destination,
    views::{
        chat::ChatView, commands::CommandsView, connections::ConnectionsView, rewards::RewardsView,
    },
};
use gpui_kit::component::{
    ActiveTheme, Collapsible, Icon, IconName, StyledExt, TitleBar, h_flex,
    sidebar::{
        Sidebar, SidebarGroup, SidebarHeader, SidebarItem, SidebarMenu, SidebarMenuItem,
        SidebarToggleButton,
    },
    v_flex,
};
use gpui_kit::{
    Context, Decorations, Entity, IntoElement, ParentElement, Render, Styled, Task, Window, div,
    prelude::*, px,
};
use std::rc::Rc;
use syon_engine::PlatformCredentials;

/// Ancho de la barra lateral desplegada.
const SIDEBAR_WIDTH: f32 = 220.0;

/// Barra de título propia, para cuando el sistema no pone la suya (GNOME sobre Wayland). Su botón de cerrar pasa por
/// el mismo aviso que el cierre del sistema; sin `on_close_window` cerraría la ventana sin preguntar.
fn title_bar() -> TitleBar {
    TitleBar::new()
        .on_close_window(|_, window, cx| {
            confirm_exit(window, cx);
        })
        .child(div().text_sm().font_semibold().child(WINDOW_TITLE))
}

/// Icono de cada destino en la barra lateral.
const fn icon(destination: Destination) -> IconName {
    match destination {
        Destination::Chat => IconName::Inbox,
        Destination::Connections => IconName::Network,
        Destination::Commands => IconName::SquareTerminal,
        Destination::Rewards => IconName::Heart,
        Destination::Music => IconName::Play,
        Destination::Voice => IconName::Mic,
        Destination::Webhooks => IconName::ExternalLink,
        Destination::Overlays => IconName::LayoutDashboard,
        Destination::Settings => IconName::Settings,
    }
}

/// Lo que `app` entrega a la ventana: el puente con el engine y los modelos que dibujan las pantallas.
pub(crate) struct Wiring {
    /// Puente con el engine; mientras viva la ventana, vive el engine.
    pub(crate) bridge: Rc<EngineBridge>,
    /// Modelos de todas las pantallas.
    pub(crate) state: Entity<UiState>,
    /// Tarea que pasa los mensajes del puente a los modelos; soltarla la cancela.
    pub(crate) pump: Task<()>,
    /// Credenciales de la aplicación de cada plataforma.
    pub(crate) credentials: PlatformCredentials,
}

/// Vista raíz: barra lateral y página.
pub(crate) struct Shell {
    destination: Destination,
    /// Barra lateral plegada a solo iconos; empieza así, como un riel.
    collapsed: bool,
    chat: Entity<ChatView>,
    connections: Entity<ConnectionsView>,
    commands: Entity<CommandsView>,
    rewards: Entity<RewardsView>,
    _bridge: Rc<EngineBridge>,
    _pump: Task<()>,
}

impl Shell {
    pub(crate) fn new(wiring: Wiring, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Wiring {
            bridge,
            state,
            pump,
            credentials,
        } = wiring;
        let chat = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| ChatView::new(state, bridge, window, cx))
        };
        let commands = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| CommandsView::new(state, bridge, cx))
        };
        let rewards = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| RewardsView::new(state, bridge, cx))
        };
        let connections = {
            let bridge = Rc::clone(&bridge);
            cx.new(|cx| ConnectionsView::new(state, bridge, credentials, cx))
        };
        Self {
            destination: Destination::Chat,
            collapsed: true,
            chat,
            connections,
            commands,
            rewards,
            _bridge: bridge,
            _pump: pump,
        }
    }

    fn select(&mut self, destination: Destination, cx: &mut Context<Self>) {
        self.destination = destination;
        cx.notify();
    }

    fn item(&self, destination: Destination, cx: &mut Context<Self>) -> SidebarMenuItem {
        SidebarMenuItem::new(destination.title())
            .icon(icon(destination))
            .active(self.destination == destination)
            .on_click(cx.listener(move |this, _, _, cx| this.select(destination, cx)))
    }

    fn group(
        &self,
        label: String,
        destinations: &[Destination],
        cx: &mut Context<Self>,
    ) -> SidebarGroup<SidebarMenu> {
        let items: Vec<_> = destinations.iter().map(|d| self.item(*d, cx)).collect();
        SidebarGroup::new(label).child(SidebarMenu::new().children(items))
    }

    fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.collapsed;
        // Ajustes es un elemento de menú igual a los de arriba, con el mismo aspecto, la misma alineación a la izquierda y
        // la misma columna de iconos al plegar; solo va en el pie.
        let settings = SidebarMenu::new()
            .child(self.item(Destination::Settings, cx))
            .collapsed(collapsed)
            .render("settings-menu", window, cx)
            .into_any_element();
        Sidebar::new("syon-sidebar")
            .w(px(SIDEBAR_WIDTH))
            .collapsible(true)
            .collapsed(collapsed)
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Icon::new(IconName::GalleryVerticalEnd))
                        .when(!collapsed, |this| {
                            this.child(div().font_semibold().child("SYON"))
                        }),
                ),
            )
            .child(self.group(Destination::Chat.group(), &Destination::LIVE, cx))
            .child(self.group(Destination::Commands.group(), &Destination::CONTENT, cx))
            // Sin `SidebarFooter`: ese componente dibuja su propio recuadro con relleno y resalte, y deja el icono
            // descentrado respecto a los de arriba. El `Sidebar` ya da al pie el mismo relleno que a los grupos.
            .footer(div().w_full().child(settings))
    }

    /// Botón de plegar, divisor y miga de pan: SYON, el grupo y la pantalla.
    fn page_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, foreground) = (theme.muted_foreground, theme.border, theme.foreground);
        let destination = self.destination;
        let collapsed = self.collapsed;
        let separator = || Icon::new(IconName::ChevronRight).size_3().text_color(muted);
        h_flex()
            .px_3()
            .py_2()
            .gap_2()
            .items_center()
            .child(pressable(
                "press-sidebar-toggle",
                SidebarToggleButton::new()
                    .collapsed(collapsed)
                    .accessibility_label(if collapsed {
                        t!("shell-expand-sidebar")
                    } else {
                        t!("shell-collapse-sidebar")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.collapsed = !this.collapsed;
                        cx.notify();
                    })),
            ))
            .child(div().w(px(1.0)).h(px(16.0)).bg(border))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .child(div().text_color(muted).child("SYON"))
                    .child(separator())
                    .child(div().text_color(muted).child(destination.group()))
                    .child(separator())
                    .child(div().text_color(foreground).child(destination.title())),
            )
    }

    /// Título grande y subtítulo de la pantalla.
    fn page_title(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .px_4()
            .pb_3()
            .gap_1()
            .child(
                div()
                    .text_2xl()
                    .font_semibold()
                    .child(self.destination.title()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.destination.blurb()),
            )
    }

    fn skeleton(&self, destination: Destination, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Icon::new(icon(destination)).size_8().text_color(muted))
            .child(div().text_color(muted).child(t!("shell-coming-soon")))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let content = match self.destination {
            Destination::Chat => div()
                .size_full()
                .child(self.chat.clone())
                .into_any_element(),
            Destination::Connections => div()
                .size_full()
                .child(self.connections.clone())
                .into_any_element(),
            Destination::Commands => div()
                .size_full()
                .child(self.commands.clone())
                .into_any_element(),
            Destination::Rewards => div()
                .size_full()
                .child(self.rewards.clone())
                .into_any_element(),
            other => self.skeleton(other, cx).into_any_element(),
        };
        let body = h_flex().size_full().child(self.sidebar(window, cx)).child(
            v_flex().flex_1().min_w(px(0.0)).h_full().p_2().child(
                v_flex()
                    .size_full()
                    .border_1()
                    .border_color(border)
                    .rounded_lg()
                    .overflow_hidden()
                    .child(self.page_bar(cx))
                    .child(self.page_title(cx))
                    .child(div().flex_1().min_h(px(0.0)).child(content)),
            ),
        );
        // Windows, macOS y los compositores con decoración de servidor ya dibujan su propia barra.
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        v_flex()
            .size_full()
            .when(client_decorated, |this| this.child(title_bar()))
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }
}
