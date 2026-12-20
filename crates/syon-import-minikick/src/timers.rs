//! Bloque `timers` del respaldo: los mensajes periódicos (diseño 030, D8 del diseño 031).
//!
//! Se traen el nombre, los mensajes, `interval_online`, `chat_lines`, las plataformas y si está activo. SYON no sabe si
//! el canal está en directo ni su categoría, así que `interval_offline`, `categories` y `keywords` no se importan: un
//! temporizador que tenía categorías o palabras clave entra igual y el plan avisa de que ya no tendrá ese filtro.

use crate::fields::{flag, items, number, raw_list, text};
use serde_json::Value;
use std::collections::HashSet;
use syon_app::{
    ChatTimer, ImportCategory, ImportIssue, ImportIssueKind, ImportPlan, MAX_TIMER_MESSAGES,
};
use syon_domain::Platform;

/// Traduce los temporizadores del respaldo y los deja en `plan`. Lo que no vale va a `plan.issues`.
pub(crate) fn read(block: &Value, plan: &mut ImportPlan) {
    let mut seen = HashSet::new();
    for item in items(block) {
        let name = text(item, "name").unwrap_or_default();
        let issue = |kind| ImportIssue {
            category: ImportCategory::Timers,
            item: name.clone(),
            kind,
        };
        match timer(item, &name, &mut plan.warnings) {
            Ok(timer) if seen.insert(name.to_lowercase()) => plan.timers.push(timer),
            Ok(_) => plan.issues.push(issue(ImportIssueKind::Repeated)),
            Err(kind) => plan.issues.push(issue(kind)),
        }
    }
}

fn timer(
    item: &Value,
    name: &str,
    warnings: &mut Vec<String>,
) -> Result<ChatTimer, ImportIssueKind> {
    let platforms = match (
        flag(item, "apply_kick", true),
        flag(item, "apply_twitch", true),
    ) {
        (true, true) => vec![Platform::Kick, Platform::Twitch],
        (true, false) => vec![Platform::Kick],
        (false, true) => vec![Platform::Twitch],
        (false, false) => return Err(ImportIssueKind::NoEquivalent),
    };
    let interval = number(item, "interval_online").ok_or_else(|| {
        ImportIssueKind::Invalid(
            "no tiene intervalo con el canal en directo, y SYON solo envía cada cierto tiempo"
                .to_owned(),
        )
    })?;
    let mut messages = raw_list(item, "messages");
    if messages.len() > MAX_TIMER_MESSAGES {
        warnings.push(format!(
            "temporizador «{name}»: tenía {} mensajes y SYON admite {MAX_TIMER_MESSAGES}; se importan los primeros",
            messages.len()
        ));
        messages.truncate(MAX_TIMER_MESSAGES);
    }
    let filters: Vec<String> = ["categories", "keywords"]
        .into_iter()
        .flat_map(|key| raw_list(item, key))
        .collect();
    if !filters.is_empty() {
        warnings.push(format!(
            "temporizador «{name}»: solo actuaba con {}; SYON no conoce la categoría del directo, así que enviará su \
             mensaje con cualquier juego",
            filters.join(", ")
        ));
    }
    let timer = ChatTimer {
        name: name.to_owned(),
        messages,
        interval_minutes: to_u32(interval),
        min_lines: to_u32(number(item, "chat_lines").unwrap_or(0.0)),
        platforms,
        enabled: flag(item, "is_active", true),
    };
    timer
        .validate()
        .map_err(|error| ImportIssueKind::Invalid(error.to_string()))?;
    Ok(timer)
}

fn to_u32(value: f64) -> u32 {
    value.round().clamp(0.0, f64::from(u32::MAX)) as u32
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
    fn un_temporizador_conserva_mensajes_intervalo_lineas_y_plataformas() {
        let plan = read_all(json!([{
            "id": 21, "name": "Redes", "messages": ["Sígueme", "Y en Kick"], "is_active": false,
            "interval_online": 20, "interval_offline": null, "chat_lines": 5,
            "keywords": [], "categories": [], "apply_kick": true, "apply_twitch": false,
            "apply_youtube": true
        }]));

        let timer = &plan.timers[0];
        assert_eq!(timer.name, "Redes");
        assert_eq!(timer.messages, ["Sígueme", "Y en Kick"]);
        assert_eq!((timer.interval_minutes, timer.min_lines), (20, 5));
        assert_eq!(timer.platforms, [Platform::Kick]);
        assert!(!timer.enabled);
        assert!(plan.issues.is_empty() && plan.warnings.is_empty());
    }

    #[test]
    fn las_categorias_y_palabras_clave_se_pierden_con_aviso() {
        let plan = read_all(json!([{
            "name": "Valorant", "messages": ["Mi tag"], "interval_online": 15,
            "categories": ["VALORANT", "Minecraft"], "keywords": ["rank"]
        }]));

        assert_eq!(plan.timers.len(), 1);
        assert_eq!(plan.warnings.len(), 1);
        assert!(plan.warnings[0].contains("VALORANT, Minecraft, rank"));
    }

    #[test]
    fn mas_mensajes_de_los_admitidos_se_recortan_con_aviso() {
        let plan = read_all(json!([{
            "name": "Muchos", "interval_online": 10,
            "messages": ["1", "2", "3", "4", "5", "6", "7"]
        }]));
        assert_eq!(plan.timers[0].messages.len(), MAX_TIMER_MESSAGES);
        assert_eq!(plan.warnings.len(), 1);
    }

    #[test]
    fn un_mensaje_suelto_no_se_parte_por_las_comas() {
        let plan =
            read_all(json!([{"name": "A", "interval_online": 10, "messages": "Hola, qué tal"}]));
        assert_eq!(plan.timers[0].messages, ["Hola, qué tal"]);
    }

    #[test]
    fn lo_que_no_vale_se_omite_con_su_motivo() {
        let plan = read_all(json!([
            {"name": "Sin intervalo", "messages": ["x"], "interval_online": null},
            {"name": "Sin mensajes", "interval_online": 10, "messages": []},
            {"name": "Intervalo enorme", "messages": ["x"], "interval_online": 99999},
            {"name": "Otra plataforma", "messages": ["x"], "interval_online": 5,
             "apply_kick": false, "apply_twitch": false},
            {"name": "", "messages": ["x"], "interval_online": 5}
        ]));
        assert!(plan.timers.is_empty());
        assert_eq!(plan.issues.len(), 5);
        assert_eq!(plan.issues[3].kind, ImportIssueKind::NoEquivalent);
        assert!(
            plan.issues
                .iter()
                .all(|issue| issue.category == ImportCategory::Timers)
        );
    }

    #[test]
    fn el_mismo_nombre_dos_veces_conserva_el_primero() {
        let plan = read_all(json!([
            {"name": "Agua", "messages": ["uno"], "interval_online": 10},
            {"name": "agua", "messages": ["dos"], "interval_online": 10}
        ]));
        assert_eq!(plan.timers.len(), 1);
        assert_eq!(plan.timers[0].messages, ["uno"]);
        assert_eq!(plan.issues[0].kind, ImportIssueKind::Repeated);
    }
}
