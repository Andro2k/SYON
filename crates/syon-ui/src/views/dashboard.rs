//! Panel de inicio: estado de cada plataforma y resumen de lo visto en el chat desde que se abrió la aplicación.

use crate::i18n::t;
use crate::press::pressable;
use crate::{
    assets::brand,
    models::{PLATFORMS, UiState},
    router::Destination,
    shell::Shell,
    views::connections::{Tone, status_label},
};
use gpui_kit::component::{
    ActiveTheme, Icon, Sizable as _, StyledExt, button::Button, h_flex, tag::Tag, v_flex,
};
use gpui_kit::{
    App, Context, Div, Entity, IntoElement, ParentElement, Render, Styled, Subscription,
    WeakEntity, Window, div, prelude::*, px, relative, rgb,
};
use syon_domain::Platform;

/// Cuántas filas muestra cada clasificación.
const TOP: usize = 5;

/// Porcentaje entero de `part` sobre `total`; 0 si no hay nada.
fn percent(part: u64, total: u64) -> u64 {
    (part * 100).checked_div(total).unwrap_or(0)
}

/// Marco común de las tarjetas.
fn card(cx: &App) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(0.0))
        .gap_2()
        .p_3()
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius)
}

fn stat(title: String, value: String, cx: &App) -> Div {
    card(cx)
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .child(div().text_2xl().font_semibold().child(value))
}

/// Vista del panel de inicio.
pub(crate) struct DashboardView {
    state: Entity<UiState>,
    shell: WeakEntity<Shell>,
    _state: Subscription,
}

impl DashboardView {
    pub(crate) fn new(
        state: Entity<UiState>,
        shell: WeakEntity<Shell>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            shell,
            _state: observe,
        }
    }

    fn platform_card(&self, platform: Platform, cx: &mut Context<Self>) -> Div {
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
            .small()
            .child(text)
        });
        card(cx)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(Icon::default().path(icon).size_5().text_color(rgb(color)))
                    .child(div().flex_1().font_semibold().child(name))
                    .children(tag),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(t!(
                        "dashboard-platform-messages",
                        count = count,
                        percent = percent(count, total)
                    )),
            )
            .child(pressable(
                ("press-dashboard-manage", platform as usize),
                Button::new(("dashboard-manage", platform as usize))
                    .label(t!("dashboard-manage"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shell
                            .update(cx, |shell, cx| shell.select(Destination::Connections, cx))
                            .ok();
                    })),
            ))
    }

    fn top_chatters(&self, cx: &App) -> Div {
        let muted = cx.theme().muted_foreground;
        let top = self.state.read(cx).session.top_chatters(TOP);
        let empty = top.is_empty();
        card(cx)
            .child(div().font_semibold().child(t!("dashboard-top-chatters")))
            .when(empty, |this| {
                this.child(div().text_color(muted).child(t!("dashboard-no-chatters")))
            })
            .children(
                top.into_iter()
                    .enumerate()
                    .map(|(index, (platform, name, count))| {
                        let (_, icon, color) = brand(platform);
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().text_color(muted).child(format!("#{}", index + 1)))
                            .child(Icon::default().path(icon).size_4().text_color(rgb(color)))
                            .child(div().flex_1().truncate().child(name.to_owned()))
                            .child(div().child(count.to_string()))
                    }),
            )
    }

    fn top_commands(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let (muted, track, bar) = (theme.muted_foreground, theme.muted, theme.primary);
        let state = self.state.read(cx);
        let prefix = &state.settings.settings.chat.prefix;
        let top = state.session.top_commands(TOP);
        let max = top.first().map_or(1, |(_, count)| *count);
        let empty = top.is_empty();
        card(cx)
            .child(div().font_semibold().child(t!("dashboard-top-commands")))
            .when(empty, |this| {
                this.child(div().text_color(muted).child(t!("dashboard-no-commands")))
            })
            .children(top.into_iter().map(|(name, count)| {
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .w(px(110.0))
                            .truncate()
                            .child(format!("{prefix}{name}")),
                    )
                    .child(
                        div().flex_1().h(px(8.0)).rounded_full().bg(track).child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(bar)
                                .w(relative(count as f32 / max as f32)),
                        ),
                    )
                    .child(div().child(count.to_string()))
            }))
    }
}

impl Render for DashboardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut platforms = h_flex().gap_3().items_stretch();
        for platform in PLATFORMS {
            platforms = platforms.child(self.platform_card(platform, cx));
        }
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
        let stats = h_flex()
            .gap_3()
            .child(stat(
                t!("dashboard-messages"),
                session.total_messages().to_string(),
                cx,
            ))
            .child(stat(
                t!("dashboard-participants"),
                session.participants().to_string(),
                cx,
            ))
            .child(stat(
                t!("dashboard-command-uses"),
                session.command_uses().to_string(),
                cx,
            ))
            .child(stat(
                t!("dashboard-active-commands"),
                active.to_string(),
                cx,
            ));
        v_flex()
            .id("dashboard")
            .size_full()
            .px_4()
            .pb_4()
            .gap_3()
            .overflow_y_scroll()
            .child(platforms)
            .child(stats)
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(self.top_chatters(cx))
                    .child(self.top_commands(cx)),
            )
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
