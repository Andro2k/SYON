//! Diálogo de una playlist: reproducirla, borrarla, añadirle pistas y quitarlas.
//!
//! Se abre desde su portada en Música y se redibuja con el estado; si la playlist se borra, se cierra.

use crate::confirm;
use crate::i18n::t;
use crate::press::pressable;
use crate::scroll::bounded;
use crate::views::music::{clock, cover};
use crate::{
    bridge::EngineBridge,
    models::{MusicFeedback, PlaylistContents, UiState},
};
use gpui_kit::ScrollHandle;
use gpui_kit::assets::IconName as CatalogIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Subscription,
    Window, div, prelude::*, px,
};
use std::{io, rc::Rc};
use syon_app::Track;

/// Contenido del diálogo de una playlist.
pub(super) struct PlaylistDialog {
    state: Entity<UiState>,
    bridge: Rc<EngineBridge>,
    name: String,
    add_track: Entity<InputState>,
    /// El aviso que ya había al abrir: solo se muestran los posteriores.
    old_feedback: Option<MusicFeedback>,
    scroll: ScrollHandle,
    launch_error: Option<String>,
    closed: bool,
    _subscriptions: [Subscription; 2],
}

impl PlaylistDialog {
    pub(super) fn new(
        state: Entity<UiState>,
        bridge: Rc<EngineBridge>,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let add_track =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("music-playlist-add-hint")));
        let subscriptions = [
            cx.observe_in(&state, window, |this, state, window, cx| {
                let library = state.read(cx).music_library.data();
                let gone = library.loaded
                    && library.error.is_none()
                    && !library.playlists.iter().any(|one| one.name == this.name);
                if gone && !this.closed {
                    this.closed = true;
                    window.close_dialog(cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(
                &add_track,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.submit_add_track(this.name.clone(), window, cx);
                    }
                },
            ),
        ];
        let old_feedback = state.read(cx).music_library.feedback().cloned();
        Self {
            scroll: ScrollHandle::new(),
            state,
            bridge,
            name,
            add_track,
            old_feedback,
            launch_error: None,
            closed: false,
            _subscriptions: subscriptions,
        }
    }

    /// Guarda el motivo si la orden no se pudo lanzar; si salió, borra el anterior.
    fn note(&mut self, result: io::Result<()>) {
        self.launch_error = result
            .err()
            .map(|error| t!("music-launch-failed", error = error.to_string()));
    }

    fn submit_add_track(&mut self, playlist: String, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.add_track.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let result = self.bridge.add_to_playlist(playlist, text);
        self.note(result);
        self.add_track
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn confirm_delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let (view, name_to_delete) = (view.clone(), name.clone());
            confirm::destructive(alert, Icon::new(CatalogIcon::Trash), cx)
                .title(t!("music-delete-title", name = name.as_str()))
                .description(t!("music-delete-description"))
                .ok_text(t!("music-delete"))
                .cancel_text(t!("music-cancel"))
                .on_ok(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        let result = this.bridge.delete_playlist(name_to_delete.clone());
                        this.note(result);
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn contents(&self, open: &PlaylistContents, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let (play_name, front_name, delete_name, add_name) = (
            open.name.clone(),
            open.name.clone(),
            open.name.clone(),
            open.name.clone(),
        );
        let mut detail = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(pressable(
                        "press-music-playlist-play",
                        Button::new("music-playlist-play")
                            .small()
                            .primary()
                            .label(t!("music-playlist-play"))
                            .disabled(open.tracks.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let result = this.bridge.play_playlist(play_name.clone(), false);
                                this.note(result);
                                cx.notify();
                            })),
                    ))
                    .child(pressable(
                        "press-music-playlist-front",
                        Button::new("music-playlist-front")
                            .small()
                            .label(t!("music-playlist-play-first"))
                            .disabled(open.tracks.is_empty())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let result = this.bridge.play_playlist(front_name.clone(), true);
                                this.note(result);
                                cx.notify();
                            })),
                    ))
                    .child(pressable(
                        "press-music-playlist-delete",
                        Button::new("music-playlist-delete")
                            .small()
                            .danger()
                            .label(t!("music-delete"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.confirm_delete(delete_name.clone(), window, cx);
                            })),
                    )),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.add_track)))
                    .child(pressable(
                        "press-music-playlist-add",
                        Button::new("music-playlist-add")
                            .label(t!("music-playlist-add"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.submit_add_track(add_name.clone(), window, cx);
                            })),
                    )),
            );
        if open.tracks.is_empty() {
            detail = detail.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(t!("music-playlist-empty")),
            );
        }
        let mut rows = v_flex().gap_2();
        for (index, track) in open.tracks.iter().enumerate() {
            rows = rows.child(self.track_row(&open.name, index, track, cx));
        }
        detail.child(bounded("playlist-tracks", 420.0, &self.scroll, rows))
    }

    fn track_row(
        &self,
        playlist: &str,
        index: usize,
        track: &Track,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = cx.theme().muted_foreground;
        let name = playlist.to_owned();
        h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .w(px(24.0))
                    .text_sm()
                    .text_color(muted)
                    .child((index + 1).to_string()),
            )
            .child(cover(&self.state, Some(track), 36.0, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .truncate()
                            .child(SharedString::from(track.title.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .truncate()
                            .child(SharedString::from(format!(
                                "{} · {}",
                                track.artist,
                                clock(track.duration)
                            ))),
                    ),
            )
            .child(pressable(
                ("press-music-track-remove", index),
                Button::new(("music-track-remove", index))
                    .small()
                    .ghost()
                    .icon(CatalogIcon::Trash)
                    .accessibility_label(t!("music-playlist-remove"))
                    .tooltip(t!("music-playlist-remove"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.bridge.remove_from_playlist(name.clone(), index + 1);
                        this.note(result);
                        cx.notify();
                    })),
            ))
    }
}

impl Render for PlaylistDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger, success) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.danger, theme.success)
        };
        let model = self.state.read(cx);
        let open = model
            .music_library
            .data()
            .selected
            .clone()
            .filter(|open| open.name == self.name);
        let feedback = model
            .music_library
            .feedback()
            .filter(|feedback| Some(*feedback) != self.old_feedback.as_ref())
            .cloned();
        let line = match (&self.launch_error, feedback) {
            (Some(error), _) => Some((error.clone(), danger)),
            (None, Some(feedback)) => {
                Some((feedback.text, if feedback.ok { success } else { danger }))
            }
            (None, None) => None,
        };
        let content = match &open {
            Some(open) => self.contents(open, cx),
            None => div().text_sm().text_color(muted).child(t!("music-loading")),
        };
        v_flex()
            .gap_2()
            .when_some(line, |this, (text, color)| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(color)
                        .child(SharedString::from(text)),
                )
            })
            .child(content)
    }
}
