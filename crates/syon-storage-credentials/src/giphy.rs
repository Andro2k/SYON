//! Lee `giphy.toml`: la clave de la API de GIPHY y las opciones de `!gif`. Lleva un secreto, así que va junto a
//! `credentials.toml` y no en `settings.toml`.

use serde::Deserialize;
use std::{fs, io, path::Path};
use syon_app::{GifConfig, GifRating, MinimumChatRole};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    api_key: String,
    rating: Option<String>,
    minimum_role: Option<String>,
}

/// Configuración de `!gif`; `None` si no hay archivo o la clave está vacía. El error nunca reproduce el contenido
/// del archivo, porque podría mostrar la clave.
pub fn load_giphy_config(path: &Path) -> Result<Option<GifConfig>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("no se pudo leer giphy.toml: {}", error.kind())),
    };
    parse(&text)
}

fn parse(text: &str) -> Result<Option<GifConfig>, String> {
    let file: File = toml::from_str(text).map_err(|_| "giphy.toml no tiene un formato válido")?;
    let api_key = file.api_key.trim().to_owned();
    if api_key.is_empty() {
        return Ok(None);
    }
    let rating = match file.rating.as_deref() {
        None | Some("g") => GifRating::G,
        Some("pg") => GifRating::Pg,
        Some("pg-13") => GifRating::Pg13,
        Some(_) => return Err("giphy.toml: rating debe ser g, pg o pg-13".to_owned()),
    };
    let minimum_role = match file.minimum_role.as_deref() {
        None | Some("everyone") => MinimumChatRole::Everyone,
        Some("subscriber") => MinimumChatRole::Subscriber,
        Some("vip") => MinimumChatRole::Vip,
        Some("moderator") => MinimumChatRole::Moderator,
        Some("broadcaster") => MinimumChatRole::Broadcaster,
        Some(_) => return Err("giphy.toml: minimum_role no reconocido".to_owned()),
    };
    Ok(Some(GifConfig {
        api_key,
        rating,
        minimum_role,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_clave_basta_y_el_resto_toma_los_valores_seguros() {
        let config = parse("api_key = \"abc\"").unwrap().unwrap();
        assert_eq!(config.rating, GifRating::G);
        assert_eq!(config.minimum_role, MinimumChatRole::Everyone);
    }

    #[test]
    fn sin_clave_queda_desactivado_y_un_rating_adulto_se_rechaza() {
        assert_eq!(parse("api_key = \" \""), Ok(None));
        assert!(parse("api_key = \"abc\"\nrating = \"r\"").is_err());
    }
}
