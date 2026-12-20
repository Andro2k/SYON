//! Bloque `rewards` del respaldo: una asociación recompensa → medio por plataforma (diseño 030).

use crate::fields::{flag, items, number, text};
use serde_json::Value;
use std::{collections::HashSet, path::PathBuf};
use syon_app::{
    ImportCategory, ImportIssue, ImportIssueKind, ImportPlan, RewardDisplay, RewardKey,
    RewardMapping, RewardPosition,
};
use syon_domain::Platform;

/// Traduce las recompensas del respaldo y las deja en `plan`. Lo que no vale va a `plan.issues`.
pub(crate) fn read(block: &Value, plan: &mut ImportPlan) {
    let mut seen = HashSet::new();
    let mut percent_guess = false;
    for item in items(block) {
        let platform_name = text(item, "platform").unwrap_or_default();
        let title = text(item, "name").unwrap_or_default();
        let label = format!("{platform_name}: {title}");
        let issue = |kind| ImportIssue {
            category: ImportCategory::Rewards,
            item: label.clone(),
            kind,
        };
        let Some(platform) = platform(&platform_name) else {
            plan.issues.push(issue(ImportIssueKind::NoEquivalent));
            continue;
        };
        match mapping(item, platform, &title, &mut percent_guess) {
            Ok(mapping) => {
                if seen.insert(mapping.key().clone()) {
                    plan.rewards.push(mapping);
                } else {
                    plan.issues.push(issue(ImportIssueKind::Repeated));
                }
            }
            Err(reason) => plan.issues.push(issue(ImportIssueKind::Invalid(reason))),
        }
    }
    if percent_guess {
        plan.warnings.push(
            "recompensas: había volúmenes o escalas mayores que 1 y se leyeron como porcentaje (50 es 0.5); \
             revísalos en la pantalla de Recompensas"
                .to_owned(),
        );
    }
}

fn platform(name: &str) -> Option<Platform> {
    match name.to_lowercase().as_str() {
        "kick" => Some(Platform::Kick),
        "twitch" => Some(Platform::Twitch),
        _ => None,
    }
}

fn mapping(
    item: &Value,
    platform: Platform,
    title: &str,
    percent_guess: &mut bool,
) -> Result<RewardMapping, String> {
    let key = RewardKey::new(platform, title).map_err(|error| error.to_string())?;
    let media = text(item, "filepath").ok_or("no tiene archivo de medio")?;
    let mut display = RewardDisplay::default();
    if let Some(volume) = number(item, "volume") {
        display.volume =
            unit_or_percent(volume, 100.0, percent_guess).ok_or("volumen fuera de rango")?;
    }
    if let Some(scale) = number(item, "scale") {
        display.scale = scale_value(scale, percent_guess).ok_or("escala fuera de rango")?;
    }
    if flag(item, "is_random_pos", false) {
        display.position = RewardPosition::Random;
    } else if let (Some(x), Some(y)) = (number(item, "pos_x"), number(item, "pos_y")) {
        display.position = RewardPosition::At {
            x: to_pixels(x),
            y: to_pixels(y),
        };
    }
    RewardMapping::new(key, PathBuf::from(media), display).map_err(|error| error.to_string())
}

/// Un valor de 0 a 1 se toma tal cual; uno mayor y hasta `percent_max` se toma como porcentaje.
fn unit_or_percent(value: f64, percent_max: f64, percent_guess: &mut bool) -> Option<f32> {
    if (0.0..=1.0).contains(&value) {
        Some(value as f32)
    } else if value > 1.0 && value <= percent_max {
        *percent_guess = true;
        Some((value / 100.0) as f32)
    } else {
        None
    }
}

/// Una escala positiva hasta 10 es un factor; más de 10 se toma como porcentaje (100 es 1.0).
fn scale_value(value: f64, percent_guess: &mut bool) -> Option<f32> {
    if value <= 0.0 {
        None
    } else if value <= 10.0 {
        Some(value as f32)
    } else {
        *percent_guess = true;
        Some((value / 100.0) as f32)
    }
}

fn to_pixels(value: f64) -> i32 {
    value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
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
    fn una_recompensa_completa_conserva_medio_volumen_escala_y_posicion() {
        let plan = read_all(json!([{
            "platform": "kick", "name": " Hidratarse ", "filepath": "C:/Users/x/agua.png",
            "volume": 0.5, "scale": 1.5, "pos_x": 100.4, "pos_y": 20, "is_random_pos": false,
            "thumbnail_bytes": "AAAA", "cost": 100
        }]));

        let mapping = &plan.rewards[0];
        assert_eq!(mapping.key().title(), "Hidratarse");
        assert_eq!(mapping.key().platform(), Platform::Kick);
        assert_eq!(mapping.media(), PathBuf::from("C:/Users/x/agua.png"));
        let display = mapping.display();
        assert_eq!((display.volume, display.scale), (0.5, 1.5));
        assert_eq!(display.position, RewardPosition::At { x: 100, y: 20 });
        assert!(plan.issues.is_empty() && plan.warnings.is_empty());
    }

    #[test]
    fn la_posicion_aleatoria_gana_a_las_coordenadas() {
        let plan = read_all(json!([{
            "platform": "Twitch", "name": "Susto", "filepath": "grito.mp3",
            "pos_x": 5, "pos_y": 5, "is_random_pos": 1
        }]));
        assert_eq!(plan.rewards[0].display().position, RewardPosition::Random);
        assert_eq!(plan.rewards[0].key().platform(), Platform::Twitch);
    }

    #[test]
    fn lo_que_falta_toma_el_valor_por_defecto() {
        let plan = read_all(json!([{"platform": "kick", "name": "A", "filepath": "a.gif"}]));
        assert_eq!(plan.rewards[0].display(), RewardDisplay::default());
    }

    #[test]
    fn un_volumen_o_escala_en_porcentaje_se_convierte_y_se_avisa() {
        let plan = read_all(json!([{
            "platform": "kick", "name": "A", "filepath": "a.mp4", "volume": 50, "scale": 150
        }]));
        let display = plan.rewards[0].display();
        assert_eq!((display.volume, display.scale), (0.5, 1.5));
        assert_eq!(plan.warnings.len(), 1);
    }

    #[test]
    fn una_plataforma_sin_equivalente_no_entra() {
        let plan = read_all(json!([
            {"platform": "youtube", "name": "A", "filepath": "a.png"},
            {"platform": "kick", "name": "B", "filepath": "b.png"}
        ]));
        assert_eq!(plan.rewards.len(), 1);
        assert_eq!(plan.issues.len(), 1);
        assert_eq!(plan.issues[0].kind, ImportIssueKind::NoEquivalent);
        assert_eq!(plan.issues[0].category, ImportCategory::Rewards);
    }

    #[test]
    fn los_datos_que_no_valen_se_explican() {
        let plan = read_all(json!([
            {"platform": "kick", "name": "", "filepath": "a.png"},
            {"platform": "kick", "name": "Sin medio"},
            {"platform": "kick", "name": "Medio raro", "filepath": "a.xyz"},
            {"platform": "kick", "name": "Volumen", "filepath": "a.png", "volume": 400},
            {"platform": "kick", "name": "Escala", "filepath": "a.png", "scale": -1}
        ]));
        assert!(plan.rewards.is_empty());
        assert_eq!(plan.issues.len(), 5);
        assert!(
            plan.issues
                .iter()
                .all(|issue| matches!(issue.kind, ImportIssueKind::Invalid(_)))
        );
    }

    #[test]
    fn la_misma_recompensa_dos_veces_conserva_la_primera() {
        let plan = read_all(json!([
            {"platform": "kick", "name": "Agua", "filepath": "uno.png"},
            {"platform": "kick", "name": "agua", "filepath": "dos.png"}
        ]));
        assert_eq!(plan.rewards.len(), 1);
        assert_eq!(plan.rewards[0].media(), PathBuf::from("uno.png"));
        assert_eq!(plan.issues[0].kind, ImportIssueKind::Repeated);
    }
}
