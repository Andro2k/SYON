//! Panel de inicio: rejilla de widgets que se reordenan por su cabecera y cambian de tamaño, con el
//! resumen de la sesión, la actividad del chat, las plataformas y las clasificaciones.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    assets::brand,
    models::{ACTIVITY_MINUTES, PLATFORMS, UiState, platform_slot},
    router::Destination,
    shell::Shell,
    views::connections::{Tone, status_label},
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Icon, Sizable as _, StyledExt,
    button::{Button, ButtonVariants as _},
    chart::AreaChart,
    grid_layout::{GridArea, GridItem, GridLayoutState, grid_drag_handle, grid_layout},
    h_flex,
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, WeakEntity, Window, div, prelude::*, px, relative, rgb,
};
use jiff::tz::TimeZone;
use syon_domain::Platform;

/// Cuántas filas muestra cada clasificación.
const TOP: usize = 5;

/// Por debajo de este ancho de ventana, los widgets se apilan en una columna.
const NARROW: f32 = 960.0;

/// Porcentaje entero de `part` sobre `total`; 0 si no hay nada.
fn percent(part: u64, total: u64) -> u64 {
    (part * 100).checked_div(total).unwrap_or(0)
}

/// Hora local `HH:MM`; vacía si el instante no se puede representar.
fn clock(unix_ms: i64, zone: &TimeZone) -> String {
    jiff::Timestamp::from_millisecond(unix_ms)
        .map(|instant| {
            instant
                .to_zoned_datetime(zone.clone())
                .strftime("%H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Disposición de partida, sobre 12 columnas.
fn default_areas() -> [GridArea; 5] {
    [
        GridArea::new("summary")
            .col_span(12)
            .row_span(3)
            .min_span(6, 3),
        GridArea::new("activity")
            .row(3)
            .col_span(8)
            .row_span(7)
            .min_span(4, 5),
        GridArea::new("platforms")
            .col(8)
            .row(3)
            .col_span(4)
            .row_span(7)
            .min_span(3, 6),
        GridArea::new("chatters")
            .row(10)
            .col_span(6)
            .row_span(6)
            .min_span(3, 4),
        GridArea::new("commands")
            .col(6)
            .row(10)
            .col_span(6)
            .row_span(6)
            .min_span(3, 4),
    ]
}

/// Icono y texto centrados para un widget sin datos.
fn empty(icon: IconName, text: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            div()
                .p_2()
                .rounded(theme.radius)
                .bg(theme.muted)
                .child(Icon::new(icon).size_5().text_color(theme.muted_foreground)),
        )
        .child(div().text_color(theme.muted_foreground).child(text))
        .into_any_element()
}

/// Barra de proporción; `ratio` va de 0 a 1.
fn bar(ratio: f32, color: Hsla, cx: &App) -> impl IntoElement {
    div()
        .h(px(6.0))
        .w_full()
        .rounded_full()
        .bg(cx.theme().muted)
        .child(div().h_full().rounded_full().bg(color).w(relative(ratio)))
}

/// Vista del panel de inicio.
pub(crate) struct DashboardView {
    state: Entity<UiState>,
    shell: WeakEntity<Shell>,
    grid: Entity<GridLayoutState>,
    zone: TimeZone,
    _state: Subscription,
}

impl DashboardView {
    pub(crate) fn new(
        state: Entity<UiState>,
        shell: WeakEntity<Shell>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        let grid = cx.new(|cx| GridLayoutState::new(cx).default_areas(default_areas()));
        Self {
            state,
            shell,
            grid,
            zone: TimeZone::system(),
            _state: observe,
        }
    }

    /// Un widget: la cabecera es el asa para arrastrarlo y el cuerpo va sobre el fondo de la ventana.
    fn widget(
        &self,
        id: &'static str,
        icon: IconName,
        title: String,
        content: AnyElement,
        cx: &App,
    ) -> GridItem {
        let theme = cx.theme();
        let radius = theme.radius_lg;
        let header = grid_drag_handle(&self.grid, id)
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1p5()
            .cursor_grab()
            .child(Icon::new(icon).size_4().text_color(theme.muted_foreground))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_semibold()
                    .child(title.clone()),
            )
            .child(
                Icon::new(IconName::GripVertical)
                    .size_4()
                    .text_color(theme.muted_foreground),
            );
        GridItem::new(id)
            .drag_handle_only(true)
            .accessibility_label(title)
            .rounded(radius)
            .child(
                v_flex()
                    .size_full()
                    .overflow_hidden()
                    .p_1()
                    .gap_1()
                    .rounded(radius)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.muted)
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_hidden()
                            .p_3()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background)
                            .child(content),
                    ),
            )
    }

    /// Las cuatro cifras de la sesión, separadas por una línea.
    fn summary(&self, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let state = self.state.read(cx);
        let session = &state.session;
        let active = state
            .settings
            .settings
            .chat
            .commands
            .iter()
            .filter(|command| command.enabled)
            .count();
        let figures = [
            (
                t!("dashboard-messages"),
                session.total_messages().to_string(),
            ),
            (
                t!("dashboard-participants"),
                session.participants().to_string(),
            ),
            (
                t!("dashboard-command-uses"),
                session.command_uses().to_string(),
            ),
            (t!("dashboard-active-commands"), active.to_string()),
        ];
        h_flex()
            .size_full()
            .items_center()
            .children(
                figures
                    .into_iter()
                    .enumerate()
                    .map(|(index, (title, value))| {
                        v_flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .px_3()
                            .when(index > 0, |this| {
                                this.border_l_1().border_color(theme.border)
                            })
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(title),
                            )
                            .child(div().text_2xl().font_semibold().child(value))
                    }),
            )
            .into_any_element()
    }

    /// Mensajes por minuto de cada plataforma.
    fn activity(&self, cx: &App) -> AnyElement {
        let points: Vec<_> = self
            .state
            .read(cx)
            .session
            .activity()
            .into_iter()
            .map(|(unix_ms, counts)| (clock(unix_ms, &self.zone), counts))
            .collect();
        if points.is_empty() {
            return empty(IconName::Activity, t!("dashboard-no-activity"), cx);
        }
        let mut chart = AreaChart::new(points)
            .x(|(time, _): &(String, [u64; PLATFORMS.len()])| time.clone())
            .linear()
            .tick_margin((ACTIVITY_MINUTES / 6) as usize)
            .y_axis(true)
            .accessibility_label(t!("dashboard-activity"));
        let mut legend = h_flex().gap_3().text_sm();
        for platform in PLATFORMS {
            let (name, _, color) = brand(platform);
            let color: Hsla = rgb(color).into();
            let slot = platform_slot(platform);
            chart = chart
                .y(move |(_, counts)| counts[slot] as f64)
                .stroke(color)
                .fill(color.opacity(0.18))
                .name(SharedString::from(name));
            legend = legend.child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(div().size_2().rounded_full().bg(color))
                    .child(name),
            );
        }
        v_flex()
            .size_full()
            .gap_2()
            .child(legend)
            .child(div().flex_1().min_h(px(0.0)).child(chart))
            .into_any_element()
    }

    /// Estado de cada plataforma y su parte de los mensajes.
    fn platforms(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = v_flex().size_full().gap_4();
        for platform in PLATFORMS {
            list = list.child(self.platform_row(platform, cx));
        }
        list.into_any_element()
    }

    fn platform_row(&self, platform: Platform, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let (count, total) = (
            state.session.messages(platform),
            state.session.total_messages(),
        );
        let status = state
            .connections
            .get(platform)
            .map(|entry| status_label(entry.status));
        let (name, icon, color) = brand(platform);
        let tag = status.map(|(text, tone)| {
            match tone {
                Tone::Good => Tag::success(),
                Tone::Pending => Tag::warning(),
                Tone::Idle => Tag::secondary(),
            }
            .rounded_full()
            .child(text)
        });
        let share = percent(count, total);
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(Icon::default().path(icon).size_5().text_color(rgb(color)))
                    .child(div().flex_1().font_semibold().child(name))
                    .children(tag),
            )
            .child(bar(share as f32 / 100.0, rgb(color).into(), cx))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(t!(
                                "dashboard-platform-messages",
                                count = count,
                                percent = share
                            )),
                    )
                    .child(pressable(
                        ("press-dashboard-manage", platform as usize),
                        Button::new(("dashboard-manage", platform as usize))
                            .ghost()
                            .xsmall()
                            .label(t!("dashboard-manage"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shell
                                    .update(cx, |shell, cx| shell.select(Destination::Settings, cx))
                                    .ok();
                            })),
                    )),
            )
    }

    fn top_chatters(&self, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let top = self.state.read(cx).session.top_chatters(TOP);
        if top.is_empty() {
            return empty(IconName::Users, t!("dashboard-no-chatters"), cx);
        }
        v_flex()
            .size_full()
            .gap_2()
            .children(
                top.into_iter()
                    .enumerate()
                    .map(|(index, (platform, name, count))| {
                        let (_, icon, color) = brand(platform);
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().w_5().text_color(muted).child((index + 1).to_string()))
                            .child(Icon::default().path(icon).size_4().text_color(rgb(color)))
                            .child(div().flex_1().truncate().child(name.to_owned()))
                            .child(div().font_semibold().child(count.to_string()))
                    }),
            )
            .into_any_element()
    }

    fn top_commands(&self, cx: &App) -> AnyElement {
        let primary = cx.theme().primary;
        let state = self.state.read(cx);
        let prefix = &state.settings.settings.chat.prefix;
        let top = state.session.top_commands(TOP);
        if top.is_empty() {
            return empty(IconName::Terminal, t!("dashboard-no-commands"), cx);
        }
        let max = top.first().map_or(1, |(_, count)| *count);
        v_flex()
            .size_full()
            .gap_2()
            .children(top.into_iter().map(|(name, count)| {
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().truncate().child(format!("{prefix}{name}")))
                            .child(div().font_semibold().child(count.to_string())),
                    )
                    .child(bar(count as f32 / max as f32, primary, cx))
            }))
            .into_any_element()
    }
}

impl Render for DashboardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let platforms = self.platforms(cx);
        let cx: &App = cx;
        let narrow = window.viewport_size().width < px(NARROW);
        let grid = grid_layout("dashboard-grid", &self.grid, cx)
            .accessibility_label(t!("nav-dashboard"))
            .w_full()
            .item(self.widget(
                "summary",
                IconName::ChartPie,
                t!("dashboard-summary"),
                self.summary(cx),
                cx,
            ))
            .item(self.widget(
                "activity",
                IconName::Activity,
                t!("dashboard-activity"),
                self.activity(cx),
                cx,
            ))
            .item(self.widget(
                "platforms",
                IconName::Plug,
                t!("dashboard-platforms"),
                platforms,
                cx,
            ))
            .item(self.widget(
                "chatters",
                IconName::Users,
                t!("dashboard-top-chatters"),
                self.top_chatters(cx),
                cx,
            ))
            .item(self.widget(
                "commands",
                IconName::Terminal,
                t!("dashboard-top-commands"),
                self.top_commands(cx),
                cx,
            ))
            .when(narrow, |grid| grid.reflow(1));
        let state = self.grid.clone();
        v_flex()
            .id("dashboard")
            .size_full()
            .px_4()
            .pb_4()
            .gap_2()
            .overflow_y_scroll()
            .child(
                h_flex().justify_end().child(pressable(
                    "press-dashboard-reset",
                    Button::new("dashboard-reset")
                        .ghost()
                        .small()
                        .label(t!("dashboard-reset-layout"))
                        .on_click(move |_, _, cx| {
                            state.update(cx, |grid, cx| grid.set_areas(default_areas(), cx));
                        }),
                )),
            )
            .child(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_porcentaje_no_divide_por_cero() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(1, 4), 25);
    }
}
