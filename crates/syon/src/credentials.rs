//! Credenciales de la aplicación (ADR-0018). Es el único sitio que toca el entorno: el engine y
//! los adaptadores las reciben por constructor.

use std::env;
use syon_app::{GifConfig, GifRating, MinimumChatRole};
use syon_domain::Platform;
use syon_engine::{AppCredentials, PlatformCredentials};

/// Un valor vacío o en blanco cuenta como ausente.
fn present(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

/// Nombres de las variables de entorno de una plataforma: `(client_id, client_secret)`.
pub fn variable_names(platform: Platform) -> (&'static str, &'static str) {
    match platform {
        Platform::Kick => ("SYON_KICK_CLIENT_ID", "SYON_KICK_CLIENT_SECRET"),
        Platform::Twitch => ("SYON_TWITCH_CLIENT_ID", "SYON_TWITCH_CLIENT_SECRET"),
        // YouTube se lee sin cuenta (ADR-0060): no tiene credenciales de aplicación.
        Platform::YouTube => ("", ""),
    }
}

/// Valores incrustados al compilar con `option_env!`, `(client_id, client_secret)`.
fn embedded(platform: Platform) -> (Option<&'static str>, Option<&'static str>) {
    match platform {
        Platform::Kick => (
            option_env!("SYON_KICK_CLIENT_ID"),
            option_env!("SYON_KICK_CLIENT_SECRET"),
        ),
        Platform::Twitch => (
            option_env!("SYON_TWITCH_CLIENT_ID"),
            option_env!("SYON_TWITCH_CLIENT_SECRET"),
        ),
        Platform::YouTube => (None, None),
    }
}

/// Por qué no hay credenciales utilizables. Los mensajes nombran las variables, nunca su valor.
#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    /// No hay credenciales ni en el entorno ni incrustadas.
    Absent {
        /// Variable del `client_id`.
        id_variable: &'static str,
        /// Variable del `client_secret`.
        secret_variable: &'static str,
    },
    /// Solo una de las dos variables de entorno tiene valor.
    HalfSet {
        /// La variable que falta.
        missing: &'static str,
    },
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Absent {
                id_variable,
                secret_variable,
            } => write!(
                f,
                "esta compilación no incluye credenciales; defínelas en el entorno con \
                 {id_variable} y {secret_variable}"
            ),
            Self::HalfSet { missing } => write!(
                f,
                "solo una de las dos variables de la aplicación está definida; falta {missing}"
            ),
        }
    }
}

/// Elige las credenciales: el entorno en ejecución gana a lo incrustado. Se decide por pareja y no
/// por variable, para no mezclar el `client_id` de una aplicación con el secreto de otra. Una
/// pareja de entorno a medias es un error en lugar de caer en silencio a lo incrustado.
pub fn resolve(
    platform: Platform,
    runtime: (Option<&str>, Option<&str>),
    embedded: (Option<&str>, Option<&str>),
) -> Result<AppCredentials, Missing> {
    let (id_variable, secret_variable) = variable_names(platform);
    let pair = |(id, secret): (Option<&str>, Option<&str>)| {
        Some(AppCredentials {
            client_id: present(id)?.to_owned(),
            client_secret: present(secret)?.to_owned(),
        })
    };
    match (present(runtime.0), present(runtime.1)) {
        (Some(_), None) => {
            return Err(Missing::HalfSet {
                missing: secret_variable,
            });
        }
        (None, Some(_)) => {
            return Err(Missing::HalfSet {
                missing: id_variable,
            });
        }
        (Some(_), Some(_)) => return Ok(pair(runtime).expect("ambos presentes")),
        (None, None) => {}
    }
    pair(embedded).ok_or(Missing::Absent {
        id_variable,
        secret_variable,
    })
}

/// Credenciales de `platform` según el entorno actual y lo incrustado al compilar.
pub fn for_platform(platform: Platform) -> Result<AppCredentials, Missing> {
    let (id_variable, secret_variable) = variable_names(platform);
    let id = env::var(id_variable).ok();
    let secret = env::var(secret_variable).ok();
    resolve(
        platform,
        (id.as_deref(), secret.as_deref()),
        embedded(platform),
    )
}

/// Las credenciales de todas las plataformas que se pueden resolver; el resto queda en `None`, y el
/// engine lo informa al intentar arrancarla.
pub fn all() -> PlatformCredentials {
    PlatformCredentials {
        kick: for_platform(Platform::Kick).ok(),
        twitch: for_platform(Platform::Twitch).ok(),
    }
}

/// Clave con la que el servidor de reportes reconoce a SYON ([ADR-0057](../../../docs/adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md)).
/// La variable de entorno en ejecución pasa por delante de la incrustada al compilar; un valor vacío cuenta como ausente.
pub fn report_key() -> Option<String> {
    let runtime = env::var("SYON_REPORT_KEY").ok();
    resolve_report_key(runtime.as_deref(), option_env!("SYON_REPORT_KEY"))
}

fn resolve_report_key(runtime: Option<&str>, embedded: Option<&str>) -> Option<String> {
    present(runtime).or(present(embedded)).map(str::to_owned)
}

/// Configuración de `!gif` a partir de los valores de `SYON_GIPHY_API_KEY`, `SYON_GIPHY_RATING` y
/// `SYON_GIPHY_MIN_ROLE`. Sin clave queda desactivado; un valor no reconocido es un error, para no relajar en
/// silencio un filtro de contenido o de permisos.
fn parse_gif(
    api_key: Option<&str>,
    rating: Option<&str>,
    minimum_role: Option<&str>,
) -> Result<Option<GifConfig>, &'static str> {
    let Some(api_key) = present(api_key) else {
        return Ok(None);
    };
    let rating = match present(rating) {
        None | Some("g") => GifRating::G,
        Some("pg") => GifRating::Pg,
        Some("pg-13") => GifRating::Pg13,
        Some(_) => return Err("SYON_GIPHY_RATING debe ser g, pg o pg-13"),
    };
    let minimum_role = match present(minimum_role) {
        None | Some("everyone") => MinimumChatRole::Everyone,
        Some("subscriber") => MinimumChatRole::Subscriber,
        Some("vip") => MinimumChatRole::Vip,
        Some("moderator") => MinimumChatRole::Moderator,
        Some("broadcaster") => MinimumChatRole::Broadcaster,
        Some(_) => {
            return Err(
                "SYON_GIPHY_MIN_ROLE debe ser everyone, subscriber, vip, moderator o broadcaster",
            );
        }
    };
    Ok(Some(GifConfig {
        api_key: api_key.to_owned(),
        rating,
        minimum_role,
    }))
}

/// Configuración de `!gif` según el entorno actual y la clave incrustada al compilar.
pub fn gif() -> Result<Option<GifConfig>, &'static str> {
    let key = env::var("SYON_GIPHY_API_KEY").ok();
    let rating = env::var("SYON_GIPHY_RATING").ok();
    let role = env::var("SYON_GIPHY_MIN_ROLE").ok();
    parse_gif(
        present(key.as_deref()).or(option_env!("SYON_GIPHY_API_KEY")),
        rating.as_deref(),
        role.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const KICK: Platform = Platform::Kick;

    #[test]
    fn la_clave_de_reportes_del_entorno_gana_a_la_incrustada() {
        assert_eq!(
            resolve_report_key(Some(" env "), Some("emb")),
            Some("env".to_owned())
        );
        assert_eq!(
            resolve_report_key(None, Some("emb")),
            Some("emb".to_owned())
        );
    }

    #[test]
    fn una_clave_de_reportes_en_blanco_cuenta_como_ausente() {
        assert_eq!(resolve_report_key(Some("  "), None), None);
        assert_eq!(
            resolve_report_key(Some(""), Some("emb")),
            Some("emb".to_owned())
        );
        assert_eq!(resolve_report_key(None, Some(" ")), None);
    }

    #[test]
    fn gif_sin_clave_queda_desactivado_y_un_rating_adulto_se_rechaza() {
        assert_eq!(parse_gif(Some(" "), None, None), Ok(None));
        assert!(parse_gif(Some("abc"), Some("r"), None).is_err());
        let config = parse_gif(Some("abc"), None, None).unwrap().unwrap();
        assert_eq!(config.rating, GifRating::G);
    }

    #[test]
    fn el_entorno_gana_a_lo_incrustado() {
        let credentials = resolve(
            KICK,
            (Some("id-env"), Some("sec-env")),
            (Some("id-emb"), Some("sec-emb")),
        )
        .unwrap();
        assert_eq!(credentials.client_id, "id-env");
        assert_eq!(credentials.client_secret, "sec-env");
    }

    #[test]
    fn sin_entorno_se_usa_lo_incrustado() {
        let credentials = resolve(KICK, (None, None), (Some("id-emb"), Some("sec-emb"))).unwrap();
        assert_eq!(credentials.client_id, "id-emb");
    }

    #[test]
    fn un_valor_en_blanco_cuenta_como_ausente() {
        let credentials = resolve(
            KICK,
            (Some("  "), Some("")),
            (Some(" id-emb "), Some("sec-emb")),
        )
        .unwrap();
        assert_eq!(credentials.client_id, "id-emb");
        assert!(resolve(KICK, (None, None), (Some(" "), Some("x"))).is_err());
    }

    #[test]
    fn una_pareja_de_entorno_a_medias_es_un_error_y_no_cae_a_lo_incrustado() {
        let error = resolve(
            KICK,
            (Some("id-env"), None),
            (Some("id-emb"), Some("sec-emb")),
        )
        .unwrap_err();
        assert_eq!(
            error,
            Missing::HalfSet {
                missing: "SYON_KICK_CLIENT_SECRET"
            }
        );
        let error = resolve(KICK, (None, Some("sec-env")), (None, None)).unwrap_err();
        assert_eq!(
            error,
            Missing::HalfSet {
                missing: "SYON_KICK_CLIENT_ID"
            }
        );
    }

    #[test]
    fn la_ausencia_nombra_las_variables_y_no_sus_valores() {
        let error = resolve(Platform::Twitch, (None, None), (None, None)).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("SYON_TWITCH_CLIENT_ID"), "{text}");
        assert!(text.contains("SYON_TWITCH_CLIENT_SECRET"), "{text}");
        let half = resolve(KICK, (Some("valor-secreto"), None), (None, None)).unwrap_err();
        assert!(!half.to_string().contains("valor-secreto"));
    }
}
