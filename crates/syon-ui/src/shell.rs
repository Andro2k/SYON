//! El armazón de la ventana: barra lateral de navegación y área de contenido. Las pantallas que aún no existen
//! muestran un esqueleto con lo que harán; el chat es, por ahora, la vista del spike con datos de prueba.

use crate::router::Destination;
use crate::spike::SpikeView;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, StyledExt, h_flex,
    sidebar::{
        Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem, SidebarToggleButton,
    },
    v_flex,
};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*, px,
};
use syon_engine::Engine;

/// Ancho de la barra lateral.
const SIDEBAR_WIDTH: f32 = 220.0;

/// Icono de cada destino en la barra lateral.
const fn icon(destination: Destination) -> IconName {
    match destination {
        Destination::Chat => IconName::Inbox,
        Destination::Connections => IconName::Network,
        Destination::Rewards => IconName::Heart,
        Destination::Music => IconName::Play,
        Destination::Voice => IconName::Mic,
        Destination::Webhooks => IconName::ExternalLink,
        Destination::Overlays => IconName::LayoutDashboard,
        Destination::Settings => IconName::Settings,
    }
}

/// Vista raíz: barra lateral y contenido.
pub(crate) struct Shell {
    destination: Destination,
    /// Barra lateral plegada a solo iconos.
    collapsed: bool,
    chat: Entity<SpikeView>,
}

impl Shell {
    pub(crate) fn new(engine: Engine, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            destination: Destination::Chat,
            collapsed: false,
            chat: cx.new(|cx| SpikeView::new(engine, window, cx)),
        }
    }

    fn item(&self, destination: Destination, cx: &mut Context<Self>) -> SidebarMenuItem {
        SidebarMenuItem::new(destination.title())
            .icon(icon(destination))
            .active(self.destination == destination)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.destination = destination;
                cx.notify();
            }))
    }

    fn group(
        &self,
        label: &'static str,
        destinations: &[Destination],
        cx: &mut Context<Self>,
    ) -> SidebarGroup<SidebarMenu> {
        let items: Vec<_> = destinations.iter().map(|d| self.item(*d, cx)).collect();
        SidebarGroup::new(label).child(SidebarMenu::new().children(items))
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let collapsed = self.collapsed;
        let toggle = SidebarToggleButton::new()
            .collapsed(collapsed)
            .accessibility_label(if collapsed {
                "Expandir la barra lateral"
            } else {
                "Plegar la barra lateral"
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.collapsed = !this.collapsed;
                cx.notify();
            }));
        Sidebar::new("syon-sidebar")
            .w(px(SIDEBAR_WIDTH))
            .collapsible(true)
            .collapsed(collapsed)
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .when(!collapsed, |this| {
                            this.child(
                                v_flex().child(div().font_semibold().child("SYON")).child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child("Panel del streamer"),
                                ),
                            )
                        })
                        .child(toggle),
                ),
            )
            .child(self.group("En directo", &Destination::LIVE, cx))
            .child(self.group("Contenido", &Destination::CONTENT, cx))
            .child(self.group("Aplicación", &Destination::APP, cx))
    }

    fn skeleton(&self, destination: Destination, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Icon::new(icon(destination)).size_8().text_color(muted))
            .child(div().text_xl().font_semibold().child(destination.title()))
            .child(div().text_color(muted).child(destination.blurb()))
            .child(div().text_xs().text_color(muted).child("Próximamente"))
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.destination {
            Destination::Chat => div()
                .size_full()
                .child(self.chat.clone())
                .into_any_element(),
            other => self.skeleton(other, cx).into_any_element(),
        };
        h_flex()
            .size_full()
            .child(self.sidebar(cx))
            .child(div().flex_1().min_w(px(0.0)).h_full().child(content))
    }
}
