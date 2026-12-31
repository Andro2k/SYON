//! Pantalla de Música (diseño 011 y diseño 016): lo que suena con pausa, salto y volumen, pedir una pista, la cola y las
//! playlists.
//!
//! La vista solo manda órdenes al puente y dibuja los modelos: el engine decide qué entra en la cola, valida los nombres
//! de las playlists y guarda todo. Lo que suena, la cola y el volumen llegan por el hilo de estado del puente (cada
//! 250 ms); las playlists y el aviso de la última orden, cuando el puente termina de leerlas o de ejecutarla.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::music_limits::MusicLimitsPanel;
use crate::views::output_device::output_device_picker;
use crate::views::{
    grid_fillers,
    layout::{Missing, saved_grid},
    panel::panel,
    playlist::PlaylistDialog,
};
use crate::{
    bridge::EngineBridge,
    models::{MusicFeedback, MusicModel, UiState},
};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _,
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    grid_layout::{GridArea, GridLayoutState, grid_layout},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    progress::Progress,
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    tag::Tag,
    v_flex,
};
use gpui_kit::{
    App, ClipboardItem, Context, Div, Entity, IntoElement, ObjectFit, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div, img, prelude::*, px,
};
use std::{io, path::Path, rc::Rc, time::Duration};
use syon_app::{OverlayMusicLayout, QueueEntry, RepeatMode, Track, VideoId};

/// Pistas de la cola de las que se pide la carátula.
const QUEUE_COVERS: usize = 10;
/// Por debajo de este ancho de ventana, los widgets se apilan en una columna.
const NARROW: f32 = 1100.0;

/// Disposición de partida, sobre 12 columnas y 16 filas, en tres columnas de cuatro: a la izquierda, pedir una pista
/// y las tendencias; en medio, las recientes a toda la altura bajo lo que suena (que ocupa las ocho columnas de la
/// izquierda y el medio); a la derecha, la cola y las playlists.
fn default_areas() -> [GridArea; 6] {
    [
        GridArea::new("now").col_span(8).row_span(6).min_span(5, 6),
        GridArea::new("request")
            .row(6)
            .col_span(4)
            .row_span(3)
            .min_span(4, 3),
        GridArea::new("recent")
            .col(4)
            .row(6)
            .col_span(4)
            .row_span(10)
            .min_span(3, 6),
        GridArea::new("queue")
            .col(8)
            .col_span(4)
            .row_span(8)
            .min_span(3, 5),
        GridArea::new("trending")
            .row(9)
            .col_span(4)
            .row_span(7)
            .min_span(4, 4),
        GridArea::new("playlists")
            .col(8)
            .row(8)
            .col_span(4)
            .row_span(8)
            .min_span(3, 4),
    ]
}

/// Una duración como `m:ss`, o `h:mm:ss` si pasa de una hora.
pub(super) fn clock(duration: Duration) -> String {
    let total = duration.as_secs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Quién pidió la pista: el nombre en el chat o, si la puso el streamer, esa palabra.
pub(super) fn requested_by(entry: &QueueEntry) -> String {
    entry
        .requester
        .as_ref()
        .map_or_else(|| t!("music-streamer"), |requester| requester.name.clone())
}

/// Marco común de las tarjetas.
/// Nombre de un tamaño del overlay de música.
fn layout_label(layout: OverlayMusicLayout) -> String {
    match layout {
        OverlayMusicLayout::Wide => t!("music-overlay-layout-wide"),
        OverlayMusicLayout::Square => t!("music-overlay-layout-square"),
        OverlayMusicLayout::Compact => t!("music-overlay-layout-compact"),
        OverlayMusicLayout::Bar => t!("music-overlay-layout-bar"),
    }
}

fn card(cx: &App) -> Div {
    v_flex()
        .w_full()
        .min_w(px(0.0))
        .gap_2()
        .p_3()
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
}

/// Alto de la carátula de una pista reciente y ancho mínimo de su columna.
const RECENT: f32 = 96.0;
/// Lado de la carátula de lo que suena, igual a la altura de los datos y controles de al lado.
const NOW: f32 = 172.0;
/// Lado de la portada de una playlist.
const TILE: f32 = 132.0;
/// Primer número de los botones de «añadir a una playlist» de las recientes: los de la cola usan su posición (desde 1) y el
/// de lo que suena el 0, así que ningún identificador se repite.
const RECENT_SAVE: usize = 100_000;

/// La pista de la cola que se está arrastrando.
#[derive(Clone)]
struct DraggedTrack {
    position: usize,
    id: VideoId,
    title: SharedString,
}

impl Render for DraggedTrack {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_3()
            .py_1()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.primary)
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_sm()
            .child(self.title.clone())
    }
}

/// La carátula de `track` en un cuadrado de `size` píxeles, o un recuadro con una nota si aún no está.
pub(super) fn cover(state: &Entity<UiState>, track: Option<&Track>, size: f32, cx: &App) -> Div {
    let theme = cx.theme();
    let frame = div()
        .size(px(size))
        .flex_none()
        .rounded_lg()
        .overflow_hidden()
        .bg(theme.muted);
    let path = track
        .and_then(|track| state.read(cx).covers.path(&track.id))
        .map(Path::to_path_buf);
    match path {
        Some(path) => frame.child(img(path).size_full().object_fit(ObjectFit::Cover)),
        None => frame
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.muted_foreground)
            .child("♪"),
    }
}

/// Vista de la pantalla de música.
pub(crate) struct MusicView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    request: Entity<InputState>,
    new_playlist: Entity<InputState>,
    volume: Entity<SliderState>,
    grid: Entity<GridLayoutState>,
    /// Volumen que la persona acaba de soltar y el engine aún no confirmó: mientras tanto el control no vuelve atrás.
    pending_volume: Option<u8>,
    /// Por qué no se pudo lanzar la última orden (el hilo no arrancó).
    launch_error: Option<String>,
    /// La dirección del overlay se acaba de copiar.
    copied: bool,
    limits: Entity<MusicLimitsPanel>,
    /// La pista que sonaba cuando se pidieron por última vez las recientes y el ranking (`None` si aún no se pidieron):
    /// cuando cambia, vuelven a pedirse.
    last_track: Option<Option<VideoId>>,
    /// Si la música estaba disponible la última vez que cambió el estado.
    was_available: bool,
    /// El aviso que había cuando la música pasó a estar disponible; deja de mostrarse.
    stale_feedback: Option<MusicFeedback>,
    _observe: Subscription,
    _volume_events: Subscription,
    _grid_events: Subscription,
    _enter: [Subscription; 2],
}

impl MusicView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let request =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("music-request-hint")));
        let new_playlist =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("music-playlist-name-hint")));
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(0.0)
        });
        let (grid, grid_events) = saved_grid(
            "music",
            default_areas(),
            Missing::Shown,
            Rc::clone(&bridge),
            cx,
        );
        let observe = cx.observe_in(&state, window, |this, state, window, cx| {
            this.sync_volume(state.read(cx).music.volume, window, cx);
            this.reload_when_available(cx);
            this.refresh_history(cx);
            this.request_covers(cx);
            cx.notify();
        });
        let volume_events = cx.subscribe(&volume, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Release(value) = event {
                let volume = value.end().round().clamp(0.0, 100.0) as u8;
                this.pending_volume = Some(volume);
                let result = this.bridge.music_set_volume(volume);
                this.note(result);
                cx.notify();
            }
        });
        let enter = [
            cx.subscribe_in(
                &request,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.submit_request(window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &new_playlist,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.submit_new_playlist(window, cx);
                    }
                },
            ),
        ];
        let was_available = state.read(cx).music.available;
        let limits = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| MusicLimitsPanel::new(state, bridge, cx))
        };
        let mut view = Self {
            limits,
            state,
            bridge,
            request,
            new_playlist,
            volume,
            grid,
            pending_volume: None,
            launch_error: None,
            copied: false,
            last_track: None,
            was_available,
            stale_feedback: None,
            _observe: observe,
            _volume_events: volume_events,
            _grid_events: grid_events,
            _enter: enter,
        };
        let result = view.bridge.load_music_library(None);
        view.note(result);
        view.refresh_history(cx);
        let current = view.state.read(cx).music.volume;
        view.sync_volume(current, window, cx);
        view
    }

    /// Guarda el motivo si la orden no se pudo lanzar; si salió, borra el anterior.
    fn note(&mut self, result: io::Result<()>) {
        self.launch_error = result
            .err()
            .map(|error| t!("music-launch-failed", error = error.to_string()));
    }

    /// Pone el control de volumen en el que dice el engine, salvo que la persona acabe de cambiarlo.
    fn sync_volume(&mut self, volume: u8, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_volume {
            if pending != volume {
                return;
            }
            self.pending_volume = None;
        }
        let current = self.volume.read(cx).value().end().round() as i64;
        if current != i64::from(volume) {
            self.volume.update(cx, |slider, cx| {
                slider.set_value(f32::from(volume), window, cx)
            });
        }
    }

    /// Texto de un campo, sin espacios en los bordes.
    fn text(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().trim().to_owned()
    }

    /// Vacía un campo.
    fn clear(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }

    /// Guarda el tamaño del overlay de música; la página lo aplica en vivo.
    fn save_music_layout(&mut self, layout: OverlayMusicLayout, cx: &mut Context<Self>) {
        let mut overlay = self.state.read(cx).settings.settings.overlay.clone();
        overlay.music.layout = layout;
        self.launch_error = self
            .bridge
            .save_overlay(overlay)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }

    fn submit_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = Self::text(&self.request, cx);
        if text.is_empty() {
            return;
        }
        let result = self.bridge.music_request(text);
        self.note(result);
        Self::clear(&self.request, window, cx);
        cx.notify();
    }

    fn submit_new_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = Self::text(&self.new_playlist, cx);
        if name.is_empty() {
            return;
        }
        let result = self.bridge.create_playlist(name);
        self.note(result);
        Self::clear(&self.new_playlist, window, cx);
        cx.notify();
    }

    /// Si la música acaba de pasar a estar disponible (se activó con SYON abierto, o tardó en arrancar), lo
    /// que se pidió al crear la pantalla se contestó «desactivada»: se vuelve a pedir y se olvida ese aviso.
    fn reload_when_available(&mut self, cx: &mut Context<Self>) {
        let available = self.state.read(cx).music.available;
        let was_available = std::mem::replace(&mut self.was_available, available);
        if !available || was_available {
            return;
        }
        self.stale_feedback = self.state.read(cx).music_library.feedback().cloned();
        self.last_track = None;
        let result = self.bridge.load_music_library(None);
        self.note(result);
    }

    /// Vuelve a leer las pistas recientes y el ranking cuando cambia la pista que suena (y la primera vez).
    fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let current = self
            .state
            .read(cx)
            .music
            .now_playing
            .as_ref()
            .map(|playing| playing.entry.track.id.clone());
        if self.last_track.as_ref() == Some(&current) {
            return;
        }
        self.last_track = Some(current);
        if let Err(error) = self.bridge.load_music_history() {
            self.note(Err(error));
        }
    }

    /// Pide al engine las carátulas que se van a dibujar y aún no se han pedido.
    fn request_covers(&mut self, cx: &mut Context<Self>) {
        let wanted: Vec<Track> = {
            let model = self.state.read(cx);
            let mut wanted = Vec::new();
            if let Some(playing) = &model.music.now_playing {
                wanted.push(playing.entry.track.clone());
            }
            wanted.extend(
                model
                    .music
                    .queue
                    .iter()
                    .take(QUEUE_COVERS)
                    .map(|entry| entry.track.clone()),
            );
            wanted.extend(model.music_history.recent.iter().cloned());
            wanted.extend(model.music_history.top.iter().map(|top| top.track.clone()));
            let library = model.music_library.data();
            wanted.extend(library.previews.values().flatten().cloned());
            if let Some(open) = &library.selected {
                wanted.extend(open.tracks.iter().cloned());
            }
            wanted
        };
        let to_fetch = self
            .state
            .update(cx, |state, _| state.covers.request(wanted));
        if to_fetch.is_empty() {
            return;
        }
        if let Err(error) = self.bridge.fetch_covers(to_fetch) {
            self.note(Err(error));
        }
    }

    fn now_playing(&self, music: &MusicModel, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let playing = music.now_playing.as_ref();
        let paused = playing.is_some_and(|playing| playing.paused);
        let has_track = playing.is_some();

        let mut info = v_flex()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(NOW))
            .justify_between();
        match playing {
            Some(playing) => {
                let track = &playing.entry.track;
                let mut title = h_flex().gap_2().items_center().child(
                    div()
                        .text_2xl()
                        .font_semibold()
                        .truncate()
                        .child(SharedString::from(track.title.clone())),
                );
                if playing.paused {
                    title = title.child(Tag::warning().child(t!("music-paused")));
                }
                let elapsed = playing.position.unwrap_or_default();
                let percent = if track.duration.is_zero() {
                    0.0
                } else {
                    (elapsed.as_secs_f32() / track.duration.as_secs_f32() * 100.0).clamp(0.0, 100.0)
                };
                info = info
                    .child(title)
                    .child(
                        div()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(track.artist.clone())),
                    )
                    .child(div().text_sm().text_color(muted).child(t!(
                        "music-requested-by",
                        name = requested_by(&playing.entry)
                    )))
                    .child(Progress::new("music-progress").value(percent))
                    .child(
                        h_flex()
                            .justify_between()
                            .text_xs()
                            .text_color(muted)
                            .child(clock(elapsed))
                            .child(clock(track.duration)),
                    );
            }
            None => {
                info = info.child(div().text_color(muted).child(t!("music-nothing-playing")));
            }
        }
        let volume = self.pending_volume.unwrap_or(music.volume);
        let (play_icon, play_tip) = if paused {
            (CatalogIcon::Play, t!("music-resume"))
        } else {
            (CatalogIcon::Pause, t!("music-pause"))
        };
        let (shuffle, repeat) = (music.shuffle, music.repeat);
        let (repeat_icon, repeat_tip) = match repeat {
            RepeatMode::Off => (CatalogIcon::Repeat, t!("music-repeat-off")),
            RepeatMode::All => (CatalogIcon::Repeat, t!("music-repeat-all")),
            RepeatMode::One => (CatalogIcon::Repeat1, t!("music-repeat-one")),
        };
        let mut controls = h_flex()
            .gap_2()
            .items_center()
            .child(pressable(
                "press-music-previous",
                Button::new("music-previous")
                    .ghost()
                    .large()
                    .rounded_full()
                    .icon(Icon::new(CatalogIcon::SkipBack))
                    .accessibility_label(t!("music-previous"))
                    .tooltip(t!("music-previous"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.music_previous();
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-music-pause",
                Button::new("music-pause")
                    .primary()
                    .large()
                    .rounded_full()
                    .icon(Icon::new(play_icon))
                    .tooltip(play_tip)
                    .disabled(!has_track)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.music_pause(!paused);
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-music-skip",
                Button::new("music-skip")
                    .ghost()
                    .large()
                    .rounded_full()
                    .icon(Icon::new(CatalogIcon::SkipForward))
                    .tooltip(t!("music-skip"))
                    .disabled(!has_track)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.bridge.music_skip();
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-music-shuffle",
                Button::new("music-shuffle")
                    .ghost()
                    .rounded_full()
                    .selected(shuffle)
                    .icon(Icon::new(CatalogIcon::Shuffle))
                    .accessibility_label(t!("music-shuffle"))
                    .tooltip(t!("music-shuffle"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.music_set_shuffle(!shuffle);
                        this.note(result);
                        cx.notify();
                    })),
            ))
            .child(pressable(
                "press-music-repeat",
                Button::new("music-repeat")
                    .ghost()
                    .rounded_full()
                    .selected(repeat != RepeatMode::Off)
                    .icon(Icon::new(repeat_icon))
                    .accessibility_label(repeat_tip.clone())
                    .tooltip(repeat_tip)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.music_set_repeat(repeat.next());
                        this.note(result);
                        cx.notify();
                    })),
            ));
        if let Some(playing) = playing {
            let (names, open) = self.playlist_targets(cx);
            controls =
                controls.child(self.save_button(0, playing.entry.track.clone(), &names, &open, cx));
        }
        // El volumen y la salida van en su propia línea: junto a los botones, el deslizador se encogía.
        let sound = h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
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
                    .w(px(160.0))
                    .flex_shrink_0()
                    .child(Slider::new(&self.volume)),
            )
            .child(div().w(px(44.0)).text_sm().child(format!("{volume}%")))
            .child({
                let current = self
                    .state
                    .read(cx)
                    .settings
                    .settings
                    .music
                    .output_device
                    .clone();
                let bridge = self.bridge.clone();
                output_device_picker("music-output", current, move |name| {
                    if let Err(error) =
                        bridge.save_music_options(move |music| music.output_device = name)
                    {
                        log::warn!("música: no se pudo guardar la salida de audio: {error}");
                    }
                })
            });
        info = info.child(controls).child(sound);

        let mut left = v_flex().gap_2().child(
            h_flex()
                .gap_4()
                .items_start()
                .child(cover(
                    &self.state,
                    playing.map(|playing| &playing.entry.track),
                    NOW,
                    cx,
                ))
                .child(info),
        );
        if let Some(failure) = &music.failure {
            left = left.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(t!("music-last-failure", reason = failure.as_str())),
            );
        }

        left
    }

    /// Los nombres de las playlists y la que está abierta, para los menús de «añadir a una playlist».
    fn playlist_targets(&self, cx: &App) -> (Rc<[String]>, Option<String>) {
        let library = self.state.read(cx).music_library.data();
        let names = library
            .playlists
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect();
        let open = library.selected.as_ref().map(|open| open.name.clone());
        (names, open)
    }

    /// Cuadrícula de las últimas pistas con su carátula; tocar la carátula la pone en la cola y el botón la añade a una
    /// playlist.
    fn recent_card(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let recent = self.state.read(cx).music_history.recent.clone();
        let panel = v_flex().gap_2();
        if recent.is_empty() {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("music-recent-empty")),
            );
        }
        let (names, open) = self.playlist_targets(cx);
        // Caben las que dé el ancho y se reparten la fila entera.
        let mut grid = h_flex().w_full().items_start().gap_3().flex_wrap();
        for (index, track) in recent.into_iter().take(6).enumerate() {
            let cover = cover(&self.state, Some(&track), RECENT, cx).w_full();
            let caption = SharedString::from(track.title.clone());
            let save = self.save_button(RECENT_SAVE + index, track.clone(), &names, &open, cx);
            grid = grid.child(
                v_flex()
                    .flex_1()
                    .min_w(px(RECENT))
                    .overflow_hidden()
                    .gap_1()
                    .child(
                        div()
                            .id(("music-recent", index))
                            .w_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let result = this.bridge.music_enqueue(track.clone());
                                this.note(result);
                                cx.notify();
                            }))
                            .child(cover),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_xs()
                                    .truncate()
                                    .child(caption),
                            )
                            .child(save),
                    ),
            );
        }
        panel.child(grid.children(grid_fillers(RECENT)))
    }

    /// Las pistas que más veces sonaron, con su puesto; tocar una la pone en la cola.
    fn trending_card(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let secondary = cx.theme().secondary;
        let top = self.state.read(cx).music_history.top.clone();
        let mut panel = v_flex().gap_2();
        if top.is_empty() {
            return panel.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("music-trending-empty")),
            );
        }
        for (index, item) in top.into_iter().enumerate() {
            let cover = cover(&self.state, Some(&item.track), 40.0, cx);
            let label = SharedString::from(format!("{} - {}", item.track.title, item.track.artist));
            let plays = t!("music-plays", count = item.plays);
            let track = item.track;
            panel = panel.child(
                h_flex()
                    .id(("music-trending", index))
                    .gap_3()
                    .items_center()
                    .p_2()
                    .rounded_lg()
                    .bg(secondary)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.music_enqueue(track.clone());
                        this.note(result);
                        cx.notify();
                    }))
                    .child(cover)
                    .child(div().flex_1().min_w(px(0.0)).truncate().child(label))
                    .child(div().text_xs().text_color(muted).child(plays))
                    .child(
                        div()
                            .w(px(32.0))
                            .text_sm()
                            .font_semibold()
                            .text_color(muted)
                            .child(format!("#{}", index + 1)),
                    ),
            );
        }
        panel
    }

    fn request_row(&self, cx: &mut Context<Self>) -> Div {
        v_flex().gap_2().child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&self.request)))
                .child(pressable(
                    "press-music-request",
                    Button::new("music-request")
                        .primary()
                        .label(t!("music-request"))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.submit_request(window, cx)),
                        ),
                )),
        )
    }

    fn queue_card(&self, music: &MusicModel, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let mut panel = v_flex().gap_2();
        if music.queue.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("music-queue-empty")),
            );
        }
        let library = self.state.read(cx).music_library.data();
        let names: Rc<[String]> = library
            .playlists
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect();
        let open = library.selected.as_ref().map(|open| open.name.clone());
        for (index, entry) in music.queue.iter().enumerate() {
            panel = panel.child(self.queue_row(index + 1, entry, &names, &open, cx));
        }
        panel
    }

    /// Una fila de la cola: se arrastra sobre otra para ocupar su sitio.
    fn queue_row(
        &self,
        position: usize,
        entry: &QueueEntry,
        names: &Rc<[String]>,
        open: &Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let (over, radius) = (cx.theme().secondary, cx.theme().radius);
        let dragged = DraggedTrack {
            position,
            id: entry.track.id.clone(),
            title: SharedString::from(entry.track.title.clone()),
        };
        let id = entry.track.id.clone();
        let removed = entry.track.id.clone();
        h_flex()
            .id(("music-queue-row", position))
            .gap_2()
            .items_center()
            .rounded(radius)
            .cursor_grab()
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .drag_over::<DraggedTrack>(move |style, _, _, _| style.bg(over))
            .on_drop(cx.listener(move |this, dragged: &DraggedTrack, _, cx| {
                if dragged.id == id && dragged.position == position {
                    return;
                }
                let result =
                    this.bridge
                        .music_move_queued(dragged.position, dragged.id.clone(), position);
                this.note(result);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(24.0))
                    .text_sm()
                    .text_color(muted)
                    .child(position.to_string()),
            )
            .child(cover(&self.state, Some(&entry.track), 36.0, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .truncate()
                            .child(SharedString::from(entry.track.title.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(format!(
                                "{} · {}",
                                entry.track.artist,
                                clock(entry.track.duration)
                            ))),
                    ),
            )
            .child(Tag::secondary().outline().child(requested_by(entry)))
            .child(self.save_button(position, entry.track.clone(), names, open, cx))
            .child(pressable(
                ("press-music-queue-remove", position),
                Button::new(("music-queue-remove", position))
                    .ghost()
                    .small()
                    .icon(CatalogIcon::Trash)
                    .accessibility_label(t!("music-queue-remove"))
                    .tooltip(t!("music-queue-remove"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.music_remove_queued(position, removed.clone());
                        this.note(result);
                        cx.notify();
                    })),
            ))
    }

    /// Botón con el menú de playlists a las que añadir `track`.
    fn save_button(
        &self,
        position: usize,
        track: Track,
        names: &Rc<[String]>,
        open: &Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        let (names, open) = (names.clone(), open.clone());
        pressable(
            ("press-music-queue-save", position),
            Button::new(("music-queue-save", position))
                .ghost()
                .small()
                .icon(CatalogIcon::ListPlus)
                .accessibility_label(t!("music-queue-save"))
                .tooltip(t!("music-queue-save"))
                .dropdown_menu(move |mut menu, _, _| {
                    if names.is_empty() {
                        return menu.item(
                            PopupMenuItem::new(t!("music-queue-no-playlists")).disabled(true),
                        );
                    }
                    for name in names.iter() {
                        let (view, name) = (view.clone(), name.clone());
                        let (track, open) = (track.clone(), open.clone());
                        menu = menu.item(PopupMenuItem::new(name.clone()).on_click(
                            move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    let result = this.bridge.add_track_to_playlist(
                                        name.clone(),
                                        track.clone(),
                                        open.clone(),
                                    );
                                    this.note(result);
                                    cx.notify();
                                })
                                .ok();
                            },
                        ));
                    }
                    menu
                }),
        )
    }

    /// Abre el diálogo con las pistas de la playlist `name`.
    fn open_playlist(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.bridge.load_music_library(Some(name.clone()));
        self.note(result);
        let (state, bridge) = (self.state.clone(), Rc::clone(&self.bridge));
        let title = SharedString::from(name.clone());
        let content = cx.new(|cx| PlaylistDialog::new(state, bridge, name, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .width(px(560.0))
                .child(content.clone())
        });
        cx.notify();
    }

    /// La portada cuadrada de una playlist: mosaico de cuatro carátulas, o una sola si no llega.
    fn mosaic(&self, tracks: &[Track], cx: &App) -> Div {
        if tracks.len() < 4 {
            return cover(&self.state, tracks.first(), TILE, cx);
        }
        let cell = |track: &Track| cover(&self.state, Some(track), TILE / 2.0, cx).rounded_none();
        v_flex()
            .size(px(TILE))
            .rounded_lg()
            .overflow_hidden()
            .child(h_flex().child(cell(&tracks[0])).child(cell(&tracks[1])))
            .child(h_flex().child(cell(&tracks[2])).child(cell(&tracks[3])))
    }

    fn playlists_card(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let library = self.state.read(cx).music_library.clone();
        let data = library.data();
        let mut panel = v_flex().gap_2().child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&self.new_playlist)))
                .child(pressable(
                    "press-music-playlist-create",
                    Button::new("music-playlist-create")
                        .label(t!("music-playlist-create"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_new_playlist(window, cx);
                        })),
                )),
        );
        if let Some(error) = &data.error {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(t!("music-playlists-read-failed", reason = error.as_str())),
            );
        } else if !data.loaded {
            panel = panel.child(div().text_sm().text_color(muted).child(t!("music-loading")));
        } else if data.playlists.is_empty() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("music-playlists-empty")),
            );
        }
        let mut list = h_flex().gap_3().flex_wrap().items_start();
        for (index, playlist) in data.playlists.iter().enumerate() {
            let name = playlist.name.clone();
            let tracks = data
                .previews
                .get(&playlist.name)
                .map_or(&[][..], Vec::as_slice);
            list = list.child(
                v_flex()
                    .id(("music-playlist", index))
                    .w(px(TILE + 12.0))
                    .p_1()
                    .gap_1()
                    .rounded_lg()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_playlist(name.clone(), window, cx);
                    }))
                    .child(self.mosaic(tracks, cx))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .truncate()
                            .child(SharedString::from(playlist.name.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("music-playlist-count", count = playlist.tracks)),
                    ),
            );
        }
        panel = panel.child(list);
        panel
    }
}

impl Render for MusicView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger, success) = (theme.muted_foreground, theme.danger, theme.success);
        let model = self.state.read(cx);
        let music = model.music.clone();
        let music_enabled = model.settings.settings.music.enabled;
        let feedback = model
            .music_library
            .feedback()
            .filter(|feedback| Some(*feedback) != self.stale_feedback.as_ref())
            .cloned();

        let page = v_flex()
            .id("music")
            .size_full()
            .overflow_y_scrollbar()
            .px_4()
            .pb_4()
            .gap_2();
        let toggle = Switch::new("music-enabled")
            .label(t!("music-enabled"))
            .checked(music_enabled)
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                if let Err(error) = this.bridge.save_music_enabled(*checked) {
                    this.launch_error = Some(t!("music-launch-failed", error = error.to_string()));
                    cx.notify();
                } else {
                    this.launch_error = None;
                }
            }));
        if !music.available {
            let mut disabled = card(cx)
                .gap_3()
                .child(div().text_color(muted).child(t!("music-disabled")))
                .child(toggle);
            if let Some(error) = &self.launch_error {
                disabled = disabled.child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .child(SharedString::from(error.clone())),
                );
            }
            return page.child(disabled).into_any_element();
        }
        let line = match (&self.launch_error, &feedback) {
            (Some(error), _) => Some((error.clone(), danger)),
            (None, Some(feedback)) => Some((
                feedback.text.clone(),
                if feedback.ok { success } else { danger },
            )),
            (None, None) => None,
        };
        let overlays = &self.state.read(cx).overlays;
        let address = overlays
            .pages
            .iter()
            .find(|page| page.route == "music")
            .map(|page| page.url.clone())
            .filter(|_| overlays.enabled);
        let copied = self.copied;
        let copy = address.map(|address| {
            pressable(
                "press-music-overlay-copy",
                Button::new("music-overlay-copy")
                    .small()
                    .icon(Icon::new(CatalogIcon::Copy))
                    .label(if copied {
                        t!("music-overlay-copied")
                    } else {
                        t!("music-overlay-copy")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                        this.copied = true;
                        cx.notify();
                    })),
            )
        });
        let layout = self.state.read(cx).settings.settings.overlay.music.layout;
        let mut sizes = h_flex()
            .gap_1()
            .items_center()
            .child(div().text_sm().child(t!("music-overlay-size")));
        for (index, option) in OverlayMusicLayout::ALL.into_iter().enumerate() {
            sizes = sizes.child(
                Button::new(("music-overlay-layout", index))
                    .small()
                    .selected(layout == option)
                    .label(layout_label(option))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_music_layout(option, cx);
                    })),
            );
        }
        let request = self.request_row(cx);
        let now = self.now_playing(&music, cx);
        let recent = self.recent_card(cx);
        let queue = self.queue_card(&music, cx);
        let trending = self.trending_card(cx);
        let playlists = self.playlists_card(cx);

        let cx: &App = cx;
        let narrow = window.viewport_size().width < px(NARROW);
        let grid = grid_layout("music-grid", &self.grid, cx)
            .accessibility_label(t!("nav-music"))
            .w_full()
            .gap_3()
            .item(panel(
                &self.grid,
                "now",
                CatalogIcon::Play,
                t!("music-now-title"),
                now,
                cx,
            ))
            .item(panel(
                &self.grid,
                "request",
                CatalogIcon::Search,
                t!("music-request-title"),
                request,
                cx,
            ))
            .item(panel(
                &self.grid,
                "recent",
                CatalogIcon::Clock,
                t!("music-recent-title"),
                recent,
                cx,
            ))
            .item(panel(
                &self.grid,
                "queue",
                CatalogIcon::ListMusic,
                t!("music-queue-title", count = music.queue.len()),
                queue,
                cx,
            ))
            .item(panel(
                &self.grid,
                "trending",
                CatalogIcon::TrendingUp,
                t!("music-trending-title"),
                trending,
                cx,
            ))
            .item(panel(
                &self.grid,
                "playlists",
                CatalogIcon::ListVideo,
                t!("music-playlists-title"),
                playlists,
                cx,
            ))
            .when(narrow, |grid| grid.reflow(1));
        let state = self.grid.clone();
        let bridge = Rc::clone(&self.bridge);
        // El aviso va sobre la rejilla: lo dan órdenes de varios widgets y ahí se ve desde todos.
        let notice = div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_sm()
            .when_some(line, |this, (text, color)| {
                this.text_color(color).child(SharedString::from(text))
            });
        page.child(
            h_flex()
                .gap_3()
                .items_center()
                .flex_wrap()
                .child(toggle)
                .child(notice)
                .child(sizes)
                .when_some(copy, |row, copy| row.child(copy))
                .child(pressable(
                    "press-music-reset",
                    Button::new("music-reset")
                        .ghost()
                        .small()
                        .label(t!("dashboard-reset-layout"))
                        .on_click(move |_, _, cx| {
                            state.update(cx, |grid, cx| grid.set_areas(default_areas(), cx));
                            // `set_areas` no avisa: lo guardado se olvida aquí.
                            if let Err(error) = bridge.save_widget_layout("music", Vec::new()) {
                                log::warn!(
                                    "interfaz: no se pudo restablecer la disposición: {error}"
                                );
                            }
                        }),
                )),
        )
        .child(self.limits.clone())
        .child(grid)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_duraciones_se_escriben_como_reloj() {
        assert_eq!(clock(Duration::from_secs(0)), "0:00");
        assert_eq!(clock(Duration::from_secs(65)), "1:05");
        assert_eq!(clock(Duration::from_secs(3599)), "59:59");
        assert_eq!(clock(Duration::from_secs(3600)), "1:00:00");
        assert_eq!(clock(Duration::from_secs(3 * 3600 + 7 * 60 + 9)), "3:07:09");
    }
}
