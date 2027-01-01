//! Pantalla de Voz (diseño 016 y ADR-0049): probar una frase, elegir la voz y descargar más voces.
//!
//! La vista solo manda órdenes al puente y dibuja `UiState::voices`; la voz elegida es la de los ajustes.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::grid_fillers;
use crate::views::output_device::output_device_picker;
use crate::views::voice_options::VoiceOptions;
use crate::{bridge::EngineBridge, models::UiState};
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    App, Context, Div, Entity, Hsla, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use std::{io, rc::Rc};
use syon_app::{SystemVoice, TtsEngineKind, TtsSettings, VoiceEntry, VoiceGender};

/// La velocidad del motor puesto.
fn engine_speed(tts: &TtsSettings) -> f32 {
    match tts.engine {
        TtsEngineKind::Supertonic => tts.supertonic.speed,
        TtsEngineKind::Windows => tts.windows.speed,
        TtsEngineKind::Edge => tts.edge.speed,
    }
}

/// Ancho mínimo de la tarjeta de una voz; crece hasta llenar la fila.
const TILE_WIDTH: f32 = 260.0;

/// Las pestañas de la pantalla: lo que depende del motor y lo que vale para los tres.
const TAB_VOICE: usize = 0;
const TAB_READING: usize = 1;

/// Qué voces descargables se ven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Female,
    Male,
    Installed,
}

impl Filter {
    const ALL: [Self; 4] = [Self::All, Self::Female, Self::Male, Self::Installed];

    fn label(self) -> String {
        match self {
            Self::All => t!("voice-filter-all"),
            Self::Female => t!("voice-filter-female"),
            Self::Male => t!("voice-filter-male"),
            Self::Installed => t!("voice-filter-installed"),
        }
    }

    fn shows(self, entry: &VoiceEntry) -> bool {
        match self {
            Self::All => true,
            Self::Female => entry.gender == VoiceGender::Female,
            Self::Male => entry.gender == VoiceGender::Male,
            Self::Installed => entry.installed,
        }
    }
}

/// Cómo suena la voz, en una línea.
fn description(entry: &VoiceEntry) -> String {
    let female = entry.gender == VoiceGender::Female;
    match (female, entry.age) {
        (true, Some(age)) => t!("voice-female-age", age = age),
        (false, Some(age)) => t!("voice-male-age", age = age),
        (true, None) => t!("voice-female"),
        (false, None) => t!("voice-male"),
    }
}

/// La parte numérica del nombre corto de una voz del modelo: `F1` es `1`.
fn model_number(name: &str) -> &str {
    name.trim_start_matches(|c: char| !c.is_ascii_digit())
}

/// El nombre con que se muestra una voz del modelo.
fn title(entry: &VoiceEntry) -> String {
    let number = model_number(&entry.name).to_owned();
    match (entry.built_in, entry.gender) {
        (true, VoiceGender::Female) => t!("voice-title-female", n = number),
        (true, VoiceGender::Male) => t!("voice-title-male", n = number),
        (false, _) => t!("voice-title-extra", name = entry.name.clone()),
    }
}

/// Qué hace «Usar» con una voz.
#[derive(Clone)]
enum Pick {
    /// Una voz del modelo, por su número.
    Model(u32),
    /// Una voz de Windows o de Edge, por su identificador.
    System(String),
}

/// Qué se puede hacer con una voz.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Availability {
    /// Se puede usar ya y no se quita.
    Ready,
    /// Descargada: se puede usar y quitar.
    Removable(u32),
    /// Falta descargarla.
    Missing(u32, bool),
}

/// Una voz lista para dibujar. Las de los tres motores se ven igual.
struct VoiceTile {
    /// Distinto para cada voz de la pantalla.
    index: usize,
    title: String,
    subtitle: String,
    /// Lo que recibe la prueba de voz.
    preview: String,
    pick: Pick,
    selected: bool,
    availability: Availability,
}

/// El país de un código de idioma como `es-CO`. Si no se conoce, el código tal cual.
fn place(language: &str) -> String {
    let region = language.rsplit('-').next().unwrap_or(language);
    match region {
        "AR" => t!("voice-country-ar"),
        "BO" => t!("voice-country-bo"),
        "CL" => t!("voice-country-cl"),
        "CO" => t!("voice-country-co"),
        "CR" => t!("voice-country-cr"),
        "CU" => t!("voice-country-cu"),
        "DO" => t!("voice-country-do"),
        "EC" => t!("voice-country-ec"),
        "ES" => t!("voice-country-es"),
        "GB" => t!("voice-country-gb"),
        "GQ" => t!("voice-country-gq"),
        "GT" => t!("voice-country-gt"),
        "HN" => t!("voice-country-hn"),
        "MX" => t!("voice-country-mx"),
        "NI" => t!("voice-country-ni"),
        "PA" => t!("voice-country-pa"),
        "PE" => t!("voice-country-pe"),
        "PR" => t!("voice-country-pr"),
        "PY" => t!("voice-country-py"),
        "SV" => t!("voice-country-sv"),
        "US" => t!("voice-country-us"),
        "UY" => t!("voice-country-uy"),
        "VE" => t!("voice-country-ve"),
        _ => language.to_owned(),
    }
}

/// Minúsculas y sin tildes, para que «peru» encuentre «Perú».
fn folded(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            other => other,
        })
        .collect()
}

/// Si la voz tiene `query` en su nombre, su código de idioma o su país.
fn matches_search(voice: &SystemVoice, query: &str) -> bool {
    let query = folded(query.trim());
    [&voice.name, &voice.language, &place(&voice.language)]
        .into_iter()
        .any(|text| folded(text).contains(&query))
}

fn model_tile(entry: &VoiceEntry, selected: u32, downloading: bool) -> VoiceTile {
    let availability = match (entry.installed, entry.built_in) {
        (false, _) => Availability::Missing(entry.id, downloading),
        (true, true) => Availability::Ready,
        (true, false) => Availability::Removable(entry.id),
    };
    VoiceTile {
        index: entry.id as usize,
        title: title(entry),
        subtitle: description(entry),
        preview: entry.id.to_string(),
        pick: Pick::Model(entry.id),
        selected: entry.id == selected,
        availability,
    }
}

fn system_tile(index: usize, voice: SystemVoice, chosen: &str) -> VoiceTile {
    VoiceTile {
        index,
        title: voice.name,
        subtitle: place(&voice.language),
        preview: voice.id.clone(),
        selected: voice.id == chosen,
        pick: Pick::System(voice.id),
        availability: Availability::Ready,
    }
}

/// Botón de solo icono, con su texto como ayuda y para los lectores de pantalla.
fn icon_button(id: &'static str, index: usize, icon: CatalogIcon, label: String) -> Button {
    Button::new((id, index))
        .small()
        .icon(icon)
        .accessibility_label(label.clone())
        .tooltip(label)
}

/// Marco común de las tarjetas.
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

/// Vista de la pantalla de voz.
pub(crate) struct VoiceView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    phrase: Entity<InputState>,
    /// Buscador de las voces de Windows y de Edge.
    search: Entity<InputState>,
    _search_typed: Subscription,
    speed: Entity<SliderState>,
    /// Motor, velocidad, pasos y volumen que muestran los deslizadores.
    saved_tuning: (TtsEngineKind, f32, u32, f32),
    volume: Entity<SliderState>,
    tab: usize,
    /// El motor del que se pidieron las voces por última vez.
    voices_requested: Option<TtsEngineKind>,
    steps: Entity<SliderState>,
    filter: Filter,
    /// Por qué no se pudo lanzar la última orden (el hilo no arrancó).
    launch_error: Option<String>,
    options: Entity<VoiceOptions>,
    _observe: Subscription,
    _sliders: [Subscription; 3],
}

/// Límites de los pasos, como los del motor.
const MIN_STEPS: u16 = 4;
const MAX_STEPS: u16 = 16;

impl VoiceView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let phrase = cx.new(|cx| InputState::new(window, cx).placeholder(t!("voice-phrase-hint")));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t!("voice-search")));
        let search_typed = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let settings = state.read(cx).settings.settings.tts.clone();
        let tts = settings.supertonic.clone();
        let speed = cx.new(|_| {
            SliderState::new()
                .min(0.5)
                .max(2.0)
                .step(0.05)
                .default_value(engine_speed(&settings))
        });
        let steps = cx.new(|_| {
            SliderState::new()
                .min(f32::from(MIN_STEPS))
                .max(f32::from(MAX_STEPS))
                .step(1.0)
                .default_value(tts.steps as f32)
        });
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(volume_percent(&settings))
        });
        let released = cx.subscribe(&volume, |this: &mut Self, _, event: &SliderEvent, cx| {
            if let SliderEvent::Release(_) = event {
                this.save_volume(cx);
            }
        });
        let [speed_released, steps_released] = [&speed, &steps].map(|slider| {
            cx.subscribe(slider, |this: &mut Self, _, event: &SliderEvent, cx| {
                // Se guarda al soltar, no en cada movimiento.
                if let SliderEvent::Release(_) = event {
                    this.save_tuning(cx);
                }
            })
        });
        let sliders = [speed_released, steps_released, released];
        // Si los ajustes cambian por otro lado (el archivo editado), los deslizadores los siguen.
        let observe = cx.observe_in(&state, window, |this, state, window, cx| {
            let tts = state.read(cx).settings.settings.tts.clone();
            let saved = (
                tts.engine,
                engine_speed(&tts),
                tts.supertonic.steps,
                volume_percent(&tts),
            );
            if saved != this.saved_tuning {
                this.saved_tuning = saved;
                this.speed.update(cx, |slider, cx| {
                    slider.set_value(saved.1, window, cx);
                });
                this.steps.update(cx, |slider, cx| {
                    slider.set_value(saved.2 as f32, window, cx);
                });
                this.volume.update(cx, |slider, cx| {
                    slider.set_value(saved.3, window, cx);
                });
            }
            this.ensure_voices();
            cx.notify();
        });
        let options = {
            let (state, bridge) = (state.clone(), Rc::clone(&bridge));
            cx.new(|cx| VoiceOptions::new(state, bridge, window, cx))
        };
        let mut view = Self {
            options,
            state,
            bridge,
            phrase,
            search,
            _search_typed: search_typed,
            saved_tuning: (
                settings.engine,
                engine_speed(&settings),
                tts.steps,
                volume_percent(&settings),
            ),
            volume,
            tab: TAB_VOICE,
            voices_requested: None,
            speed,
            steps,
            _sliders: sliders,
            filter: Filter::All,
            launch_error: None,
            _observe: observe,
        };
        let result = view.bridge.load_voices();
        view.note(result);
        view.ensure_voices();
        view
    }

    /// Guarda el motivo si la orden no se pudo lanzar; si salió, borra el anterior.
    fn note(&mut self, result: io::Result<()>) {
        self.launch_error = result
            .err()
            .map(|error| t!("voice-launch-failed", error = error.to_string()));
    }

    /// Pide las voces del motor puesto si es de los que las ofrecen por nombre y aún no se pidieron.
    fn ensure_voices(&mut self) {
        let engine = self.state_engine();
        if engine == TtsEngineKind::Supertonic || self.voices_requested == Some(engine) {
            return;
        }
        self.voices_requested = Some(engine);
        let result = self.bridge.load_system_voices(engine);
        self.note(result);
    }

    fn state_engine(&self) -> TtsEngineKind {
        self.saved_tuning.0
    }

    fn preview(&mut self, voice: String, cx: &mut Context<Self>) {
        let typed = self.phrase.read(cx).value().trim().to_owned();
        let text = if typed.is_empty() {
            t!("voice-sample")
        } else {
            typed
        };
        let result = self.bridge.preview_voice(voice, text);
        self.note(result);
        cx.notify();
    }

    fn save_tuning(&mut self, cx: &mut Context<Self>) {
        let speed = self.speed.read(cx).value().start();
        let steps = self.steps.read(cx).value().start().round() as u32;
        let engine = self.state_engine();
        let result = if engine == TtsEngineKind::Supertonic {
            self.bridge.save_tts_tuning(speed, steps)
        } else {
            let tts = &self.state.read(cx).settings.settings.tts;
            let voice = match engine {
                TtsEngineKind::Windows => tts.windows.voice.clone(),
                _ => tts.edge.voice.clone(),
            };
            self.bridge.save_tts_voice_choice(engine, voice, speed)
        };
        self.note(result);
        cx.notify();
    }

    fn save_volume(&mut self, cx: &mut Context<Self>) {
        let volume = self.volume.read(cx).value().start() / 100.0;
        let result = self
            .bridge
            .save_tts_options(move |tts| tts.audio.volume = volume);
        self.note(result);
        cx.notify();
    }

    /// Por dónde suena la voz.
    fn output_row(&self, cx: &App) -> Div {
        let current = self
            .state
            .read(cx)
            .settings
            .settings
            .tts
            .audio
            .output_device
            .clone();
        let bridge = self.bridge.clone();
        h_flex()
            .gap_3()
            .items_center()
            .child(div().w(px(90.0)).text_sm().child(t!("audio-output")))
            .child(output_device_picker("voice-output", current, move |name| {
                if let Err(error) =
                    bridge.save_tts_options(move |tts| tts.audio.output_device = name)
                {
                    log::warn!("voz: no se pudo guardar la salida de audio: {error}");
                }
            }))
    }

    /// Velocidad y volumen; con el modelo local, también los pasos.
    fn tuning(&self, muted: Hsla, cx: &App) -> Div {
        let row = |label: String, slider: &Entity<SliderState>, value: String| {
            h_flex()
                .gap_3()
                .items_center()
                .child(div().w(px(90.0)).text_sm().child(label))
                .child(div().flex_1().child(Slider::new(slider)))
                .child(div().w(px(48.0)).text_sm().text_color(muted).child(value))
        };
        let speed = self.speed.read(cx).value().start();
        let steps = self.steps.read(cx).value().start().round();
        let volume = self.volume.read(cx).value().start().round();
        v_flex()
            .w_full()
            .max_w(px(520.0))
            .gap_2()
            .child(row(t!("voice-speed"), &self.speed, format!("{speed:.2}×")))
            .child(row(t!("voice-volume"), &self.volume, format!("{volume} %")))
            .child(self.output_row(cx))
            .when(self.state_engine() == TtsEngineKind::Supertonic, |this| {
                this.child(row(t!("voice-steps"), &self.steps, format!("{steps}")))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(t!("voice-steps-help")),
                    )
            })
    }

    /// La voz elegida: probarla y ajustar cómo suena, todo en una tarjeta.
    fn deck(&self, selected: String, name: String, muted: Hsla, cx: &mut Context<Self>) -> Div {
        let border = cx.theme().border;
        card(cx)
            .gap_3()
            .p_4()
            .child(
                div()
                    .font_semibold()
                    .child(t!("voice-current", name = name)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.phrase)))
                    .child(pressable(
                        "press-voice-test",
                        Button::new("voice-test")
                            .primary()
                            .label(t!("voice-test"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.preview(selected.clone(), cx)
                            })),
                    ))
                    .child(pressable(
                        "press-voice-stop",
                        Button::new("voice-stop")
                            .label(t!("voice-stop"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let result = this.bridge.stop_voice();
                                this.note(result);
                                cx.notify();
                            })),
                    )),
            )
            .child(div().h(px(1.0)).w_full().bg(border))
            .child(self.tuning(muted, cx))
    }

    /// Una tarjeta grande por motor, con su nombre y lo que ofrece.
    fn engine_picker(&self, engine: TtsEngineKind, muted: Hsla, cx: &mut Context<Self>) -> Div {
        let mut options = vec![(
            TtsEngineKind::Supertonic,
            t!("voice-engine-supertonic"),
            t!("voice-engine-supertonic-help"),
        )];
        if cfg!(windows) {
            options.push((
                TtsEngineKind::Windows,
                t!("voice-engine-windows"),
                t!("voice-engine-windows-help"),
            ));
        }
        options.push((
            TtsEngineKind::Edge,
            t!("voice-engine-edge"),
            t!("voice-engine-edge-help"),
        ));
        let theme = cx.theme();
        let (primary, border, hover, radius) =
            (theme.primary, theme.border, theme.secondary, theme.radius);
        let mut row = h_flex().gap_3().items_stretch();
        for (index, (kind, name, help)) in options.into_iter().enumerate() {
            let chosen = engine == kind;
            let mut option = v_flex()
                .id(("voice-engine", index))
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .p_3()
                .border_1()
                .border_color(border)
                .rounded(radius)
                .cursor_pointer()
                .hover(move |style| style.bg(hover));
            if chosen {
                option = option.border_color(primary).bg(primary.opacity(0.1));
            }
            row = row.child(
                option
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().font_semibold().child(name))
                            .when(chosen, |this| {
                                this.child(
                                    Icon::new(CatalogIcon::Check).size_4().text_color(primary),
                                )
                            }),
                    )
                    .child(div().text_xs().text_color(muted).child(help))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.state_engine() != kind {
                            let result = this.bridge.save_tts_engine(kind);
                            this.note(result);
                            cx.notify();
                        }
                    })),
            );
        }
        v_flex()
            .gap_2()
            .child(div().child(t!("voice-engine")))
            .child(row)
    }

    /// El único aviso de la pantalla: lo más importante del motor puesto.
    fn notice(engine: TtsEngineKind, model_missing: bool, enabled: bool, cx: &App) -> Option<Div> {
        let theme = cx.theme();
        let (text, color) = if engine == TtsEngineKind::Supertonic && model_missing {
            (t!("voice-model-missing"), theme.warning)
        } else if engine == TtsEngineKind::Edge {
            (t!("voice-engine-edge-warning"), theme.warning)
        } else if !enabled {
            (t!("voice-tts-disabled"), theme.muted_foreground)
        } else {
            return None;
        };
        Some(
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(color)
                .bg(color.opacity(0.1))
                .text_sm()
                .text_color(color)
                .child(text),
        )
    }

    /// Las voces de Windows o de Edge, con las mismas tarjetas que las del modelo.
    fn system_voices(
        &self,
        chosen: &str,
        system: Option<(TtsEngineKind, Result<Vec<SystemVoice>, String>)>,
        muted: Hsla,
        cx: &mut Context<Self>,
    ) -> Div {
        let danger = cx.theme().danger;
        let Some((_, result)) = system else {
            return div()
                .text_sm()
                .text_color(muted)
                .child(t!("voice-system-loading"));
        };
        let list = match result {
            Ok(list) => list,
            Err(reason) => {
                return v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(danger)
                            .child(SharedString::from(reason)),
                    )
                    .child(pressable(
                        "press-voice-retry",
                        Button::new("voice-retry")
                            .label(t!("voice-system-retry"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.voices_requested = None;
                                this.ensure_voices();
                                cx.notify();
                            })),
                    ));
            }
        };
        let query = self.search.read(cx).value().to_string();
        let tiles: Vec<VoiceTile> = list
            .into_iter()
            .enumerate()
            .filter(|(_, voice)| matches_search(voice, &query))
            .map(|(index, voice)| system_tile(index, voice, chosen))
            .collect();
        let empty = tiles.is_empty() && !query.trim().is_empty();
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(div().flex_1().child(t!("voice-available")))
                    .child(div().w(px(TILE_WIDTH)).child(Input::new(&self.search))),
            )
            .child(self.grid(tiles, cx))
            .when(empty, |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(t!("voice-search-empty")),
                )
            })
    }

    /// Las tarjetas de voz, en filas que se reparten el ancho.
    fn grid(&self, tiles: Vec<VoiceTile>, cx: &mut Context<Self>) -> Div {
        let any = !tiles.is_empty();
        let mut grid = h_flex().gap_3().flex_wrap().items_start();
        for tile in tiles {
            grid = grid.child(self.voice_tile(tile, cx));
        }
        if any {
            grid = grid.children(grid_fillers(TILE_WIDTH));
        }
        grid
    }

    /// La tarjeta de una voz: su nombre, cómo suena y botones de solo icono. La elegida lleva marca.
    fn voice_tile(&self, tile: VoiceTile, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (primary, muted) = (theme.primary, theme.muted_foreground);
        let (index, engine) = (tile.index, self.state_engine());
        let mut frame = card(cx).flex_1().min_w(px(TILE_WIDTH));
        if tile.selected {
            frame = frame.border_color(primary).bg(primary.opacity(0.1));
        }
        let mut actions = h_flex().gap_1().items_center();
        if let Availability::Missing(id, downloading) = tile.availability {
            let label = if downloading {
                t!("voice-downloading")
            } else {
                t!("voice-download")
            };
            actions = actions.child(pressable(
                ("press-voice-download", index),
                icon_button("voice-download", index, CatalogIcon::Download, label)
                    .ghost()
                    .disabled(downloading)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.download_voice(id);
                        this.note(result);
                        cx.notify();
                    })),
            ));
        } else {
            let preview = tile.preview.clone();
            actions = actions.child(pressable(
                ("press-voice-try", index),
                icon_button("voice-try", index, CatalogIcon::Play, t!("voice-try"))
                    .ghost()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.preview(preview.clone(), cx);
                    })),
            ));
            if !tile.selected {
                let pick = tile.pick.clone();
                actions = actions.child(pressable(
                    ("press-voice-use", index),
                    Button::new(("voice-use", index))
                        .small()
                        .label(t!("voice-use"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let result = match &pick {
                                Pick::Model(id) => this.bridge.save_voice(*id),
                                Pick::System(voice) => {
                                    let speed = this.speed.read(cx).value().start();
                                    this.bridge
                                        .save_tts_voice_choice(engine, voice.clone(), speed)
                                }
                            };
                            this.note(result);
                            cx.notify();
                        })),
                ));
                if let Availability::Removable(id) = tile.availability {
                    actions = actions.child(pressable(
                        ("press-voice-remove", index),
                        icon_button(
                            "voice-remove",
                            index,
                            CatalogIcon::Trash,
                            t!("voice-remove"),
                        )
                        .ghost()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let result = this.bridge.remove_voice(id);
                            this.note(result);
                            cx.notify();
                        })),
                    ));
                }
            }
        }
        frame.child(
            h_flex()
                .items_center()
                .gap_2()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .truncate()
                                .font_semibold()
                                .child(SharedString::from(tile.title)),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(SharedString::from(tile.subtitle)),
                        ),
                )
                .child(actions)
                .when(tile.selected, |this| {
                    this.child(Icon::new(CatalogIcon::Check).size_4().text_color(primary))
                }),
        )
    }
}

impl VoiceView {
    /// Interruptor de «activar la voz en el chat», con su explicación.
    fn enabled_switch(enabled: bool, muted: Hsla, cx: &mut Context<Self>) -> Div {
        v_flex()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .child(
                Switch::new("voice-enabled")
                    .label(t!("voice-enabled"))
                    .checked(enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let result = this.bridge.save_tts_enabled(*checked);
                        this.note(result);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("voice-enabled-help")),
            )
    }

    /// Interruptor de «leer solo lo pedido con `!tts`», con su explicación.
    fn command_switch(use_command: bool, muted: Hsla, cx: &mut Context<Self>) -> Div {
        v_flex()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .child(
                Switch::new("voice-use-command")
                    .label(t!("voice-use-command"))
                    .checked(use_command)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let result = this.bridge.save_tts_use_command(*checked);
                        this.note(result);
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(t!("voice-use-command-help")),
            )
    }
}

impl Render for VoiceView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let model = self.state.read(cx);
        let voices = model.voices.clone();
        let tts = &model.settings.settings.tts;
        let (enabled, selected) = (tts.enabled, tts.supertonic.voice);
        let engine = tts.engine;
        let chosen = match engine {
            TtsEngineKind::Supertonic => String::new(),
            TtsEngineKind::Windows => tts.windows.voice.clone(),
            TtsEngineKind::Edge => tts.edge.voice.clone(),
        };
        let system = model
            .voices
            .system
            .clone()
            .filter(|(kind, _)| *kind == engine);
        let use_command = tts.use_command;
        let rejected = model.settings.reload_error.clone();
        let loaded = !voices.entries.is_empty();

        let mut page = v_flex()
            .id("voice")
            .size_full()
            .overflow_y_scrollbar()
            .px_4()
            .pb_4()
            .gap_4();
        page = page.child(
            card(cx).child(
                h_flex()
                    .gap_6()
                    .items_start()
                    .child(Self::enabled_switch(enabled, muted, cx))
                    .child(Self::command_switch(use_command, muted, cx)),
            ),
        );
        for error in [&self.launch_error, &voices.error, &rejected]
            .into_iter()
            .flatten()
        {
            page = page.child(
                div()
                    .text_sm()
                    .text_color(danger)
                    .child(SharedString::from(error.clone())),
            );
        }

        let tabs = TabBar::new("voice-tabs")
            .underline()
            .selected_index(self.tab)
            .child(Tab::new().label(t!("voice-tab-voice")))
            .child(Tab::new().label(t!("voice-tab-reading")))
            .on_click(cx.listener(|this, tab: &usize, _, cx| {
                this.tab = *tab;
                cx.notify();
            }));
        page = page.child(tabs);
        if self.tab == TAB_READING {
            return page.child(self.options.clone()).into_any_element();
        }

        page = page.child(self.engine_picker(engine, muted, cx));
        if let Some(notice) = Self::notice(engine, loaded && !voices.model_installed, enabled, cx) {
            page = page.child(notice);
        }
        let (head_voice, head_name) = if engine == TtsEngineKind::Supertonic {
            let name = voices
                .entries
                .iter()
                .find(|entry| entry.id == selected)
                .map_or_else(String::new, title);
            (selected.to_string(), name)
        } else {
            let name = system
                .as_ref()
                .and_then(|(_, result)| result.as_ref().ok())
                .and_then(|list| list.iter().find(|voice| voice.id == chosen))
                .map_or_else(|| t!("voice-system-default"), |voice| voice.name.clone());
            (chosen.clone(), name)
        };
        page = page.child(self.deck(head_voice, head_name, muted, cx));

        if engine != TtsEngineKind::Supertonic {
            return page
                .child(self.system_voices(&chosen, system, muted, cx))
                .into_any_element();
        }
        let built_in: Vec<VoiceTile> = voices
            .entries
            .iter()
            .filter(|entry| entry.built_in)
            .map(|entry| model_tile(entry, selected, false))
            .collect();
        let extra: Vec<VoiceTile> = voices
            .entries
            .iter()
            .filter(|entry| !entry.built_in && self.filter.shows(entry))
            .map(|entry| model_tile(entry, selected, voices.downloading.contains(&entry.id)))
            .collect();
        let shown = extra.len();
        let built_in = self.grid(built_in, cx);
        let mut extra = self.grid(extra, cx);
        if loaded && shown == 0 {
            extra = extra.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("voice-filter-empty")),
            );
        }

        let mut filters = h_flex().gap_1();
        for (index, filter) in Filter::ALL.into_iter().enumerate() {
            filters = filters.child(pressable(
                ("press-voice-filter", index),
                Button::new(("voice-filter", index))
                    .small()
                    .ghost()
                    .label(filter.label())
                    .selected(self.filter == filter)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.filter = filter;
                        cx.notify();
                    })),
            ));
        }

        page.child(div().child(t!("voice-built-in")))
            .child(built_in)
            .child(div().child(t!("voice-extra")))
            .child(div().text_xs().text_color(muted).child(t!("voice-license")))
            .child(filters)
            .child(extra)
            .into_any_element()
    }
}

/// El volumen de la voz en tanto por ciento.
fn volume_percent(tts: &TtsSettings) -> f32 {
    (tts.audio.volume * 100.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(gender: VoiceGender, installed: bool) -> VoiceEntry {
        VoiceEntry {
            id: 10,
            name: "P00".to_owned(),
            gender,
            age: None,
            built_in: false,
            installed,
        }
    }

    #[test]
    fn el_numero_de_una_voz_del_modelo_sale_de_su_nombre() {
        assert_eq!(model_number("F1"), "1");
        assert_eq!(model_number("M5"), "5");
        assert_eq!(model_number("P07"), "07");
    }

    #[test]
    fn cada_filtro_muestra_solo_sus_voces() {
        let female = entry(VoiceGender::Female, false);
        let male = entry(VoiceGender::Male, true);
        assert!(Filter::All.shows(&female) && Filter::All.shows(&male));
        assert!(Filter::Female.shows(&female) && !Filter::Female.shows(&male));
        assert!(Filter::Male.shows(&male) && !Filter::Male.shows(&female));
        assert!(Filter::Installed.shows(&male) && !Filter::Installed.shows(&female));
    }

    #[test]
    fn el_buscador_encuentra_por_nombre_codigo_y_pais_sin_tildes() {
        let voice = SystemVoice {
            id: "es-PE-CamilaNeural".to_owned(),
            name: "Camila".to_owned(),
            language: "es-PE".to_owned(),
        };
        for query in ["", "cami", "es-pe", "peru", "Perú"] {
            assert!(matches_search(&voice, query), "{query}");
        }
        assert!(!matches_search(&voice, "chile"));
    }
}
