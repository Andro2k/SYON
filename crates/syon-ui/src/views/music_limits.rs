//! Límites de los pedidos de música: cuánto cabe en la cola y qué puede pedir cada persona.

use crate::bridge::EngineBridge;
use crate::i18n::t;
use crate::models::UiState;
use crate::views::controls::{choice_row, numbers};
use gpui_kit::component::{ActiveTheme, Sizable as _, button::Button, switch::Switch, v_flex};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*,
};
use std::rc::Rc;
use syon_app::MusicSettings;

const QUEUE: [usize; 4] = [10, 25, 50, 100];
const PER_USER: [usize; 4] = [1, 3, 5, 10];
const COOLDOWN: [u64; 5] = [0, 30, 60, 120, 300];
const MINUTES: [u64; 4] = [5, 10, 15, 30];
const MEGABYTES: [u64; 4] = [24, 48, 96, 192];

/// Panel plegable de la pantalla de Música.
pub(crate) struct MusicLimitsPanel {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    open: bool,
    error: Option<String>,
    _observe: Subscription,
}

impl MusicLimitsPanel {
    pub(crate) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            bridge,
            open: false,
            error: None,
            _observe: observe,
        }
    }

    fn save(
        &mut self,
        edit: impl FnOnce(&mut MusicSettings) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.error = self
            .bridge
            .save_music_options(edit)
            .err()
            .map(|error| error.to_string());
        cx.notify();
    }
}

impl Render for MusicLimitsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, radius, danger) = {
            let theme = cx.theme();
            (theme.border, theme.radius, theme.danger)
        };
        let music = self.state.read(cx).settings.settings.music.clone();
        let toggle = Button::new("music-limits-toggle")
            .small()
            .label(t!("music-limits"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            }));
        let panel = v_flex().gap_2().items_start().child(toggle);
        if !self.open {
            return panel;
        }
        let rows = v_flex()
            .w_full()
            .gap_3()
            .p_3()
            .border_1()
            .border_color(border)
            .rounded(radius)
            .child(choice_row(
                "music-queue-size",
                t!("music-limit-queue"),
                numbers(&QUEUE),
                music.max_queue_size,
                cx,
                |this: &mut Self, value, cx| this.save(move |m| m.max_queue_size = value, cx),
            ))
            .child(choice_row(
                "music-per-user",
                t!("music-limit-user"),
                numbers(&PER_USER),
                music.max_user_songs,
                cx,
                |this: &mut Self, value, cx| this.save(move |m| m.max_user_songs = value, cx),
            ))
            .child(choice_row(
                "music-cooldown",
                t!("music-limit-cooldown"),
                numbers(&COOLDOWN),
                music.user_cooldown_seconds,
                cx,
                |this: &mut Self, value, cx| {
                    this.save(move |m| m.user_cooldown_seconds = value, cx);
                },
            ))
            .child(choice_row(
                "music-duration",
                t!("music-limit-duration"),
                numbers(&MINUTES),
                music.max_song_duration_minutes,
                cx,
                |this: &mut Self, value, cx| {
                    this.save(move |m| m.max_song_duration_minutes = value, cx);
                },
            ))
            .child(choice_row(
                "music-size",
                t!("music-limit-size"),
                numbers(&MEGABYTES),
                music.max_track_mb,
                cx,
                |this: &mut Self, value, cx| this.save(move |m| m.max_track_mb = value, cx),
            ))
            .child(
                Switch::new("music-persist-queue")
                    .label(t!("music-limit-persist"))
                    .checked(music.persist_queue)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.save(move |m| m.persist_queue = checked, cx);
                    })),
            )
            .when_some(self.error.clone(), |this, error| {
                this.child(div().text_color(danger).child(SharedString::from(error)))
            });
        panel.child(rows)
    }
}
