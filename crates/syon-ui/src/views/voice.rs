//! Pantalla de Voz (diseño 016 y ADR-0049): probar una frase, elegir la voz y descargar más voces.
//!
//! La vista solo manda órdenes al puente y dibuja `UiState::voices`; la voz elegida es la de los ajustes.

use crate::i18n::t;
use crate::press::pressable;
use crate::views::grid_fillers;
use crate::{bridge::EngineBridge, models::UiState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    tag::Tag,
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
const TILE_WIDTH: f32 = 220.0;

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
    speed: Entity<SliderState>,
    /// Motor, velocidad y pasos que muestran los deslizadores.
    saved_tuning: (TtsEngineKind, f32, u32),
    /// El motor del que se pidieron las voces por última vez.
    voices_requested: Option<TtsEngineKind>,
    steps: Entity<SliderState>,
    filter: Filter,
    /// Por qué no se pudo lanzar la última orden (el hilo no arrancó).
    launch_error: Option<String>,
    _observe: Subscription,
    _sliders: [Subscription; 2],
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
        let sliders = [&speed, &steps].map(|slider| {
            cx.subscribe(slider, |this: &mut Self, _, event: &SliderEvent, cx| {
                // Se guarda al soltar, no en cada movimiento.
                if let SliderEvent::Release(_) = event {
                    this.save_tuning(cx);
                }
            })
        });
        // Si los ajustes cambian por otro lado (el archivo editado), los deslizadores los siguen.
        let observe = cx.observe_in(&state, window, |this, state, window, cx| {
            let tts = state.read(cx).settings.settings.tts.clone();
            let saved = (tts.engine, engine_speed(&tts), tts.supertonic.steps);
            if saved != this.saved_tuning {
                this.saved_tuning = saved;
                this.speed.update(cx, |slider, cx| {
                    slider.set_value(saved.1, window, cx);
                });
                this.steps.update(cx, |slider, cx| {
                    slider.set_value(saved.2 as f32, window, cx);
                });
            }
            this.ensure_voices();
            cx.notify();
        });
        let mut view = Self {
            state,
            bridge,
            phrase,
            saved_tuning: (settings.engine, engine_speed(&settings), tts.steps),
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

    /// Velocidad y pasos, con lo que hace cada uno.
    fn tuning(&self, muted: Hsla, cx: &App) -> Div {
        let row = |label: String, slider: &Entity<SliderState>, value: String| {
            h_flex()
                .gap_3()
                .items_center()
                .child(div().w(px(90.0)).text_sm().child(label))
                .child(div().w(px(220.0)).child(Slider::new(slider)))
                .child(div().w(px(48.0)).text_sm().child(value))
        };
        let speed = self.speed.read(cx).value().start();
        let steps = self.steps.read(cx).value().start().round();
        v_flex()
            .gap_2()
            .child(row(t!("voice-speed"), &self.speed, format!("{speed:.2}×")))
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

    fn header(&self, selected: String, name: String, cx: &mut Context<Self>) -> Div {
        card(cx)
            .child(div().child(t!("voice-current", name = name)))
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
    }

    /// Los botones para elegir el motor, con un aviso de lo que implica el elegido.
    fn engine_picker(
        &self,
        engine: TtsEngineKind,
        muted: Hsla,
        warning: Hsla,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut options = vec![(TtsEngineKind::Supertonic, t!("voice-engine-supertonic"))];
        if cfg!(windows) {
            options.push((TtsEngineKind::Windows, t!("voice-engine-windows")));
        }
        options.push((TtsEngineKind::Edge, t!("voice-engine-edge")));
        let mut buttons = h_flex().gap_1();
        for (index, (kind, label)) in options.into_iter().enumerate() {
            buttons = buttons.child(pressable(
                ("press-voice-engine", index),
                Button::new(("voice-engine", index))
                    .small()
                    .label(label)
                    .selected(engine == kind)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.state_engine() != kind {
                            let result = this.bridge.save_tts_engine(kind);
                            this.note(result);
                            cx.notify();
                        }
                    })),
            ));
        }
        let (note, color) = match engine {
            TtsEngineKind::Supertonic => (t!("voice-engine-supertonic-help"), muted),
            TtsEngineKind::Windows => (t!("voice-engine-windows-help"), muted),
            TtsEngineKind::Edge => (t!("voice-engine-edge-help"), warning),
        };
        card(cx)
            .child(div().child(t!("voice-engine")))
            .child(buttons)
            .child(div().text_xs().text_color(color).child(note))
    }

    /// Las voces de Windows o de Edge, con probar y usar.
    fn system_voices(
        &self,
        engine: TtsEngineKind,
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
        let mut rows = v_flex().gap_1();
        for (index, voice) in list.into_iter().enumerate() {
            let in_use = voice.id == chosen;
            let (preview_id, use_id, speed_now) =
                (voice.id.clone(), voice.id.clone(), self.speed.clone());
            rows = rows.child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(SharedString::from(voice.name)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(SharedString::from(voice.language)),
                    )
                    .child(pressable(
                        ("press-voice-sys-test", index),
                        Button::new(("voice-sys-test", index))
                            .small()
                            .label(t!("voice-test"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.preview(preview_id.clone(), cx);
                            })),
                    ))
                    .child(pressable(
                        ("press-voice-sys-use", index),
                        Button::new(("voice-sys-use", index))
                            .small()
                            .primary()
                            .label(if in_use {
                                t!("voice-in-use")
                            } else {
                                t!("voice-use")
                            })
                            .disabled(in_use)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let speed = speed_now.read(cx).value().start();
                                let result = this.bridge.save_tts_voice_choice(
                                    engine,
                                    use_id.clone(),
                                    speed,
                                );
                                this.note(result);
                                cx.notify();
                            })),
                    )),
            );
        }
        v_flex().gap_2().child(rows)
    }

    /// La ficha de una voz, con los botones que le tocan según esté descargada o en uso.
    fn tile(
        &self,
        entry: &VoiceEntry,
        selected: u32,
        downloading: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = entry.id;
        let index = id as usize;
        let mut actions = h_flex().gap_1().items_center();
        if entry.installed {
            actions = actions.child(pressable(
                ("press-voice-try", index),
                Button::new(("voice-try", index))
                    .small()
                    .label(t!("voice-try"))
                    .on_click(cx.listener(move |this, _, _, cx| this.preview(id.to_string(), cx))),
            ));
            if id == selected {
                actions = actions.child(Tag::primary().child(t!("voice-in-use")));
            } else {
                actions = actions.child(pressable(
                    ("press-voice-use", index),
                    Button::new(("voice-use", index))
                        .small()
                        .primary()
                        .label(t!("voice-use"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let result = this.bridge.save_voice(id);
                            this.note(result);
                            cx.notify();
                        })),
                ));
                if !entry.built_in {
                    actions = actions.child(pressable(
                        ("press-voice-remove", index),
                        Button::new(("voice-remove", index))
                            .small()
                            .ghost()
                            .label(t!("voice-remove"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let result = this.bridge.remove_voice(id);
                                this.note(result);
                                cx.notify();
                            })),
                    ));
                }
            }
        } else {
            actions = actions.child(pressable(
                ("press-voice-download", index),
                Button::new(("voice-download", index))
                    .small()
                    .label(if downloading {
                        t!("voice-downloading")
                    } else {
                        t!("voice-download")
                    })
                    .disabled(downloading)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.download_voice(id);
                        this.note(result);
                        cx.notify();
                    })),
            ));
        }
        card(cx)
            .flex_1()
            .min_w(px(TILE_WIDTH))
            .child(div().child(SharedString::from(entry.name.clone())))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(description(entry)),
            )
            .child(actions)
    }
}

impl VoiceView {
    /// Interruptor de «activar la voz en el chat», con su explicación.
    fn enabled_switch(enabled: bool, muted: Hsla, cx: &mut Context<Self>) -> Div {
        v_flex()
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
        let (muted, danger, warning) = (theme.muted_foreground, theme.danger, theme.warning);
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
            .overflow_y_scroll()
            .px_4()
            .pb_4()
            .gap_4();
        if engine == TtsEngineKind::Supertonic && loaded && !voices.model_installed {
            page = page.child(
                div()
                    .text_sm()
                    .text_color(warning)
                    .child(t!("voice-model-missing")),
            );
        }
        if !enabled {
            page = page.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("voice-tts-disabled")),
            );
        }
        page = page.child(Self::enabled_switch(enabled, muted, cx));
        page = page.child(Self::command_switch(use_command, muted, cx));
        page = page.child(self.engine_picker(engine, muted, warning, cx));
        let (head_voice, head_name) = if engine == TtsEngineKind::Supertonic {
            let name = voices
                .entries
                .iter()
                .find(|entry| entry.id == selected)
                .map_or_else(String::new, |entry| entry.name.clone());
            (selected.to_string(), name)
        } else {
            let name = system
                .as_ref()
                .and_then(|(_, result)| result.as_ref().ok())
                .and_then(|list| list.iter().find(|voice| voice.id == chosen))
                .map_or_else(|| t!("voice-system-default"), |voice| voice.name.clone());
            (chosen.clone(), name)
        };
        page = page.child(self.header(head_voice, head_name, cx));
        page = page.child(self.tuning(muted, cx));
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

        if engine != TtsEngineKind::Supertonic {
            return page.child(self.system_voices(engine, &chosen, system, muted, cx));
        }
        let mut built_in = h_flex().gap_3().flex_wrap().items_start();
        for entry in voices.entries.iter().filter(|entry| entry.built_in) {
            built_in = built_in.child(self.tile(entry, selected, false, cx));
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
        let mut extra = h_flex().gap_3().flex_wrap().items_start();
        let mut shown = 0;
        for entry in voices
            .entries
            .iter()
            .filter(|entry| !entry.built_in && self.filter.shows(entry))
        {
            let downloading = voices.downloading.contains(&entry.id);
            extra = extra.child(self.tile(entry, selected, downloading, cx));
            shown += 1;
        }
        if loaded && shown == 0 {
            extra = extra.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("voice-filter-empty")),
            );
        }

        built_in = built_in.children(grid_fillers(TILE_WIDTH));
        if shown > 0 {
            extra = extra.children(grid_fillers(TILE_WIDTH));
        }

        page.child(div().child(t!("voice-built-in")))
            .child(built_in)
            .child(div().child(t!("voice-extra")))
            .child(div().text_xs().text_color(muted).child(t!("voice-license")))
            .child(filters)
            .child(extra)
    }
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
    fn cada_filtro_muestra_solo_sus_voces() {
        let female = entry(VoiceGender::Female, false);
        let male = entry(VoiceGender::Male, true);
        assert!(Filter::All.shows(&female) && Filter::All.shows(&male));
        assert!(Filter::Female.shows(&female) && !Filter::Female.shows(&male));
        assert!(Filter::Male.shows(&male) && !Filter::Male.shows(&female));
        assert!(Filter::Installed.shows(&male) && !Filter::Installed.shows(&female));
    }
}
