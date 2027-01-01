//! Panel de inicio: rejilla de widgets que se reordenan por su cabecera y cambian de tamaño, con el
//! resumen de la sesión, la actividad del chat, las plataformas y las clasificaciones.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::chat::image_format;
use crate::views::layout::{Missing, placements, saved_grid};
use crate::views::music::{clock as track_clock, cover, requested_by};
use crate::{
    assets::brand,
    bridge::EngineBridge,
    models::{ACTIVITY_MINUTES, PLATFORMS, UiState, platform_slot},
    router::Destination,
    shell::Shell,
    views::{
        connections::{Tone, status_label},
        panel::panel,
    },
};
use gpui_kit::Image;
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme, Disableable as _, ElementExt as _, Icon, Selectable as _, Sizable as _, StyledExt,
    button::{Button, ButtonVariants as _},
    chart::AreaChart,
    grid_layout::{GridArea, GridLayoutState, grid_layout},
    h_flex,
    tag::Tag,
    v_flex,
};
use gpui_kit::component::{
    avatar::Avatar,
    menu::{DropdownMenu as _, PopupMenuItem},
    progress::Progress,
    slider::{Slider, SliderEvent, SliderState},
};
use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, ParentElement, Pixels, Render,
    SharedString, Size, Styled, Subscription, WeakEntity, Window, div, prelude::*, px, relative,
    rgb,
};
use jiff::tz::TimeZone;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use syon_app::{AvatarKey, ConnectionStatus, RepeatMode};
use syon_domain::Platform;
use syon_engine::PlatformCredentials;

/// Cuántas filas muestra cada clasificación.
const TOP: usize = 5;

/// Por debajo de este ancho de ventana, los widgets se apilan en una columna.
const NARROW: f32 = 960.0;

/// Alto por debajo del cual una cifra del resumen pasa a su forma compacta.
const COMPACT_FIGURE: f32 = 72.0;

/// Ancho mínimo aproximado para mostrar una cuenta por columna.
const ACCOUNT_MIN_WIDTH: f32 = 160.0;

/// Separación horizontal entre cuentas (`gap_3`).
const ACCOUNT_GAP: f32 = 12.0;

/// Columnas para las cuentas según el ancho disponible (como flex-wrap).
fn account_columns(width: f32, count: usize) -> usize {
    if count <= 1 {
        return 1;
    }
    let fit = ((width + ACCOUNT_GAP) / (ACCOUNT_MIN_WIDTH + ACCOUNT_GAP))
        .floor()
        .max(1.0) as usize;
    fit.min(count)
}

/// Columnas del resumen: las cuatro cifras en fila si caben, si no en dos filas o apiladas.
fn summary_columns(width: f32) -> usize {
    if width >= 440.0 {
        4
    } else if width >= 220.0 {
        2
    } else {
        1
    }
}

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
/// Todos los paneles en su sitio de partida: llenan las doce columnas sin huecos.
fn default_areas() -> [GridArea; 7] {
    [
        GridArea::new("account")
            .col_span(4)
            .row_span(3)
            .min_span(3, 3),
        GridArea::new("summary")
            .col(4)
            .col_span(8)
            .row_span(3)
            .min_span(6, 3),
        GridArea::new("activity")
            .row(3)
            .col_span(8)
            .row_span(6)
            .min_span(4, 5),
        GridArea::new("platforms")
            .col(8)
            .row(3)
            .col_span(4)
            .row_span(6)
            .min_span(3, 6),
        GridArea::new("player")
            .row(9)
            .col_span(4)
            .row_span(6)
            .min_span(3, 6),
        GridArea::new("chatters")
            .col(4)
            .row(9)
            .col_span(4)
            .row_span(6)
            .min_span(3, 4),
        GridArea::new("commands")
            .col(8)
            .row(9)
            .col_span(4)
            .row_span(6)
            .min_span(3, 4),
    ]
}

/// Los paneles que hay, en el orden del menú.
const PANELS: [&str; 7] = [
    "account",
    "summary",
    "activity",
    "platforms",
    "player",
    "chatters",
    "commands",
];

/// Icono y título de cada panel.
fn panel_kind(id: &str) -> (IconName, String) {
    match id {
        "account" => (IconName::Users, t!("dashboard-account")),
        "summary" => (IconName::ChartPie, t!("dashboard-summary")),
        "activity" => (IconName::Activity, t!("dashboard-activity")),
        "platforms" => (IconName::Plug, t!("dashboard-platforms")),
        "player" => (IconName::Play, t!("dashboard-player")),
        "chatters" => (IconName::Users, t!("dashboard-top-chatters")),
        _ => (IconName::Terminal, t!("dashboard-top-commands")),
    }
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
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
    zone: TimeZone,
    /// Las plataformas conectadas la última vez que se pidieron las cuentas.
    accounts_for: Vec<Platform>,
    /// Hueco de cada panel en el último dibujo, para adaptar su contenido.
    sizes: HashMap<&'static str, Size<Pixels>>,
    volume: Entity<SliderState>,
    /// Volumen recién soltado que el engine aún no confirmó.
    pending_volume: Option<u8>,
    _volume_events: Subscription,
    _grid_events: Subscription,
    _state: Subscription,
}

impl DashboardView {
    pub(crate) fn new(
        state: Entity<UiState>,
        shell: WeakEntity<Shell>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let current = state.read(cx).music.volume;
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(f32::from(current))
        });
        let volume_events = cx.subscribe(&volume, |this: &mut Self, _, event: &SliderEvent, cx| {
            if let SliderEvent::Release(value) = event {
                let volume = value.end().round().clamp(0.0, 100.0) as u8;
                this.pending_volume = Some(volume);
                if let Err(error) = this.bridge.music_set_volume(volume) {
                    log::warn!("interfaz: no se pudo cambiar el volumen: {error}");
                }
                cx.notify();
            }
        });
        let observe = cx.observe_in(&state, window, |this: &mut Self, state, window, cx| {
            this.sync_volume(state.read(cx).music.volume, window, cx);
            this.refresh_accounts(cx);
            cx.notify();
        });
        let (grid, grid_events) = saved_grid(
            "dashboard",
            default_areas(),
            Missing::Hidden,
            Rc::clone(&bridge),
            cx,
        );
        Self {
            state,
            shell,
            grid,
            bridge,
            credentials,
            _grid_events: grid_events,
            accounts_for: Vec::new(),
            zone: TimeZone::system(),
            _state: observe,
            sizes: HashMap::new(),
            volume,
            pending_volume: None,
            _volume_events: volume_events,
        }
    }

    /// Pone el control en el volumen del engine, salvo que la persona acabe de cambiarlo.
    fn sync_volume(&mut self, volume: u8, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_volume {
            if pending != volume {
                return;
            }
            self.pending_volume = None;
        }
        if self.volume.read(cx).value().end().round() as i64 != i64::from(volume) {
            self.volume.update(cx, |slider, cx| {
                slider.set_value(f32::from(volume), window, cx)
            });
        }
    }

    /// Ancho y alto del hueco del panel `id`; antes del primer dibujo, uno holgado.
    fn room(&self, id: &str) -> (f32, f32) {
        self.sizes.get(id).map_or((640.0, 240.0), |size| {
            (f32::from(size.width), f32::from(size.height))
        })
    }

    /// Envuelve el contenido del panel `id` para medir su hueco.
    fn measured(id: &'static str, content: AnyElement, cx: &Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        div()
            .size_full()
            .min_h(px(0.0))
            .child(content)
            .on_prepaint(move |bounds, _, cx| {
                view.update(cx, |this, cx| {
                    if this.sizes.get(id) != Some(&bounds.size) {
                        this.sizes.insert(id, bounds.size);
                        cx.notify();
                    }
                })
                .ok();
            })
            .into_any_element()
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
                IconName::Activity,
                t!("dashboard-messages"),
                session.total_messages().to_string(),
            ),
            (
                IconName::Users,
                t!("dashboard-participants"),
                session.participants().to_string(),
            ),
            (
                IconName::Terminal,
                t!("dashboard-command-uses"),
                session.command_uses().to_string(),
            ),
            (
                IconName::ChartPie,
                t!("dashboard-active-commands"),
                active.to_string(),
            ),
        ];
        let (width, height) = self.room("summary");
        let columns = summary_columns(width);
        let rows = figures.len().div_ceil(columns);
        let compact = height / (rows as f32) < COMPACT_FIGURE;
        let show_icon = width / columns as f32 >= 130.0;
        let mut grid = v_flex().size_full().gap_2();
        for row in figures.chunks(columns) {
            grid = grid.child(
                h_flex()
                    .flex_1()
                    .min_h(px(0.0))
                    .gap_2()
                    .children(row.iter().map(|(icon, title, value)| {
                        let title = div()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(title.clone());
                        let value = div().font_semibold().child(value.clone());
                        let text = if compact {
                            h_flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_2()
                                .items_center()
                                .child(value.text_lg())
                                .child(title.flex_1().min_w(px(0.0)))
                        } else {
                            v_flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(title)
                                .child(value.text_2xl())
                        };
                        h_flex()
                            .flex_1()
                            .h_full()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .rounded(theme.radius)
                            .bg(theme.muted.opacity(0.5))
                            .when(show_icon, |cell| {
                                cell.child(
                                    div()
                                        .when_else(compact, |d| d.p_1(), |d| d.p_2())
                                        .rounded(theme.radius)
                                        .bg(theme.primary.opacity(0.15))
                                        .child(Icon::new(*icon).size_4().text_color(theme.primary)),
                                )
                            })
                            .child(text)
                    })),
            );
        }
        grid.into_any_element()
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
        let (width, height) = self.room("platforms");
        // Las de `PLATFORMS` y YouTube, que solo se lee y por eso no está en esa lista.
        let count = (PLATFORMS.len() + 1) as f32;
        // Bajo y ancho: las plataformas van lado a lado.
        let side_by_side = height < 76.0 * count && width >= 200.0 * count;
        let row_height = if side_by_side { height } else { height / count };
        let mut list = if side_by_side {
            h_flex().size_full().items_center().gap_4()
        } else {
            v_flex().size_full().justify_center().gap_2()
        };
        for platform in PLATFORMS {
            let row = self.platform_row(platform, row_height, cx);
            list = list.child(
                div()
                    .when(side_by_side, |cell| cell.flex_1())
                    .min_w(px(0.0))
                    .child(row),
            );
        }
        let youtube = self.youtube_row(cx);
        list = list.child(
            div()
                .when(side_by_side, |cell| cell.flex_1())
                .min_w(px(0.0))
                .child(youtube),
        );
        list.into_any_element()
    }

    /// YouTube en el panel: su estado y un acceso para conectar. Con un canal o enlace ya guardado conecta
    /// directamente; sin él, lleva a Ajustes, que es donde se escribe.
    fn youtube_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let status = self
            .state
            .read(cx)
            .connections
            .get(Platform::YouTube)
            .map_or(ConnectionStatus::Disconnected, |entry| entry.status);
        let disconnected = status == ConnectionStatus::Disconnected;
        let (text, tone) = status_label(status);
        let tag = match tone {
            Tone::Good => Tag::success(),
            Tone::Pending => Tag::warning(),
            Tone::Idle => Tag::secondary(),
        }
        .rounded_full()
        .child(text);
        let (name, icon, color) = brand(Platform::YouTube);
        let label = if disconnected {
            t!("settings-connections-connect")
        } else {
            t!("dashboard-manage")
        };
        h_flex()
            .gap_2()
            .items_center()
            .child(Icon::default().path(icon).size_5().text_color(rgb(color)))
            .child(div().flex_1().font_semibold().child(name))
            .child(pressable(
                "press-dashboard-youtube",
                Button::new("dashboard-youtube")
                    .ghost()
                    .xsmall()
                    .label(label)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.open_youtube(disconnected, cx)),
                    ),
            ))
            .child(tag)
    }

    fn open_youtube(&mut self, disconnected: bool, cx: &mut Context<Self>) {
        let video = self
            .state
            .read(cx)
            .settings
            .settings
            .youtube
            .video
            .trim()
            .to_owned();
        if disconnected && !video.is_empty() {
            if let Err(error) = self.bridge.connect_platform(
                Platform::YouTube,
                self.credentials.clone(),
                Some(video),
            ) {
                log::warn!("conexiones: no se pudo conectar: {error}");
            }
            return;
        }
        self.shell
            .update(cx, |shell, cx| shell.select(Destination::Settings, cx))
            .ok();
    }

    fn platform_row(
        &self,
        platform: Platform,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
            .when(height >= 36.0 && total > 0, |row| {
                row.child(bar(share as f32 / 100.0, rgb(color).into(), cx))
            })
            .children((height >= 64.0).then(|| {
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
                    ))
            }))
    }

    /// Pide las cuentas cuando cambian las plataformas conectadas, y los avatares que falten.
    fn refresh_accounts(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let connected: Vec<Platform> = PLATFORMS
            .into_iter()
            .filter(|platform| {
                state
                    .connections
                    .get(*platform)
                    .is_some_and(|entry| matches!(status_label(entry.status).1, Tone::Good))
            })
            .collect();
        let wanted: Vec<AvatarKey> = state
            .accounts
            .iter()
            .filter_map(|account| AvatarKey::new(account.platform, account.user_id.as_deref()?))
            .filter(|key| state.avatars.state(key).is_none())
            .collect();
        if connected != self.accounts_for {
            self.accounts_for = connected;
            if let Err(error) = self.bridge.fetch_accounts() {
                log::warn!("interfaz: no se pudieron pedir las cuentas: {error}");
            }
        }
        if wanted.is_empty() {
            return;
        }
        let bridge = Rc::clone(&self.bridge);
        self.state.update(cx, |state, _| {
            let users = state.avatars.request(wanted);
            if bridge.fetch_avatars(users.clone()).is_err() {
                for key in users {
                    state.avatars.set(key, None);
                }
            }
        });
    }

    /// Las cuentas con sesión, acomodadas en filas tipo flex según el ancho disponible.
    fn account(&self, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let state = self.state.read(cx);
        if state.accounts.is_empty() {
            return empty(IconName::Users, t!("dashboard-no-account"), cx);
        }
        let (width, height) = self.room("account");
        let count = state.accounts.len();
        let columns = account_columns(width, count);
        let rows = count.div_ceil(columns);
        let row_gap = 8.0;
        let row_height =
            ((height - row_gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(20.0);
        let avatar_size = (row_height - 8.0).clamp(20.0, 48.0);
        let two_lines = row_height >= 44.0;
        let mut grid = v_flex().size_full().justify_center().gap_2();
        for chunk in state.accounts.chunks(columns) {
            let empty_slots = columns - chunk.len();
            grid =
                grid.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .children(chunk.iter().map(|account| {
                            let (brand_name, icon, color) = brand(account.platform);
                            let name = SharedString::from(account.name.clone());
                            let mut avatar =
                                Avatar::new().name(name.clone()).with_size(px(avatar_size));
                            let image = account
                                .user_id
                                .as_deref()
                                .and_then(|id| AvatarKey::new(account.platform, id))
                                .and_then(|key| state.avatars.image(&key));
                            if let Some(image) = image {
                                avatar = avatar.src(Arc::new(Image::from_bytes(
                                    image_format(image.format),
                                    image.bytes.to_vec(),
                                )));
                            }
                            let mark = Icon::default().path(icon).size_3().text_color(rgb(color));
                            let title = div().font_semibold().truncate().child(name);
                            let text =
                                if two_lines {
                                    v_flex()
                                        .child(title.when(row_height >= 56.0, |t| t.text_lg()))
                                        .child(h_flex().gap_1().items_center().child(mark).child(
                                            div().text_xs().text_color(muted).child(brand_name),
                                        ))
                                } else {
                                    h_flex().gap_1().items_center().child(mark).child(title)
                                };
                            h_flex()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_2()
                                .items_center()
                                .child(avatar)
                                .child(text.flex_1().min_w(px(0.0)))
                        }))
                        .children((0..empty_slots).map(|_| div().flex_1().min_w(px(0.0)))),
                );
        }
        grid.into_any_element()
    }

    /// El reproductor: como «Sonando ahora», con la carátula y los controles según el hueco. Sin nada que suene se
    /// queda con la carátula vacía y los controles de pausa y salto apagados.
    fn player(&self, cx: &App) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let music = &self.state.read(cx).music;
        let playing = music.now_playing.as_ref();
        let track = playing.map(|playing| &playing.entry.track);
        let (width, height) = self.room("player");
        let paused = playing.is_some_and(|playing| playing.paused);
        let (play_icon, play_tip) = if paused {
            (CatalogIcon::Play, t!("music-resume"))
        } else {
            (CatalogIcon::Pause, t!("music-pause"))
        };
        let volume = self.pending_volume.unwrap_or(music.volume);
        let (shuffle, repeat) = (music.shuffle, music.repeat);
        let (repeat_icon, repeat_tip) = match repeat {
            RepeatMode::Off => (CatalogIcon::Repeat, t!("music-repeat-off")),
            RepeatMode::All => (CatalogIcon::Repeat, t!("music-repeat-all")),
            RepeatMode::One => (CatalogIcon::Repeat1, t!("music-repeat-one")),
        };
        let art = height.min(width * 0.4).clamp(48.0, 280.0);
        let info_width = width - art - 16.0;
        let (pause, skip, previous, mode_shuffle, mode_repeat) = (
            Rc::clone(&self.bridge),
            Rc::clone(&self.bridge),
            Rc::clone(&self.bridge),
            Rc::clone(&self.bridge),
            Rc::clone(&self.bridge),
        );
        let mut info = v_flex()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .justify_center()
            .gap_1();
        match playing {
            Some(playing) => {
                let track = &playing.entry.track;
                let elapsed = playing.position.unwrap_or_default();
                let percent = if track.duration.is_zero() {
                    0.0
                } else {
                    (elapsed.as_secs_f32() / track.duration.as_secs_f32() * 100.0).clamp(0.0, 100.0)
                };
                info = info
                    .child(
                        div()
                            .truncate()
                            .font_semibold()
                            .when(height >= 150.0, |title| title.text_2xl())
                            .child(SharedString::from(track.title.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .text_color(muted)
                            .child(SharedString::from(track.artist.clone())),
                    )
                    .when(height >= 170.0, |info| {
                        info.child(div().truncate().text_sm().text_color(muted).child(t!(
                            "music-requested-by",
                            name = requested_by(&playing.entry)
                        )))
                    })
                    .when(height >= 90.0, |info| {
                        info.child(Progress::new("dashboard-progress").value(percent))
                    })
                    .when(height >= 130.0, |info| {
                        info.child(
                            h_flex()
                                .justify_between()
                                .text_xs()
                                .text_color(muted)
                                .child(track_clock(elapsed))
                                .child(track_clock(track.duration)),
                        )
                    });
            }
            None => {
                info = info.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("music-nothing-playing")),
                );
            }
        }
        let has_track = playing.is_some();
        let info = info.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(pressable(
                    "press-dashboard-previous",
                    Button::new("dashboard-previous")
                        .ghost()
                        .rounded_full()
                        .icon(Icon::new(CatalogIcon::SkipBack))
                        .accessibility_label(t!("music-previous"))
                        .tooltip(t!("music-previous"))
                        .on_click(move |_, _, _| {
                            if let Err(error) = previous.music_previous() {
                                log::warn!("interfaz: no se pudo volver a la anterior: {error}");
                            }
                        }),
                ))
                .child(pressable(
                    "press-dashboard-pause",
                    Button::new("dashboard-pause")
                        .primary()
                        .rounded_full()
                        .icon(Icon::new(play_icon))
                        .tooltip(play_tip)
                        .disabled(!has_track)
                        .on_click(move |_, _, _| {
                            if let Err(error) = pause.music_pause(!paused) {
                                log::warn!("interfaz: no se pudo pausar: {error}");
                            }
                        }),
                ))
                .child(pressable(
                    "press-dashboard-skip",
                    Button::new("dashboard-skip")
                        .ghost()
                        .rounded_full()
                        .icon(Icon::new(CatalogIcon::SkipForward))
                        .tooltip(t!("music-skip"))
                        .disabled(!has_track)
                        .on_click(move |_, _, _| {
                            if let Err(error) = skip.music_skip() {
                                log::warn!("interfaz: no se pudo saltar: {error}");
                            }
                        }),
                ))
                .when(info_width >= 230.0, |controls| {
                    controls
                        .child(pressable(
                            "press-dashboard-shuffle",
                            Button::new("dashboard-shuffle")
                                .ghost()
                                .rounded_full()
                                .selected(shuffle)
                                .icon(Icon::new(CatalogIcon::Shuffle))
                                .accessibility_label(t!("music-shuffle"))
                                .tooltip(t!("music-shuffle"))
                                .on_click(move |_, _, _| {
                                    if let Err(error) = mode_shuffle.music_set_shuffle(!shuffle) {
                                        log::warn!(
                                            "interfaz: no se pudo cambiar el aleatorio: {error}"
                                        );
                                    }
                                }),
                        ))
                        .child(pressable(
                            "press-dashboard-repeat",
                            Button::new("dashboard-repeat")
                                .ghost()
                                .rounded_full()
                                .selected(repeat != RepeatMode::Off)
                                .icon(Icon::new(repeat_icon))
                                .accessibility_label(repeat_tip.clone())
                                .tooltip(repeat_tip)
                                .on_click(move |_, _, _| {
                                    if let Err(error) = mode_repeat.music_set_repeat(repeat.next())
                                    {
                                        log::warn!(
                                            "interfaz: no se pudo cambiar el repetir: {error}"
                                        );
                                    }
                                }),
                        ))
                })
                .when(info_width >= 440.0, |controls| {
                    controls
                        .child(
                            Icon::new(if volume == 0 {
                                CatalogIcon::VolumeX
                            } else {
                                CatalogIcon::Volume2
                            })
                            .size_4()
                            .text_color(muted),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(Slider::new(&self.volume)),
                        )
                        .child(div().w(px(40.0)).text_sm().child(format!("{volume}%")))
                }),
        );
        h_flex()
            .size_full()
            .gap_4()
            .items_center()
            .child(cover(&self.state, track, art, cx))
            .child(info)
            .into_any_element()
    }

    /// Pone o quita el panel `id` y guarda cómo queda. Uno nuevo entra debajo de los que hay.
    fn toggle_panel(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut areas = self.grid.read(cx).areas().to_vec();
        if let Some(index) = areas.iter().position(|area| *area.id == *id) {
            // Sin paneles lo guardado quedaría vacío, que significa «la disposición de partida».
            if areas.len() == 1 {
                return;
            }
            areas.remove(index);
        } else if let Some(mut area) = default_areas().into_iter().find(|area| *area.id == *id) {
            area.col = 0;
            area.row = areas
                .iter()
                .map(|area| area.row + area.row_span)
                .max()
                .unwrap_or(0);
            areas.push(area);
        }
        self.grid.update(cx, |grid, cx| grid.set_areas(areas, cx));
        // `set_areas` no avisa: se guarda aquí.
        let saved = placements(self.grid.read(cx).areas());
        if let Err(error) = self.bridge.save_widget_layout("dashboard", saved) {
            log::warn!("interfaz: no se pudo guardar la disposición: {error}");
        }
        cx.notify();
    }

    /// El botón con el menú de paneles, marcados los que están puestos.
    fn panels_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        let shown: Vec<String> = self
            .grid
            .read(cx)
            .areas()
            .iter()
            .map(|area| area.id.to_string())
            .collect();
        pressable(
            "press-dashboard-panels",
            Button::new("dashboard-panels")
                .small()
                .icon(IconName::Plus)
                .label(t!("dashboard-add-panel"))
                .dropdown_menu(move |mut menu, _, _| {
                    for area in default_areas() {
                        let id = area.id.to_string();
                        let checked = shown.contains(&id);
                        let view = view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(panel_kind(&id).1)
                                .checked(checked)
                                .on_click(move |_, _, cx| {
                                    view.update(cx, |this, cx| this.toggle_panel(&id, cx)).ok();
                                }),
                        );
                    }
                    menu
                }),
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
        let mut platforms = Some(self.platforms(cx));
        let menu = self.panels_menu(cx);
        let narrow = window.viewport_size().width < px(NARROW);
        let mut grid = grid_layout("dashboard-grid", &self.grid, cx)
            .accessibility_label(t!("nav-dashboard"))
            .w_full()
            .gap_3();
        // Solo se dibujan los paneles puestos.
        for id in PANELS {
            if self.grid.read(cx).area(id).is_none() {
                continue;
            }
            let content = match id {
                "account" => self.account(cx),
                "summary" => self.summary(cx),
                "activity" => self.activity(cx),
                "platforms" => match platforms.take() {
                    Some(platforms) => platforms,
                    None => continue,
                },
                "player" => self.player(cx),
                "chatters" => self.top_chatters(cx),
                _ => self.top_commands(cx),
            };
            let (icon, title) = panel_kind(id);
            let content = Self::measured(id, content, cx);
            grid = grid.item(panel(&self.grid, id, icon, title, content, cx));
        }
        let grid = grid.when(narrow, |grid| grid.reflow(1));
        let state = self.grid.clone();
        let bridge = Rc::clone(&self.bridge);
        v_flex()
            .id("dashboard")
            .size_full()
            .px_4()
            .pb_4()
            .gap_2()
            .overflow_y_scrollbar()
            .child(
                h_flex().justify_end().gap_2().child(menu).child(pressable(
                    "press-dashboard-reset",
                    Button::new("dashboard-reset")
                        .ghost()
                        .small()
                        .label(t!("dashboard-reset-layout"))
                        .on_click(move |_, _, cx| {
                            state.update(cx, |grid, cx| grid.set_areas(default_areas(), cx));
                            if let Err(error) = bridge.save_widget_layout("dashboard", Vec::new()) {
                                log::warn!(
                                    "interfaz: no se pudo restablecer la disposición: {error}"
                                );
                            }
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
    fn el_resumen_reduce_columnas_al_estrecharse() {
        assert_eq!(summary_columns(800.0), 4);
        assert_eq!(summary_columns(300.0), 2);
        assert_eq!(summary_columns(150.0), 1);
    }

    #[test]
    fn las_cuentas_se_reparten_en_columnas_segun_el_ancho() {
        assert_eq!(account_columns(420.0, 2), 2);
        assert_eq!(account_columns(300.0, 2), 1);
        assert_eq!(account_columns(420.0, 3), 2);
        assert_eq!(account_columns(420.0, 1), 1);
    }

    #[test]
    fn el_porcentaje_no_divide_por_cero() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(1, 4), 25);
    }
}
