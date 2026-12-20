//! Bloque `commands` del respaldo: los comandos propios y las reglas de los que SYON ya trae (diseño 030).

use crate::fields::{flag, items, number, raw_list, string_list, text};
use regex::RegexBuilder;
use serde_json::Value;
use std::collections::HashSet;
use syon_app::{
    BuiltinCommand, BuiltinRule, ChatCommand, ImportCategory, ImportIssue, ImportIssueKind,
    ImportPlan, MAX_COMMAND_COOLDOWN_SECONDS, MinimumChatRole, check_command, roles_from_minimum,
};
use syon_domain::Platform;

/// Prefijo de los comandos de SYON: es siempre `!` y no se puede cambiar.
const PREFIX: &str = "!";
/// Los comandos que trae MiniKick como complemento responden `[PLUGIN_<nombre>]`.
const PLUGIN_MARK: &str = "PLUGIN_";
/// Complemento de MiniKick (lo que va entre `[PLUGIN_` y `]` en su respuesta) y el integrado de SYON que lo sustituye.
/// Sin equivalente en SYON: `CHAT_SYSTTS`, `CHAT_TTS_MUTE`, `CHAT_TTS_BLOCK`, `CHAT_TTS_SKIP`, `CHAT_COMMANDS` y
/// `WIDGET_EXPLOSION`.
const BUILTIN_PLUGINS: [(&str, BuiltinCommand); 16] = [
    ("MUSIC_SR", BuiltinCommand::Request),
    ("MUSIC_SKIP", BuiltinCommand::Skip),
    ("MUSIC_SONG", BuiltinCommand::Song),
    ("MUSIC_PAUSE", BuiltinCommand::Pause),
    ("MUSIC_RESUME", BuiltinCommand::Resume),
    ("MUSIC_PLAYLIST", BuiltinCommand::Playlist),
    ("MUSIC_VOLUME", BuiltinCommand::Volume),
    ("WIDGET_SO", BuiltinCommand::Shoutout),
    ("WIDGET_COMBO", BuiltinCommand::Combo),
    ("WIDGET_DEATH", BuiltinCommand::Deaths),
    ("WIDGET_SCORE", BuiltinCommand::Score),
    ("WIDGET_CHATTERS", BuiltinCommand::Chatters),
    ("WIDGET_TIMER", BuiltinCommand::Timer),
    ("WIDGET_STOPWATCH", BuiltinCommand::Stopwatch),
    ("CHAT_TTS", BuiltinCommand::Tts),
    ("CHAT_GIF", BuiltinCommand::Gif),
];

/// Traduce los comandos del respaldo y los deja en `plan`. Lo que no vale va a `plan.issues`.
pub(crate) fn read(block: &Value, plan: &mut ImportPlan) {
    for item in items(block) {
        let Some(trigger) = text(item, "trigger") else {
            plan.issues.push(ImportIssue {
                category: ImportCategory::Commands,
                item: String::new(),
                kind: ImportIssueKind::Invalid("no tiene comando".to_owned()),
            });
            continue;
        };
        let plugin = text(item, "response").and_then(|response| plugin_name(&response));
        let is_plugin = plugin.is_some();
        let result = if let Some(plugin) = plugin {
            builtin(item, &trigger, &plugin, plan)
        } else {
            custom(item, &trigger, &mut plan.warnings).map(|command| plan.commands.push(command))
        };
        if let Err(kind) = result {
            let category = if is_plugin {
                ImportCategory::Builtins
            } else {
                ImportCategory::Commands
            };
            plan.issues.push(ImportIssue {
                category,
                item: format!("{PREFIX}{}", bare(&trigger)),
                kind,
            });
        }
    }
}

/// Nombre del complemento si `response` es la marca `[PLUGIN_<nombre>]` de MiniKick, en mayúsculas.
fn plugin_name(response: &str) -> Option<String> {
    let inner = response.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (mark, name) = inner.split_at_checked(PLUGIN_MARK.len())?;
    mark.eq_ignore_ascii_case(PLUGIN_MARK)
        .then(|| name.trim().to_uppercase())
}

/// Un comando que trae SYON: se traducen sus restricciones a una [`BuiltinRule`].
fn builtin(
    item: &Value,
    trigger: &str,
    plugin: &str,
    plan: &mut ImportPlan,
) -> Result<(), ImportIssueKind> {
    let key = bare(trigger).to_lowercase();
    let &(_, command) = BUILTIN_PLUGINS
        .iter()
        .find(|(name, _)| *name == plugin)
        .ok_or(ImportIssueKind::NoEquivalent)?;
    if plan
        .builtins
        .iter()
        .any(|(existing, _)| *existing == command)
    {
        return Err(ImportIssueKind::Repeated);
    }
    // El nombre que tenía en MiniKick pasa a alias: al aplicar se quita si es el propio de SYON.
    let mut aliases = vec![bare(trigger).to_owned()];
    aliases.extend(clean_aliases(
        string_list(item, "aliases"),
        &key,
        &mut plan.warnings,
    ));
    let rule = BuiltinRule {
        enabled: flag(item, "is_active", true),
        aliases,
        allowed_roles: roles_from_minimum(minimum_role(item)?),
        platforms: platforms(item)?,
        cooldown_seconds: cooldown(item),
    };
    plan.builtins.push((command, rule));
    Ok(())
}

/// Un comando del usuario: nombre, alias, respuesta, y un patrón si el de MiniKick era una expresión regular.
fn custom(
    item: &Value,
    trigger: &str,
    warnings: &mut Vec<String>,
) -> Result<ChatCommand, ImportIssueKind> {
    let name = bare(trigger)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_");
    let response = text(item, "response")
        .ok_or_else(|| ImportIssueKind::Invalid("no tiene respuesta".to_owned()))?;
    let (aliases, pattern) = if flag(item, "is_regex", false) {
        (Vec::new(), Some(pattern(item)?))
    } else {
        let aliases = clean_aliases(string_list(item, "aliases"), &name, warnings);
        (aliases, None)
    };
    // Un nombre o alias que no valga (vacío, largo, con prefijo) o una respuesta demasiado larga se rechazan con las
    // mismas reglas que usa SYON al guardar un comando.
    check_command(PREFIX, &name, &aliases, &response, &mut HashSet::new()).map_err(|reason| {
        // Los errores de SYON empiezan por la clave de `settings.toml`; al usuario le sobra.
        let detail = reason.strip_prefix("chat.commands.").unwrap_or(&reason);
        ImportIssueKind::Invalid(detail.to_owned())
    })?;
    Ok(ChatCommand {
        name,
        aliases,
        response,
        enabled: flag(item, "is_active", true),
        platforms: platforms(item)?,
        allowed_roles: roles_from_minimum(minimum_role(item)?),
        pattern,
        cooldown_seconds: cooldown(item),
    })
}

/// La expresión regular de un comando de MiniKick, que guarda en `aliases`. Varias se unen con `|`. Se valida con
/// las mismas condiciones que el engine al compilar un patrón: el motor `regex` (sin *look-around*), un tamaño
/// máximo y que no coincida con un texto vacío.
fn pattern(item: &Value) -> Result<String, ImportIssueKind> {
    let mut patterns = raw_list(item, "aliases");
    let joined = match patterns.len() {
        0 => {
            return Err(ImportIssueKind::Invalid(
                "es una expresión regular sin patrón".to_owned(),
            ));
        }
        1 => patterns.remove(0),
        _ => patterns
            .iter()
            .map(|pattern| format!("(?:{pattern})"))
            .collect::<Vec<_>>()
            .join("|"),
    };
    let regex = RegexBuilder::new(&joined)
        .size_limit(1 << 20)
        .build()
        .map_err(|error| ImportIssueKind::InvalidPattern(error.to_string()))?;
    if regex.is_match("") {
        return Err(ImportIssueKind::InvalidPattern(
            "coincide con un texto vacío: respondería a cualquier mensaje".to_owned(),
        ));
    }
    Ok(joined)
}

/// Nombre sin el prefijo `!` ni espacios en los extremos.
fn bare(name: &str) -> &str {
    name.trim().trim_start_matches(PREFIX).trim()
}

/// Alias sin prefijo, sin repetir y sin el propio nombre. Los que no valen se descartan y se avisa.
fn clean_aliases(raw: Vec<String>, own: &str, warnings: &mut Vec<String>) -> Vec<String> {
    let mut seen = HashSet::from([own.to_lowercase()]);
    let mut aliases = Vec::new();
    for alias in raw {
        let alias = bare(&alias).to_owned();
        if alias.is_empty() || !seen.insert(alias.to_lowercase()) {
            continue;
        }
        if alias.chars().any(char::is_whitespace) || alias.chars().count() > 64 {
            warnings.push(format!(
                "comando {PREFIX}{own}: el alias «{alias}» se descartó porque tiene espacios o es demasiado largo"
            ));
            continue;
        }
        aliases.push(alias);
    }
    aliases
}

/// El permiso de MiniKick es un único rol mínimo. Uno desconocido no se adivina: abriría o cerraría un comando por
/// error, así que el comando se omite y se explica.
fn minimum_role(item: &Value) -> Result<MinimumChatRole, ImportIssueKind> {
    let unknown = |value: &str| {
        ImportIssueKind::Invalid(format!(
            "permiso desconocido «{value}»; no se importa para no abrirlo ni cerrarlo por error"
        ))
    };
    match item.get("permission") {
        None | Some(Value::Null) => Ok(MinimumChatRole::Everyone),
        Some(Value::String(value)) => match value.trim().to_lowercase().as_str() {
            "" | "everyone" | "all" | "todos" | "viewer" | "viewers" | "public" => {
                Ok(MinimumChatRole::Everyone)
            }
            "subscriber" | "subscribers" | "sub" | "subs" | "suscriptor" | "suscriptores" => {
                Ok(MinimumChatRole::Subscriber)
            }
            "vip" | "vips" => Ok(MinimumChatRole::Vip),
            "moderator" | "moderators" | "mod" | "mods" | "moderador" | "moderadores" => {
                Ok(MinimumChatRole::Moderator)
            }
            "broadcaster" | "streamer" | "owner" | "host" | "admin" | "propietario" => {
                Ok(MinimumChatRole::Broadcaster)
            }
            other => Err(unknown(other)),
        },
        Some(other) => Err(unknown(&other.to_string())),
    }
}

/// Plataformas de SYON donde responde: las dos se escriben como lista vacía.
fn platforms(item: &Value) -> Result<Vec<Platform>, ImportIssueKind> {
    match (
        flag(item, "apply_kick", true),
        flag(item, "apply_twitch", true),
    ) {
        (true, true) => Ok(Vec::new()),
        (true, false) => Ok(vec![Platform::Kick]),
        (false, true) => Ok(vec![Platform::Twitch]),
        (false, false) => Err(ImportIssueKind::NoEquivalent),
    }
}

/// Espera por usuario, en segundos y dentro del máximo de SYON.
fn cooldown(item: &Value) -> u64 {
    let seconds = number(item, "cooldown").unwrap_or(0.0).round();
    (seconds.max(0.0) as u64).min(MAX_COMMAND_COOLDOWN_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read_all(block: Value) -> ImportPlan {
        let mut plan = ImportPlan::default();
        read(&block, &mut plan);
        plan
    }

    #[test]
    fn un_comando_propio_conserva_nombre_alias_respuesta_y_restricciones() {
        let plan = read_all(json!([{
            "trigger": "!redes", "aliases": ["!social", "rrss"], "response": "Sígueme en todo",
            "is_active": true, "cooldown": 30, "apply_kick": true, "apply_twitch": false,
            "permission": "moderator", "is_regex": false
        }]));

        let command = &plan.commands[0];
        assert_eq!(command.name, "redes");
        assert_eq!(command.aliases, ["social", "rrss"]);
        assert_eq!(command.response, "Sígueme en todo");
        assert!(command.enabled);
        assert_eq!(command.platforms, [Platform::Kick]);
        assert_eq!(command.allowed_roles, [MinimumChatRole::Moderator]);
        assert_eq!(command.cooldown_seconds, 30);
        assert_eq!(command.pattern, None);
        assert!(plan.issues.is_empty());
    }

    #[test]
    fn un_comando_regex_lleva_el_patron_de_los_alias() {
        let plan = read_all(json!([{
            "trigger": "saludo bot", "aliases": "\\b(hola|buenas)\\b, tardes", "response": "Hola",
            "is_regex": true
        }]));

        let command = &plan.commands[0];
        assert_eq!(command.name, "saludo_bot");
        assert!(command.aliases.is_empty());
        assert_eq!(
            command.pattern.as_deref(),
            Some("\\b(hola|buenas)\\b, tardes")
        );
    }

    #[test]
    fn varios_patrones_se_unen_con_o() {
        let plan = read_all(json!([{
            "trigger": "x", "aliases": ["hola", "buenas"], "response": "Hola", "is_regex": true
        }]));
        assert_eq!(
            plan.commands[0].pattern.as_deref(),
            Some("(?:hola)|(?:buenas)")
        );
    }

    #[test]
    fn un_patron_con_look_around_o_vacio_no_entra() {
        let plan = read_all(json!([
            {"trigger": "a", "aliases": "(?<=x)y", "response": "r", "is_regex": true},
            {"trigger": "b", "aliases": "a*", "response": "r", "is_regex": true},
            {"trigger": "c", "aliases": [], "response": "r", "is_regex": true}
        ]));
        assert!(plan.commands.is_empty());
        assert!(matches!(
            plan.issues[0].kind,
            ImportIssueKind::InvalidPattern(_)
        ));
        assert!(matches!(
            plan.issues[1].kind,
            ImportIssueKind::InvalidPattern(_)
        ));
        assert!(matches!(plan.issues[2].kind, ImportIssueKind::Invalid(_)));
    }

    #[test]
    fn un_comando_de_complemento_se_convierte_en_regla_del_integrado() {
        let plan = read_all(json!([{
            "trigger": "!vol", "aliases": "!volume, !volumen", "response": "[PLUGIN_MUSIC_VOLUME]",
            "is_active": false, "cooldown": 5, "permission": "vip",
            "apply_kick": false, "apply_twitch": true
        }]));

        let (command, rule) = &plan.builtins[0];
        assert_eq!(*command, BuiltinCommand::Volume);
        assert!(!rule.enabled);
        assert_eq!(rule.aliases, ["vol", "volume", "volumen"]);
        assert_eq!(
            rule.allowed_roles,
            [MinimumChatRole::Vip, MinimumChatRole::Moderator]
        );
        assert_eq!(rule.platforms, [Platform::Twitch]);
        assert_eq!(rule.cooldown_seconds, 5);
        assert!(plan.commands.is_empty());
    }

    #[test]
    fn los_complementos_se_reconocen_por_su_identificador_aunque_se_renombre_el_comando() {
        let plugins = [
            "MUSIC_SR",
            "MUSIC_SKIP",
            "MUSIC_SONG",
            "MUSIC_PAUSE",
            "MUSIC_RESUME",
            "MUSIC_PLAYLIST",
            "MUSIC_VOLUME",
            "WIDGET_SO",
            "WIDGET_COMBO",
            "WIDGET_DEATH",
            "WIDGET_SCORE",
            "WIDGET_CHATTERS",
            "WIDGET_TIMER",
            "WIDGET_STOPWATCH",
            "CHAT_TTS",
            "CHAT_GIF",
        ];
        let block = Value::Array(
            plugins
                .iter()
                .enumerate()
                .map(|(n, plugin)| json!({"trigger": format!("!otro{n}"), "response": format!("[plugin_{plugin}]")}))
                .collect(),
        );
        let plan = read_all(block);
        assert_eq!(plan.builtins.len(), 16);
        assert!(plan.issues.is_empty());
        assert_eq!(plan.builtins[0].1.aliases, ["otro0"]);
    }

    #[test]
    fn un_complemento_sin_equivalente_se_deja_fuera_con_su_motivo() {
        let plan = read_all(json!([
            {"trigger": "!systts", "response": "[PLUGIN_CHAT_SYSTTS]"},
            {"trigger": "!explosion", "response": "[PLUGIN_WIDGET_EXPLOSION]"},
            {"trigger": "!commands", "response": "[PLUGIN_CHAT_COMMANDS]"}
        ]));
        assert!(plan.builtins.is_empty());
        assert_eq!(plan.issues.len(), 3);
        assert!(plan.issues.iter().all(|issue| {
            issue.kind == ImportIssueKind::NoEquivalent
                && issue.category == ImportCategory::Builtins
        }));
        assert_eq!(plan.issues[0].item, "!systts");
    }

    #[test]
    fn una_respuesta_que_solo_menciona_plugin_no_es_un_complemento() {
        let plan = read_all(json!([{"trigger": "a", "response": "mira [PLUGIN_MUSIC_SR] hola"}]));
        assert_eq!(plan.commands.len(), 1);
        assert!(plan.builtins.is_empty());
    }

    #[test]
    fn dos_comandos_para_el_mismo_integrado_conservan_el_primero() {
        let plan = read_all(json!([
            {"trigger": "sr", "response": "[PLUGIN_MUSIC_SR]"},
            {"trigger": "pedir", "response": "[PLUGIN_MUSIC_SR]"}
        ]));
        assert_eq!(plan.builtins.len(), 1);
        assert_eq!(plan.issues[0].kind, ImportIssueKind::Repeated);
    }

    #[test]
    fn un_permiso_desconocido_omite_el_comando_en_lugar_de_adivinar() {
        let plan = read_all(json!([
            {"trigger": "a", "response": "r", "permission": "nivel7"},
            {"trigger": "b", "response": "r", "permission": 2},
            {"trigger": "c", "response": "r", "permission": "Mod"},
            {"trigger": "d", "response": "r"}
        ]));
        assert_eq!(plan.commands.len(), 2);
        assert_eq!(plan.commands[0].allowed_roles, [MinimumChatRole::Moderator]);
        assert!(plan.commands[1].allowed_roles.is_empty());
        assert_eq!(plan.issues.len(), 2);
    }

    #[test]
    fn un_comando_solo_de_otras_plataformas_no_tiene_equivalente() {
        let plan = read_all(json!([{
            "trigger": "a", "response": "r", "apply_kick": false, "apply_twitch": false
        }]));
        assert!(plan.commands.is_empty());
        assert_eq!(plan.issues[0].kind, ImportIssueKind::NoEquivalent);
    }

    #[test]
    fn lo_invalido_se_explica_con_las_reglas_de_syon() {
        let plan = read_all(json!([
            {"trigger": "", "response": "r"},
            {"trigger": "sin_respuesta", "response": "  "},
            {"trigger": "larga", "response": "x".repeat(501)},
            {"trigger": "!!", "response": "r"}
        ]));
        assert!(plan.commands.is_empty());
        assert_eq!(plan.issues.len(), 4);
        assert!(
            plan.issues
                .iter()
                .all(|issue| matches!(issue.kind, ImportIssueKind::Invalid(_)))
        );
    }

    #[test]
    fn la_espera_se_limita_al_maximo_de_syon_y_nunca_es_negativa() {
        let plan = read_all(json!([
            {"trigger": "a", "response": "r", "cooldown": 99999},
            {"trigger": "b", "response": "r", "cooldown": -4},
            {"trigger": "c", "response": "r", "cooldown": "12"}
        ]));
        let cooldowns: Vec<_> = plan.commands.iter().map(|c| c.cooldown_seconds).collect();
        assert_eq!(cooldowns, [MAX_COMMAND_COOLDOWN_SECONDS, 0, 12]);
    }

    #[test]
    fn un_alias_con_espacios_se_descarta_y_se_avisa() {
        let plan = read_all(json!([{
            "trigger": "redes", "aliases": ["mis redes", "social"], "response": "r"
        }]));
        assert_eq!(plan.commands[0].aliases, ["social"]);
        assert_eq!(plan.warnings.len(), 1);
    }
}
