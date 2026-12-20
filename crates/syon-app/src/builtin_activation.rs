//! Activar un widget o la orden `!tts` enciende su comando integrado.
//!
//! Un comando integrado responde cuando está disponible (su widget, la voz con `!tts`, la música…) **y** su regla no lo
//! tiene apagado ([`BuiltinRule::enabled`]). Sin regla, la regla es «encendido». Una regla apagada puede venir de haber
//! apagado el comando a mano o de una importación (en MiniKick los widgets nacen con su comando apagado), y entonces
//! encender el widget no bastaba: la pantalla Comandos seguía apagada y el comando no respondía. Aquí se resuelve con
//! una regla: el usuario que enciende un widget o `!tts` quiere su comando, así que se enciende. Apagarlos no toca la
//! regla.

use crate::{BuiltinCommand, OverlayWidgetsSettings, Settings, Widget, resolve_command_names};

/// El comando integrado que tiene `widget`, si lo tiene.
#[must_use]
pub const fn widget_command(widget: Widget) -> Option<BuiltinCommand> {
    match widget {
        Widget::Shoutout => Some(BuiltinCommand::Shoutout),
        Widget::EmoteCombo => Some(BuiltinCommand::Combo),
        Widget::Deaths => Some(BuiltinCommand::Deaths),
        Widget::Score => Some(BuiltinCommand::Score),
        Widget::Chatters => Some(BuiltinCommand::Chatters),
        Widget::Timer => Some(BuiltinCommand::Timer),
        Widget::Stopwatch => Some(BuiltinCommand::Stopwatch),
        Widget::Poll | Widget::Pinned | Widget::Clock | Widget::EmoteExplosion => None,
    }
}

/// Enciende la regla de `command` si existe y está apagada. Sin regla no hay nada que encender.
fn enable_rule(settings: &mut Settings, command: BuiltinCommand) -> bool {
    match settings.chat.builtins.get_mut(&command) {
        Some(rule) if !rule.enabled => {
            rule.enabled = true;
            true
        }
        _ => false,
    }
}

/// Enciende el comando de cada widget que `before` tenía apagado y `settings` tiene encendido. Devuelve los avisos de
/// nombres que hubo que cambiar porque el comando vuelve a ocupar su nombre.
pub fn enable_commands_of_new_widgets(
    settings: &mut Settings,
    before: &OverlayWidgetsSettings,
) -> Vec<String> {
    let newly_on: Vec<Widget> = Widget::ALL
        .into_iter()
        .filter(|widget| {
            settings.overlay.widgets.is_enabled(*widget) && !before.is_enabled(*widget)
        })
        .collect();
    let mut changed = false;
    for widget in newly_on {
        if let Some(command) = widget_command(widget) {
            changed |= enable_rule(settings, command);
        }
    }
    notices(settings, changed)
}

/// Enciende el comando `!tts` si `use_command` acaba de activarse y su regla estaba apagada.
pub fn enable_tts_command(settings: &mut Settings, was_on: bool) -> Vec<String> {
    let changed = settings.tts.use_command && !was_on && enable_rule(settings, BuiltinCommand::Tts);
    notices(settings, changed)
}

fn notices(settings: &mut Settings, changed: bool) -> Vec<String> {
    if changed {
        resolve_command_names(settings)
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BuiltinRule, ChatCommand};

    fn rule(enabled: bool) -> BuiltinRule {
        BuiltinRule {
            enabled,
            aliases: vec!["crono".into()],
            allowed_roles: Vec::new(),
            platforms: Vec::new(),
            cooldown_seconds: 7,
        }
    }

    fn with_widget(settings: &mut Settings, widget: Widget) {
        settings.overlay.widgets.enabled.push(widget);
    }

    #[test]
    fn encender_un_widget_enciende_su_comando_apagado_y_conserva_el_resto_de_la_regla() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Stopwatch, rule(false));
        let before = settings.overlay.widgets.clone();
        with_widget(&mut settings, Widget::Stopwatch);

        enable_commands_of_new_widgets(&mut settings, &before);

        let kept = &settings.chat.builtins[&BuiltinCommand::Stopwatch];
        assert!(kept.enabled);
        assert_eq!(
            (kept.aliases.as_slice(), kept.cooldown_seconds),
            (&["crono".to_owned()][..], 7)
        );
    }

    #[test]
    fn solo_actua_sobre_los_widgets_recien_encendidos() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Score, rule(false));
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Deaths, rule(false));
        with_widget(&mut settings, Widget::Score);
        let before = settings.overlay.widgets.clone();
        with_widget(&mut settings, Widget::Deaths);

        enable_commands_of_new_widgets(&mut settings, &before);

        assert!(settings.chat.builtins[&BuiltinCommand::Deaths].enabled);
        assert!(
            !settings.chat.builtins[&BuiltinCommand::Score].enabled,
            "ya estaba encendido: no se toca"
        );
    }

    #[test]
    fn sin_regla_o_sin_comando_no_se_crea_nada() {
        let mut settings = Settings::default();
        let before = settings.overlay.widgets.clone();
        with_widget(&mut settings, Widget::Timer);
        with_widget(&mut settings, Widget::Clock);

        enable_commands_of_new_widgets(&mut settings, &before);

        assert!(settings.chat.builtins.is_empty());
        assert_eq!(widget_command(Widget::Clock), None);
    }

    #[test]
    fn apagar_un_widget_no_toca_su_comando() {
        let mut settings = Settings::default();
        with_widget(&mut settings, Widget::EmoteCombo);
        let before = settings.overlay.widgets.clone();
        settings.overlay.widgets.enabled.clear();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Combo, rule(false));

        enable_commands_of_new_widgets(&mut settings, &before);

        assert!(!settings.chat.builtins[&BuiltinCommand::Combo].enabled);
    }

    #[test]
    fn activar_usar_comando_tts_enciende_su_regla_solo_al_pasar_de_apagado_a_encendido() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Tts, rule(false));
        settings.tts.use_command = true;

        enable_tts_command(&mut settings, true);
        assert!(
            !settings.chat.builtins[&BuiltinCommand::Tts].enabled,
            "ya estaba activado"
        );

        enable_tts_command(&mut settings, false);
        assert!(settings.chat.builtins[&BuiltinCommand::Tts].enabled);
    }

    #[test]
    fn desactivar_usar_comando_tts_no_enciende_nada() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Tts, rule(false));
        settings.tts.use_command = false;

        enable_tts_command(&mut settings, true);

        assert!(!settings.chat.builtins[&BuiltinCommand::Tts].enabled);
    }

    #[test]
    fn al_volver_a_ocupar_su_nombre_gana_el_integrado_y_se_avisa() {
        let mut settings = Settings::default();
        settings
            .chat
            .builtins
            .insert(BuiltinCommand::Stopwatch, rule(false));
        settings.chat.commands.push(ChatCommand {
            name: "cronometro".into(),
            aliases: Vec::new(),
            response: "mío".into(),
            enabled: true,
            platforms: Vec::new(),
            allowed_roles: Vec::new(),
            pattern: None,
            cooldown_seconds: 0,
        });
        let before = settings.overlay.widgets.clone();
        with_widget(&mut settings, Widget::Stopwatch);

        let notices = enable_commands_of_new_widgets(&mut settings, &before);

        assert!(!notices.is_empty());
        assert_ne!(settings.chat.commands[0].name, "cronometro");
    }
}
