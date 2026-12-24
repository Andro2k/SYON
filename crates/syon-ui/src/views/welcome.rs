//! Menú de bienvenida de la primera ejecución: un panel de cinco pasos (tema, cuentas, objetivos, primeros pasos y
//! cierre) que el armazón dibuja encima de la ventana mientras `[ui] onboarding_done` sea `false`.
//!
//! No es un diálogo de GPUI Kit a propósito: así el diálogo de «Permitir acceso» de cada plataforma se abre por encima
//! sin apilar un diálogo sobre otro. La lógica de los pasos ([`Progress`]) no usa GPUI y se prueba aparte.

use crate::{
    appearance,
    bridge::EngineBridge,
    i18n::t,
    models::UiState,
    router::Destination,
    shell::{Shell, icon},
    views::{
        connect_dialog::ConnectDialog,
        connections::{platform_name, status_text},
        settings::{save, ui_of},
    },
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeRegistry,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    WeakEntity, Window, div, prelude::*, px,
};
use std::rc::Rc;
use syon_app::{ConnectionStatus, UiSettings};
use syon_domain::Platform;
use syon_engine::PlatformCredentials;

/// Ancho del panel.
const CARD_WIDTH: f32 = 640.0;

/// Un paso del menú, en el orden en que se recorren.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Elegir el idioma y el tema.
    Theme,
    /// Conectar Kick y Twitch.
    Accounts,
    /// Marcar qué se quiere hacer primero.
    Goals,
    /// Lista corta según lo marcado.
    FirstSteps,
    /// Resumen y cierre.
    Done,
}

impl Step {
    /// Todos los pasos, en orden.
    const ALL: [Self; 5] = [
        Self::Theme,
        Self::Accounts,
        Self::Goals,
        Self::FirstSteps,
        Self::Done,
    ];

    /// Posición del paso, desde 0.
    fn position(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    /// El paso siguiente; `None` en el último.
    fn next(self) -> Option<Self> {
        Self::ALL.get(self.position() + 1).copied()
    }

    /// El paso anterior; `None` en el primero.
    fn previous(self) -> Option<Self> {
        self.position()
            .checked_sub(1)
            .and_then(|index| Self::ALL.get(index).copied())
    }
}

/// Lo que la persona puede querer hacer primero. Cada objetivo lleva a una pantalla de la aplicación.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    /// Chat unificado.
    Chat,
    /// Comandos de chat.
    Commands,
    /// Recompensas del canal.
    Rewards,
    /// Música.
    Music,
    /// Voz (TTS).
    Voice,
    /// Widgets del overlay para OBS.
    Widgets,
}

impl Goal {
    /// Todos los objetivos, en el orden en que se ofrecen.
    const ALL: [Self; 6] = [
        Self::Chat,
        Self::Commands,
        Self::Rewards,
        Self::Music,
        Self::Voice,
        Self::Widgets,
    ];

    /// La pantalla donde se hace el primer paso de este objetivo.
    const fn destination(self) -> Destination {
        match self {
            Self::Chat => Destination::Chat,
            Self::Commands => Destination::Commands,
            Self::Rewards => Destination::Rewards,
            Self::Music => Destination::Music,
            Self::Voice => Destination::Voice,
            Self::Widgets => Destination::Widgets,
        }
    }

    /// Nombre del objetivo. Se resuelve al dibujar, para que un cambio de idioma se vea sin reabrir.
    fn title(self) -> String {
        match self {
            Self::Chat => t!("welcome-goal-chat"),
            Self::Commands => t!("welcome-goal-commands"),
            Self::Rewards => t!("welcome-goal-rewards"),
            Self::Music => t!("welcome-goal-music"),
            Self::Voice => t!("welcome-goal-voice"),
            Self::Widgets => t!("welcome-goal-widgets"),
        }
    }

    /// Una línea que explica para qué sirve.
    fn hint(self) -> String {
        match self {
            Self::Chat => t!("welcome-hint-chat"),
            Self::Commands => t!("welcome-hint-commands"),
            Self::Rewards => t!("welcome-hint-rewards"),
            Self::Music => t!("welcome-hint-music"),
            Self::Voice => t!("welcome-hint-voice"),
            Self::Widgets => t!("welcome-hint-widgets"),
        }
    }

    /// El primer paso concreto de este objetivo.
    fn task(self) -> String {
        match self {
            Self::Chat => t!("welcome-task-chat"),
            Self::Commands => t!("welcome-task-commands"),
            Self::Rewards => t!("welcome-task-rewards"),
            Self::Music => t!("welcome-task-music"),
            Self::Voice => t!("welcome-task-voice"),
            Self::Widgets => t!("welcome-task-widgets"),
        }
    }
}

/// Por dónde va el menú: el paso actual, los objetivos marcados y los primeros pasos tachados. Es lógica pura, sin
/// GPUI.
#[derive(Debug)]
struct Progress {
    step: Step,
    goals: Vec<Goal>,
    done: Vec<Goal>,
}

impl Progress {
    fn new() -> Self {
        Self {
            step: Step::Theme,
            goals: Vec::new(),
            done: Vec::new(),
        }
    }

    /// Marca o desmarca un objetivo. Al desmarcarlo también se quita su primer paso de los tachados.
    fn toggle_goal(&mut self, goal: Goal) {
        if self.goals.contains(&goal) {
            self.goals.retain(|chosen| *chosen != goal);
            self.done.retain(|chosen| *chosen != goal);
        } else {
            self.goals.push(goal);
        }
    }

    /// Tacha o destaca el primer paso de un objetivo; si el objetivo no está marcado, no hace nada.
    fn toggle_done(&mut self, goal: Goal) {
        if !self.goals.contains(&goal) {
            return;
        }
        if self.done.contains(&goal) {
            self.done.retain(|chosen| *chosen != goal);
        } else {
            self.done.push(goal);
        }
    }

    /// Los objetivos marcados, en el orden en que se ofrecen y no en el que se marcaron.
    fn first_steps(&self) -> Vec<Goal> {
        Goal::ALL
            .into_iter()
            .filter(|goal| self.goals.contains(goal))
            .collect()
    }

    /// Pasa al paso siguiente; `false` si ya estaba en el último.
    fn advance(&mut self) -> bool {
        match self.step.next() {
            Some(next) => {
                self.step = next;
                true
            }
            None => false,
        }
    }

    /// Vuelve al paso anterior; no hace nada en el primero.
    fn back(&mut self) {
        if let Some(previous) = self.step.previous() {
            self.step = previous;
        }
    }
}

/// El panel de bienvenida.
pub(crate) struct WelcomeView {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    credentials: PlatformCredentials,
    shell: WeakEntity<Shell>,
    progress: Progress,
    _observe: Subscription,
}

impl WelcomeView {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        credentials: PlatformCredentials,
        shell: WeakEntity<Shell>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Se redibuja con cada cambio del modelo: el estado de las conexiones y el tema elegido se ven al instante.
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            credentials,
            shell,
            progress: Progress::new(),
            _observe: observe,
        }
    }

    /// Avanza un paso; en el último, cierra la bienvenida y lleva al Panel.
    fn go_next(&mut self, cx: &mut Context<Self>) {
        if self.progress.advance() {
            cx.notify();
        } else {
            self.finish(Some(Destination::Dashboard), cx);
        }
    }

    /// Guarda que la bienvenida terminó, la cierra y, si se pide, abre una pantalla.
    fn finish(&mut self, destination: Option<Destination>, cx: &mut Context<Self>) {
        save(&self.state, &self.bridge, cx, |ui| {
            ui.onboarding_done = true
        });
        // Si el armazón ya no existe, la ventana se está cerrando y no hay nada que cerrar.
        self.shell
            .update(cx, |shell, cx| shell.finish_welcome(destination, cx))
            .ok();
    }

    fn choose_language(&self, language: &str, cx: &mut Context<Self>) {
        save(&self.state, &self.bridge, cx, |ui| {
            language.clone_into(&mut ui.language);
        });
    }

    fn choose_theme(&self, theme: &str, cx: &mut Context<Self>) {
        save(&self.state, &self.bridge, cx, |ui| {
            theme.clone_into(&mut ui.theme);
        });
    }

    /// Título y entradilla de un paso.
    fn heading(title: String, lead: String, cx: &Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_1()
            .pb_3()
            .child(
                div()
                    .text_2xl()
                    .font_semibold()
                    .child(SharedString::from(title)),
            )
            .child(div().text_color(muted).child(SharedString::from(lead)))
    }

    fn theme_step(&self, cx: &mut Context<Self>) -> Div {
        let settings = ui_of(&self.state, cx);
        let (current, language) = (settings.theme, settings.language);
        let muted = cx.theme().muted_foreground;
        let caption = |text: String| {
            div()
                .text_sm()
                .font_semibold()
                .text_color(muted)
                .child(SharedString::from(text))
        };
        let mut languages = h_flex().flex_wrap().gap_2();
        for (index, (value, label)) in appearance::language_choices().into_iter().enumerate() {
            let selected = &*value == language.as_str();
            let button = Button::new(("welcome-language", index))
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.choose_language(&value, cx)));
            languages = languages.child(if selected { button.primary() } else { button });
        }
        let mut choices = vec![(UiSettings::SYSTEM.to_owned(), t!("welcome-theme-system"))];
        choices.extend(
            ThemeRegistry::global(cx)
                .sorted_themes()
                .into_iter()
                .filter(|theme| !theme.is_default)
                .map(|theme| (theme.name.to_string(), theme.name.to_string())),
        );
        let mut themes = h_flex().flex_wrap().gap_2();
        for (index, (value, label)) in choices.into_iter().enumerate() {
            let selected = value == current;
            let button = Button::new(("welcome-theme", index))
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.choose_theme(&value, cx)));
            themes = themes.child(if selected { button.primary() } else { button });
        }
        Self::heading(t!("welcome-theme-title"), t!("welcome-theme-lead"), cx).child(
            v_flex()
                .gap_4()
                .child(
                    v_flex()
                        .gap_2()
                        .child(caption(t!("welcome-language-label")))
                        .child(languages),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(caption(t!("welcome-theme-label")))
                        .child(themes),
                ),
        )
    }

    fn accounts_step(&self, cx: &mut Context<Self>) -> Div {
        let (border, muted) = {
            let theme = cx.theme();
            (theme.border, theme.muted_foreground)
        };
        let mut list = v_flex().gap_3();
        for platform in [Platform::Kick, Platform::Twitch] {
            let status = self
                .state
                .read(cx)
                .connections
                .get(platform)
                .map_or(ConnectionStatus::Disconnected, |entry| entry.status);
            let action = if status == ConnectionStatus::Connected {
                Icon::new(IconName::Check).small().into_any_element()
            } else {
                Button::new(("welcome-connect", platform as usize))
                    .primary()
                    .small()
                    .label(t!("welcome-accounts-connect"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        ConnectDialog::open(
                            platform,
                            this.state.clone(),
                            Rc::clone(&this.bridge),
                            this.credentials.clone(),
                            window,
                            cx,
                        );
                    }))
                    .into_any_element()
            };
            list = list.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .child(
                        v_flex()
                            .child(div().font_semibold().child(platform_name(platform)))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(SharedString::from(status_text(status))),
                            ),
                    )
                    .child(action),
            );
        }
        Self::heading(
            t!("welcome-accounts-title"),
            t!("welcome-accounts-lead"),
            cx,
        )
        .child(list)
    }

    fn goals_step(&self, cx: &mut Context<Self>) -> Div {
        let (primary, border, muted) = {
            let theme = cx.theme();
            (theme.primary, theme.border, theme.muted_foreground)
        };
        // Dos columnas de igual ancho; cada fila estira sus tarjetas a la misma altura aunque una pista ocupe más líneas.
        let mut grid = v_flex().gap_3();
        for (row, goals) in Goal::ALL.chunks(2).enumerate() {
            let mut line = div().flex().flex_row().gap_3();
            for (offset, goal) in goals.iter().copied().enumerate() {
                let index = row * 2 + offset;
                let selected = self.progress.goals.contains(&goal);
                line = line.child(
                    v_flex()
                        .id(("welcome-goal", index))
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .p_3()
                        .rounded_lg()
                        .border_1()
                        .border_color(if selected { primary } else { border })
                        .cursor_pointer()
                        .when(selected, |this| this.bg(primary.opacity(0.12)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.progress.toggle_goal(goal);
                            cx.notify();
                        }))
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(Icon::new(icon(goal.destination())).small())
                                .child(
                                    div()
                                        .font_semibold()
                                        .child(SharedString::from(goal.title())),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(SharedString::from(goal.hint())),
                        ),
                );
            }
            grid = grid.child(line);
        }
        Self::heading(t!("welcome-goals-title"), t!("welcome-goals-lead"), cx).child(grid)
    }

    fn first_steps_step(&self, cx: &mut Context<Self>) -> Div {
        let (primary, on_primary, border, muted) = {
            let theme = cx.theme();
            (
                theme.primary,
                theme.primary_foreground,
                theme.border,
                theme.muted_foreground,
            )
        };
        let steps = self.progress.first_steps();
        let body = Self::heading(t!("welcome-steps-title"), t!("welcome-steps-lead"), cx);
        if steps.is_empty() {
            return body.child(
                div()
                    .text_color(muted)
                    .child(SharedString::from(t!("welcome-steps-none"))),
            );
        }
        let mut list = v_flex().gap_2();
        for (index, goal) in steps.into_iter().enumerate() {
            let done = self.progress.done.contains(&goal);
            let checkbox = div()
                .id(("welcome-done", index))
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.0))
                .flex_none()
                .rounded_md()
                .border_1()
                .border_color(if done { primary } else { border })
                .cursor_pointer()
                .when(done, |this| {
                    this.bg(primary)
                        .text_color(on_primary)
                        .child(Icon::new(IconName::Check).small())
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.progress.toggle_done(goal);
                    cx.notify();
                }));
            list = list.child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(border)
                    .child(checkbox)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(div().child(SharedString::from(goal.task())))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(SharedString::from(goal.title())),
                            ),
                    )
                    .child(
                        Button::new(("welcome-go", index))
                            .small()
                            .label(t!("welcome-steps-go", screen = goal.destination().title()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.finish(Some(goal.destination()), cx);
                            })),
                    ),
            );
        }
        body.child(list)
    }

    fn done_step(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let connected = [Platform::Kick, Platform::Twitch]
            .into_iter()
            .filter(|platform| {
                self.state
                    .read(cx)
                    .connections
                    .get(*platform)
                    .is_some_and(|entry| entry.status == ConnectionStatus::Connected)
            })
            .count();
        Self::heading(t!("welcome-done-title"), t!("welcome-done-lead"), cx)
            .child(div().text_color(muted).child(SharedString::from(t!(
                "welcome-done-accounts",
                count = connected,
                total = 2
            ))))
            .child(div().text_color(muted).child(SharedString::from(t!(
                "welcome-done-goals",
                count = self.progress.goals.len()
            ))))
    }
}

impl Render for WelcomeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (background, border, primary, muted) = {
            let theme = cx.theme();
            (
                theme.background,
                theme.border,
                theme.primary,
                theme.muted_foreground,
            )
        };
        let step = self.progress.step;
        let position = step.position();
        let body = match step {
            Step::Theme => self.theme_step(cx),
            Step::Accounts => self.accounts_step(cx),
            Step::Goals => self.goals_step(cx),
            Step::FirstSteps => self.first_steps_step(cx),
            Step::Done => self.done_step(cx),
        };
        let header = v_flex()
            .gap_2()
            .px_6()
            .pt_5()
            .child(
                h_flex()
                    .gap_1()
                    .children(Step::ALL.iter().enumerate().map(|(index, _)| {
                        div()
                            .flex_1()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(if index <= position { primary } else { border })
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(SharedString::from(t!(
                        "welcome-step-count",
                        current = position + 1,
                        total = Step::ALL.len()
                    ))),
            );
        let last = step == Step::Done;
        let footer = h_flex()
            .items_center()
            .gap_2()
            .px_6()
            .py_4()
            .border_t_1()
            .border_color(border)
            .child(if last {
                div().into_any_element()
            } else {
                Button::new("welcome-skip")
                    .ghost()
                    .label(t!("welcome-skip"))
                    .on_click(cx.listener(|this, _, _, cx| this.finish(None, cx)))
                    .into_any_element()
            })
            .child(div().flex_1())
            .when(step != Step::Theme, |this| {
                this.child(
                    Button::new("welcome-back")
                        .label(t!("welcome-back"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.progress.back();
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("welcome-next")
                    .primary()
                    .label(if last {
                        t!("welcome-finish")
                    } else {
                        t!("welcome-next")
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.go_next(cx))),
            );
        let card = v_flex()
            .w(px(CARD_WIDTH))
            .max_w_full()
            .max_h_full()
            .rounded_xl()
            .border_1()
            .border_color(border)
            .bg(background)
            .shadow_lg()
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .id("welcome-body")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .px_6()
                    .py_4()
                    .child(body),
            )
            .child(footer);
        // `occlude` evita que los clics lleguen a la pantalla que queda debajo.
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .bg(background.opacity(0.9))
            .child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_pasos_se_recorren_en_orden_y_tienen_principio_y_fin() {
        assert_eq!(Step::Theme.previous(), None);
        assert_eq!(Step::Theme.next(), Some(Step::Accounts));
        assert_eq!(Step::Goals.previous(), Some(Step::Accounts));
        assert_eq!(Step::Done.next(), None);
        assert_eq!(Step::Done.position(), Step::ALL.len() - 1);
    }

    #[test]
    fn avanzar_se_detiene_en_el_ultimo_paso_y_volver_en_el_primero() {
        let mut progress = Progress::new();
        progress.back();
        assert_eq!(progress.step, Step::Theme);
        let mut advanced = 0;
        while progress.advance() {
            advanced += 1;
        }
        assert_eq!(advanced, Step::ALL.len() - 1);
        assert_eq!(progress.step, Step::Done);
        progress.back();
        assert_eq!(progress.step, Step::FirstSteps);
    }

    #[test]
    fn los_primeros_pasos_salen_en_el_orden_de_la_oferta_y_no_en_el_del_clic() {
        let mut progress = Progress::new();
        progress.toggle_goal(Goal::Widgets);
        progress.toggle_goal(Goal::Chat);
        progress.toggle_goal(Goal::Music);
        assert_eq!(
            progress.first_steps(),
            vec![Goal::Chat, Goal::Music, Goal::Widgets]
        );
    }

    #[test]
    fn desmarcar_un_objetivo_quita_tambien_su_paso_tachado() {
        let mut progress = Progress::new();
        progress.toggle_goal(Goal::Commands);
        progress.toggle_done(Goal::Commands);
        assert_eq!(progress.done, vec![Goal::Commands]);
        progress.toggle_goal(Goal::Commands);
        assert!(progress.goals.is_empty());
        assert!(progress.done.is_empty());
    }

    #[test]
    fn un_paso_de_un_objetivo_sin_marcar_no_se_puede_tachar() {
        let mut progress = Progress::new();
        progress.toggle_done(Goal::Voice);
        assert!(progress.done.is_empty());
    }

    #[test]
    fn tachar_dos_veces_deja_el_paso_sin_tachar() {
        let mut progress = Progress::new();
        progress.toggle_goal(Goal::Rewards);
        progress.toggle_done(Goal::Rewards);
        progress.toggle_done(Goal::Rewards);
        assert!(progress.done.is_empty());
    }

    #[test]
    fn cada_objetivo_lleva_a_una_pantalla_distinta_del_contenido() {
        let screens: Vec<Destination> = Goal::ALL.into_iter().map(Goal::destination).collect();
        for (index, screen) in screens.iter().enumerate() {
            assert!(
                !screens[..index].contains(screen),
                "{screen:?} se repite entre los objetivos"
            );
            assert!(
                !matches!(
                    screen,
                    Destination::Notifications | Destination::Settings | Destination::Logs
                ),
                "{screen:?} no es un objetivo de bienvenida"
            );
        }
    }

    #[test]
    fn todos_los_textos_del_menu_existen_en_espanol() {
        for goal in Goal::ALL {
            for text in [goal.title(), goal.hint(), goal.task()] {
                assert!(!text.starts_with("welcome-"), "falta un texto: {text}");
            }
        }
    }
}
