//! El armazón de la ventana: una barra arriba, con el botón que despliega la barra lateral y la miga de pan, y una
//! barra de estado abajo; entre ambas, un riel de iconos a la izquierda y el contenido dentro de un marco. Cada destino tiene su vista.

use crate::i18n::t;
use crate::press::{pressable, pressable_block};
use crate::scroll::MiddleScroll;
use crate::{
    app::{WINDOW_TITLE, confirm_exit},
    appearance,
    assets::SYON_MARK,
    bridge::EngineBridge,
    models::{UiState, UpdateState},
    router::{Destination, History},
    status::StatusInfo,
    toasts::{Toast, ToastLevel},
    update_button::UpdateButton,
    views::{
        chat::ChatView,
        commands::CommandsView,
        dashboard::DashboardView,
        logs::LogsView,
        music::MusicView,
        notifications::{NotificationsView, PANEL_WIDTH},
        reports::ReportsView,
        rewards::RewardsView,
        settings::{AppInfo, SettingsView},
        timers::TimersView,
        voice::VoiceView,
        welcome::WelcomeView,
        widgets::WidgetsView,
    },
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::{
    ActiveTheme, Collapsible, Disableable as _, Icon, IconName, Sizable as _, StyledExt,
    TITLE_BAR_HEIGHT, Theme, TitleBar, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::{Notification, NotificationType},
    popover::Popover,
    sidebar::{Sidebar, SidebarGroup, SidebarItem, SidebarMenuItem, SidebarToggleButton},
    status_bar::StatusBar,
    v_flex,
};
use gpui_kit::{
    Anchor, App, Context, Decorations, ElementId, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Task, Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::UiSettings;
use syon_engine::PlatformCredentials;

/// Ancho de la barra lateral desplegada.
const SIDEBAR_WIDTH: f32 = 220.0;

/// Distancia de los avisos emergentes al borde superior y al derecho: la misma a la que se abre la ventanita de
/// notificaciones bajo la campana.
const TOAST_TOP: f32 = 36.0;
const TOAST_RIGHT: f32 = 12.0;

/// Pone los avisos emergentes donde se abre la ventanita. Con barra de título propia bajan lo que ella mide.
fn align_toasts(window: &Window, cx: &mut App) {
    let title_bar = match window.window_decorations() {
        Decorations::Client { .. } => TITLE_BAR_HEIGHT,
        Decorations::Server => px(0.0),
    };
    let settings = &mut Theme::global_mut(cx).notification;
    settings.width = px(PANEL_WIDTH);
    settings.margins.top = title_bar + px(TOAST_TOP);
    settings.margins.right = px(TOAST_RIGHT);
}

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
pub(crate) fn icon(destination: Destination) -> Icon {
    let named = match destination {
        Destination::Dashboard => IconName::ChartPie,
        Destination::Chat => IconName::Inbox,
        Destination::Commands => IconName::SquareTerminal,
        // El reloj no está en `IconName`: sale del catálogo de GPUI Kit, que `assets.rs` ya incrusta.
        Destination::Timers => return Icon::new(CatalogIcon::Clock),
        Destination::Rewards => IconName::Heart,
        Destination::Music => IconName::Play,
        Destination::Voice => IconName::Mic,
        Destination::Widgets => IconName::LayoutDashboard,
        Destination::Logs => IconName::FileText,
        Destination::Reports => IconName::TriangleAlert,
        Destination::Settings => IconName::Settings,
    };
    Icon::new(named)
}

/// La notificación de GPUI Kit que dibuja `toast`: aparece arriba a la derecha (la posición por defecto de GPUI Kit),
/// con el icono y el color de su tono, y se cierra sola a los pocos segundos.
fn notification(toast: &Toast) -> Notification {
    let kind = match toast.level() {
        ToastLevel::Info => NotificationType::Info,
        ToastLevel::Success => NotificationType::Success,
        ToastLevel::Warning => NotificationType::Warning,
    };
    Notification::new()
        .with_type(kind)
        .title(toast.title())
        .message(toast.message())
}

/// Como `SidebarMenu`, pero cada elemento se hunde al pulsarlo.
#[derive(Clone)]
struct AnimatedMenu {
    items: Vec<SidebarMenuItem>,
    collapsed: bool,
}

impl AnimatedMenu {
    fn new(items: Vec<SidebarMenuItem>) -> Self {
        Self {
            items,
            collapsed: false,
        }
    }
}

impl Collapsible for AnimatedMenu {
    fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    fn is_collapsed(&self) -> bool {
        self.collapsed
    }
}

impl SidebarItem for AnimatedMenu {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();
        let mut menu = v_flex().gap_2();
        for (index, item) in self.items.into_iter().enumerate() {
            let item_id = SharedString::from(format!("{id}-{index}"));
            let press_id = SharedString::from(format!("{id}-{index}-press"));
            let element = item.collapsed(self.collapsed).render(item_id, window, cx);
            menu = menu.child(pressable_block(press_id, element));
        }
        menu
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
    /// Carpetas y versión de la aplicación, para la pantalla de ajustes.
    pub(crate) info: AppInfo,
}

/// Ancho de ventana desde el que la barra lateral se abre sola.
const SIDEBAR_OPENS_AT: f32 = 1280.0;
/// Ancho máximo de la página; lo que sobre queda de margen a los lados.
const CONTENT_MAX_WIDTH: f32 = 1440.0;

/// Cómo está la barra lateral: sigue al ancho de la ventana hasta que la persona la pliega o la abre.
#[derive(Debug, Default)]
struct SidebarMode {
    /// Si la ventana superaba el umbral la última vez.
    wide: bool,
    /// Lo que eligió la persona, plegada o no; vale hasta que la ventana vuelva a cruzar el umbral.
    chosen: Option<bool>,
}

impl SidebarMode {
    /// Si toca plegarla con una ventana de `width` píxeles.
    fn collapsed(&mut self, width: f32) -> bool {
        let wide = width >= SIDEBAR_OPENS_AT;
        if wide != self.wide {
            self.wide = wide;
            self.chosen = None;
        }
        self.chosen.unwrap_or(!wide)
    }
}

/// Vista raíz: barra lateral y página.
pub(crate) struct Shell {
    history: History,
    dashboard: Entity<DashboardView>,
    /// Barra lateral plegada a solo iconos en este dibujo.
    collapsed: bool,
    sidebar_mode: SidebarMode,
    chat: Entity<ChatView>,
    commands: Entity<CommandsView>,
    timers: Entity<TimersView>,
    rewards: Entity<RewardsView>,
    music: Entity<MusicView>,
    voice: Entity<VoiceView>,
    widgets: Entity<WidgetsView>,
    status: Entity<StatusInfo>,
    update_button: Entity<UpdateButton>,
    settings: Entity<SettingsView>,
    logs: Entity<LogsView>,
    reports: Entity<ReportsView>,
    notifications: Entity<NotificationsView>,
    middle_scroll: Entity<MiddleScroll>,
    /// Los ajustes de la interfaz que ya se aplicaron (tema, idioma y segundo plano).
    applied_ui: UiSettings,
    /// El menú de bienvenida, mientras se muestra encima de la ventana.
    welcome: Option<Entity<WelcomeView>>,
    /// Credenciales de la aplicación, para que la bienvenida pueda abrir el diálogo de cada plataforma.
    credentials: PlatformCredentials,
    _bridge: Rc<EngineBridge>,
    /// Los modelos de todas las pantallas, para pedir lo que solo «Acerca de» necesita.
    state: Entity<UiState>,
    /// La versión que corre.
    version: &'static str,
    _pump: Task<()>,
    /// Observa los modelos para mostrar los avisos de eventos; soltarla deja de mostrarlos.
    _toasts: Subscription,
    /// Observa los modelos para aplicar los ajustes de la interfaz cuando cambian.
    _ui: Subscription,
}

impl Shell {
    pub(crate) fn new(wiring: Wiring, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Wiring {
            bridge,
            state,
            pump,
            credentials,
            info,
        } = wiring;
        let version = info.version;
        align_toasts(window, cx);
        let chat = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| ChatView::new(state, bridge, window, cx))
        };
        let commands = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| CommandsView::new(state, bridge, window, cx))
        };
        let timers = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| TimersView::new(state, bridge, cx))
        };
        let rewards = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| RewardsView::new(state, bridge, window, cx))
        };
        let music = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| MusicView::new(state, bridge, window, cx))
        };
        let voice = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| VoiceView::new(state, bridge, window, cx))
        };
        let widgets = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| WidgetsView::new(state, bridge, cx))
        };
        // Los avisos de eventos (seguidor, suscripción, canje, directo) salen arriba a la derecha, sea cual sea la
        // pantalla abierta: por eso los muestra el armazón y no una vista.
        let toasts = cx.observe_in(&state, window, Self::show_toasts);
        let status = {
            let state = state.clone();
            cx.new(|cx| StatusInfo::new(state, cx))
        };
        let update_button = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| UpdateButton::new(state, bridge, cx))
        };
        // El tema, el idioma y el segundo plano se aplican cuando los ajustes de la interfaz cambian, vengan de la
        // pantalla de ajustes o de recargar `settings.toml`.
        let ui = cx.observe_in(&state, window, Self::apply_ui);
        let applied_ui = state.read(cx).settings.settings.ui.clone();
        let dashboard = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            let credentials = credentials.clone();
            let shell = cx.weak_entity();
            cx.new(|cx| DashboardView::new(state, shell, bridge, credentials, window, cx))
        };
        let logs = {
            let path = info.paths.log_file();
            let shell = cx.weak_entity();
            cx.new(|cx| LogsView::new(path, shell, state.clone(), window, cx))
        };
        let reports = {
            let reports = bridge.reports();
            cx.new(|cx| ReportsView::new(reports, state.clone(), window, cx))
        };
        let notifications = cx.new(|cx| NotificationsView::new(state.clone(), cx));
        let welcome_credentials = credentials.clone();
        let settings = {
            let bridge = Rc::clone(&bridge);
            cx.new(|cx| SettingsView::new(state.clone(), bridge, credentials, info, window, cx))
        };
        // La bienvenida se muestra hasta que se termina u omite una vez.
        let welcome = (!applied_ui.onboarding_done)
            .then(|| Self::new_welcome(&state, &bridge, &welcome_credentials, cx));
        Self {
            middle_scroll: cx.new(|_| MiddleScroll::default()),
            history: History::new(Destination::Dashboard),
            dashboard,
            collapsed: true,
            sidebar_mode: SidebarMode::default(),
            chat,
            commands,
            timers,
            rewards,
            music,
            voice,
            widgets,
            status,
            update_button,
            _bridge: bridge,
            state,
            version,
            _pump: pump,
            settings,
            logs,
            reports,
            notifications,
            applied_ui,
            welcome,
            credentials: welcome_credentials,
            _toasts: toasts,
            _ui: ui,
        }
    }

    /// Aplica el tema, el idioma y el segundo plano cuando los ajustes de la interfaz cambian: solo entonces, no con cada
    /// cambio del modelo.
    fn apply_ui(&mut self, state: Entity<UiState>, window: &mut Window, cx: &mut Context<Self>) {
        let ui = state.read(cx).settings.settings.ui.clone();
        if ui != self.applied_ui {
            appearance::apply(&ui, Some(window), cx);
            // Ajustes pone `onboarding_done` en `false` para volver a ver la bienvenida.
            let replay =
                !ui.onboarding_done && self.applied_ui.onboarding_done && self.welcome.is_none();
            self.applied_ui = ui;
            if replay {
                self.welcome = Some(Self::new_welcome(
                    &state,
                    &self._bridge,
                    &self.credentials,
                    cx,
                ));
            }
        }
        if state.read(cx).update == UpdateState::Installing {
            cx.quit();
        }
        if state.read(cx).raise_window {
            state.update(cx, |state, _| state.raise_window = false);
            cx.activate(true);
            window.activate_window();
        }
    }

    /// Recoge los avisos que dejó el modelo y los muestra como notificaciones de la ventana. Se llama cada vez que el
    /// modelo cambia; si no hay avisos, no hace nada.
    fn show_toasts(&mut self, state: Entity<UiState>, window: &mut Window, cx: &mut Context<Self>) {
        if state.read(cx).toasts.is_empty() {
            return;
        }
        let toasts = state.update(cx, |state, _| state.toasts.take());
        for toast in &toasts {
            window.push_notification(notification(toast), cx);
        }
    }

    /// Abre la pantalla de Reportes con una línea del registro ya incluida (botón «Reportar» del Registro).
    pub(crate) fn report_log_line(
        &mut self,
        line: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reports
            .update(cx, |reports, cx| reports.add_log_line(line, window, cx));
        self.select(Destination::Reports, cx);
    }

    /// Crea el menú de bienvenida.
    fn new_welcome(
        state: &Entity<UiState>,
        bridge: &Rc<EngineBridge>,
        credentials: &PlatformCredentials,
        cx: &mut Context<Self>,
    ) -> Entity<WelcomeView> {
        let (state, bridge, credentials) = (state.clone(), Rc::clone(bridge), credentials.clone());
        let shell = cx.weak_entity();
        cx.new(|cx| WelcomeView::new(state, bridge, credentials, shell, cx))
    }

    /// Cierra la bienvenida y, si se pide, abre una pantalla. Lo llama la propia bienvenida al terminar o al omitirse.
    pub(crate) fn finish_welcome(
        &mut self,
        destination: Option<Destination>,
        cx: &mut Context<Self>,
    ) {
        self.welcome = None;
        match destination {
            Some(destination) => self.select(destination, cx),
            None => cx.notify(),
        }
    }

    pub(crate) fn select(&mut self, destination: Destination, cx: &mut Context<Self>) {
        self.history.visit(destination);
        self.show_current(cx);
    }

    /// Avisa a las vistas de cuál se ve y vuelve a dibujar.
    fn show_current(&mut self, cx: &mut Context<Self>) {
        let visible = self.history.current() == Destination::Logs;
        self.logs
            .update(cx, |logs, cx| logs.set_active(visible, cx));
        if self.history.current() == Destination::Settings {
            self.request_about(cx);
        }
        cx.notify();
    }

    /// Pide a GitHub las notas y los colaboradores de «Acerca de» la primera vez que se abre Ajustes en la sesión.
    fn request_about(&self, cx: &mut Context<Self>) {
        let first = self.state.update(cx, |state, _| {
            !std::mem::replace(&mut state.about.requested, true)
        });
        if first && let Err(error) = self._bridge.load_about(self.version) {
            log::warn!("acerca de: no se pudo pedir lo de GitHub: {error}");
        }
    }

    fn item(&self, destination: Destination, cx: &mut Context<Self>) -> SidebarMenuItem {
        SidebarMenuItem::new(destination.title())
            .icon(icon(destination))
            .active(self.history.current() == destination)
            .on_click(cx.listener(move |this, _, _, cx| this.select(destination, cx)))
    }

    fn group(
        &self,
        label: String,
        destinations: &[Destination],
        cx: &mut Context<Self>,
    ) -> SidebarGroup<AnimatedMenu> {
        let items: Vec<_> = destinations.iter().map(|d| self.item(*d, cx)).collect();
        SidebarGroup::new(label).child(AnimatedMenu::new(items))
    }

    fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.collapsed;
        // Ajustes es un elemento de menú igual a los de arriba, con el mismo aspecto, la misma alineación a la izquierda y
        // la misma columna de iconos al plegar; solo va en el pie.
        let settings = AnimatedMenu::new(vec![
            self.item(Destination::Logs, cx),
            self.item(Destination::Reports, cx),
            self.item(Destination::Settings, cx),
        ])
        .collapsed(collapsed)
        .render("settings-menu", window, cx)
        .into_any_element();
        Sidebar::new("syon-sidebar")
            .w(px(SIDEBAR_WIDTH))
            .collapsible(true)
            .collapsed(collapsed)
            .child(self.group(Destination::Chat.group(), &Destination::LIVE, cx))
            .child(self.group(Destination::Commands.group(), &Destination::CONTENT, cx))
            // Sin `SidebarFooter`: ese componente dibuja su propio recuadro con relleno y resalte, y deja el icono
            // descentrado respecto a los de arriba. El `Sidebar` ya da al pie el mismo relleno que a los grupos.
            .footer(div().w_full().child(settings))
    }

    /// La campana: abre encima de la pantalla la ventanita con los avisos de la sesión.
    fn notification_center(&self) -> Popover {
        let panel = self.notifications.clone();
        Popover::new("notification-center")
            .anchor(Anchor::TopRight)
            .w(px(PANEL_WIDTH))
            .trigger(
                Button::new("notification-bell")
                    .ghost()
                    .small()
                    .icon(IconName::Bell)
                    .accessibility_label(t!("notifications-title")),
            )
            .content(move |_, _, _| panel.clone())
    }

    /// Barra de estado de arriba: botón de plegar, divisor y miga de pan (SYON, el grupo y la pantalla).
    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, foreground) = (theme.muted_foreground, theme.border, theme.foreground);
        let destination = self.history.current();
        let collapsed = self.collapsed;
        let separator = || Icon::new(IconName::ChevronRight).size_3().text_color(muted);
        StatusBar::new()
            // La barra va arriba: el filete separa por debajo, no por encima.
            .border_t_0()
            .border_b_1()
            .px_3()
            .py_2()
            .left(pressable(
                "press-sidebar-toggle",
                SidebarToggleButton::new()
                    .collapsed(collapsed)
                    .accessibility_label(if collapsed {
                        t!("shell-expand-sidebar")
                    } else {
                        t!("shell-collapse-sidebar")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar_mode.chosen = Some(!this.collapsed);
                        cx.notify();
                    })),
            ))
            .left(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("history-back")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowLeft)
                            .accessibility_label(t!("shell-back"))
                            .disabled(!self.history.can_go_back())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.history.back();
                                this.show_current(cx);
                            })),
                    )
                    .child(
                        Button::new("history-forward")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowRight)
                            .accessibility_label(t!("shell-forward"))
                            .disabled(!self.history.can_go_forward())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.history.forward();
                                this.show_current(cx);
                            })),
                    ),
            )
            .left(div().w(px(1.0)).h(px(16.0)).bg(border))
            .left(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .text_color(muted)
                            .child(Icon::default().path(SYON_MARK).size_4())
                            .child("SYON"),
                    )
                    .child(separator())
                    .child(div().text_color(muted).child(destination.group()))
                    .child(separator())
                    .child(div().text_color(foreground).child(destination.title())),
            )
            // La esquina derecha queda para el aviso de una versión nueva y la campana.
            .right(self.update_button.clone())
            .right(self.notification_center())
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let width = f32::from(window.viewport_size().width);
        // La barra inferior reparte todo el ancho, menos su relleno.
        let width_px = px((width - 24.0).max(0.0));
        self.collapsed = self.sidebar_mode.collapsed(width);
        let destination = self.history.current();
        let content = match destination {
            Destination::Dashboard => div()
                .size_full()
                .child(self.dashboard.clone())
                .into_any_element(),
            Destination::Chat => div()
                .size_full()
                .child(self.chat.clone())
                .into_any_element(),
            Destination::Commands => div()
                .size_full()
                .child(self.commands.clone())
                .into_any_element(),
            Destination::Timers => div()
                .size_full()
                .child(self.timers.clone())
                .into_any_element(),
            Destination::Rewards => div()
                .size_full()
                .child(self.rewards.clone())
                .into_any_element(),
            Destination::Music => div()
                .size_full()
                .child(self.music.clone())
                .into_any_element(),
            Destination::Voice => div()
                .size_full()
                .child(self.voice.clone())
                .into_any_element(),
            Destination::Widgets => div()
                .size_full()
                .child(self.widgets.clone())
                .into_any_element(),
            Destination::Logs => div()
                .size_full()
                .child(self.logs.clone())
                .into_any_element(),
            Destination::Reports => div()
                .size_full()
                .child(self.reports.clone())
                .into_any_element(),
            Destination::Settings => div()
                .size_full()
                .child(self.settings.clone())
                .into_any_element(),
        };
        // Chat y Ajustes reparten ellos su ancho; el resto se centra con un máximo.
        let content = if matches!(destination, Destination::Settings | Destination::Chat) {
            content
        } else {
            h_flex()
                .size_full()
                .justify_center()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .max_w(px(CONTENT_MAX_WIDTH))
                        .h_full()
                        .child(content),
                )
                .into_any_element()
        };
        let body = h_flex().size_full().child(self.sidebar(window, cx)).child(
            v_flex().flex_1().min_w(px(0.0)).h_full().p_2().child(
                v_flex()
                    .size_full()
                    .border_1()
                    .border_color(border)
                    .rounded_lg()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h(px(0.0))
                            .when(
                                !matches!(destination, Destination::Settings | Destination::Chat),
                                |this| this.pt_3(),
                            )
                            .child(content),
                    ),
            ),
        );
        // Windows, macOS y los compositores con decoración de servidor ya dibujan su propia barra.
        let client_decorated = matches!(window.window_decorations(), Decorations::Client { .. });
        v_flex()
            .size_full()
            .relative()
            .when(client_decorated, |this| this.child(title_bar()))
            .child(self.status_bar(cx))
            .child(div().flex_1().min_h(px(0.0)).child(body))
            .child(
                StatusBar::new()
                    .px_3()
                    .py_1()
                    .text_sm()
                    .left(div().w(width_px).child(self.status.clone())),
            )
            .when_some(self.welcome.clone(), |this, welcome| this.child(welcome))
            .child(self.middle_scroll.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_barra_sigue_al_ancho_hasta_que_se_elige_y_vuelve_a_seguirlo_al_cruzar_el_umbral() {
        let mut mode = SidebarMode::default();
        assert!(mode.collapsed(900.0));
        assert!(!mode.collapsed(1920.0));

        mode.chosen = Some(true);
        assert!(mode.collapsed(1600.0), "manda lo elegido");
        assert!(mode.collapsed(900.0));
        assert!(
            !mode.collapsed(1920.0),
            "al volver a ensanchar sigue al ancho"
        );

        mode.chosen = Some(false);
        assert!(!mode.collapsed(1920.0));
        assert!(mode.collapsed(900.0));
    }
}
