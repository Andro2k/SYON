//! Formato de `webhooks.toml`: una tabla `[[webhook]]` por destino.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use syon_app::{
    WebhookEndpoint, WebhookEventType, WebhookFormat, WebhookPlatform, WebhookSecret, WebhookUrl,
};

/// Versión del formato de `webhooks.toml`.
const SCHEMA_VERSION: u32 = 1;

/// Cabecera que se antepone al archivo al escribirlo.
const HEADER: &str =
    "# SYON: destinos de webhooks. Contiene direcciones y secretos: no lo compartas.\n";

/// Contenido de `webhooks.toml`. Es propio del adaptador y no implementa `Debug` a propósito,
/// porque contiene direcciones y secretos.
#[derive(Serialize, Deserialize, Default)]
struct WebhooksFile {
    #[serde(default)]
    schema_version: u32,
    #[serde(default, rename = "webhook", skip_serializing_if = "Vec::is_empty")]
    webhooks: Vec<Entry>,
}

/// Tabla de un destino.
#[derive(Serialize, Deserialize)]
struct Entry {
    id: String,
    name: String,
    url: String,
    #[serde(default = "default_format")]
    format: String,
    #[serde(default)]
    events: Vec<String>,
    #[serde(default = "default_platforms")]
    platforms: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_format() -> String {
    WebhookFormat::Generic.as_str().to_owned()
}

fn default_platforms() -> Vec<String> {
    [WebhookPlatform::Kick, WebhookPlatform::Twitch]
        .map(|platform| platform.as_str().to_owned())
        .to_vec()
}

fn default_enabled() -> bool {
    true
}

impl Entry {
    fn from_endpoint(endpoint: &WebhookEndpoint) -> Self {
        Self {
            id: endpoint.id.clone(),
            name: endpoint.name.clone(),
            url: endpoint.url.expose().to_owned(),
            format: endpoint.format.as_str().to_owned(),
            events: endpoint
                .events
                .iter()
                .map(|kind| kind.as_str().to_owned())
                .collect(),
            platforms: endpoint
                .platforms
                .iter()
                .map(|platform| platform.as_str().to_owned())
                .collect(),
            secret: endpoint
                .secret
                .as_ref()
                .map(|secret| secret.expose().to_owned()),
            enabled: endpoint.enabled,
        }
    }

    /// Convierte la tabla en un destino. El error no cita la dirección ni el secreto.
    fn into_endpoint(self) -> Result<WebhookEndpoint, String> {
        let format = WebhookFormat::parse(&self.format)
            .ok_or_else(|| format!("formato desconocido «{}»", short(&self.format)))?;
        let events = self
            .events
            .iter()
            .map(|name| {
                WebhookEventType::parse(name)
                    .ok_or_else(|| format!("evento desconocido «{}»", short(name)))
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        let platforms = self
            .platforms
            .iter()
            .map(|name| {
                WebhookPlatform::parse(name)
                    .ok_or_else(|| format!("plataforma desconocida «{}»", short(name)))
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        let url = WebhookUrl::parse(&self.url).map_err(|error| error.to_string())?;
        let secret = self
            .secret
            .map(WebhookSecret::new)
            .transpose()
            .map_err(|error| error.to_string())?;
        Ok(WebhookEndpoint {
            id: self.id,
            name: self.name,
            url,
            format,
            events,
            platforms,
            secret,
            enabled: self.enabled,
        })
    }
}

/// Recorta un valor ajeno antes de citarlo en un error.
fn short(text: &str) -> String {
    text.chars().take(40).collect()
}

/// Lee el texto del archivo y valida cada destino y la lista entera. El error describe qué falló
/// y dónde, pero nunca copia el contenido: el mensaje completo de `toml` incluye un fragmento del
/// texto, que puede ser una dirección o un secreto.
pub(crate) fn parse(text: &str) -> Result<Vec<WebhookEndpoint>, String> {
    let file: WebhooksFile = toml::from_str(text).map_err(|error| match error.span() {
        Some(span) => {
            let line = text[..span.start.min(text.len())].matches('\n').count() + 1;
            format!("{} (línea {line})", error.message())
        }
        None => error.message().to_owned(),
    })?;
    let mut endpoints = Vec::with_capacity(file.webhooks.len());
    for (index, entry) in file.webhooks.into_iter().enumerate() {
        let name: String = entry.name.trim().chars().take(64).collect();
        let endpoint = entry
            .into_endpoint()
            .map_err(|detail| format!("destino {} («{name}»): {detail}", index + 1))?;
        endpoints.push(endpoint);
    }
    syon_app::validate_endpoints(&endpoints).map_err(|error| error.to_string())?;
    Ok(endpoints)
}

/// Convierte los destinos al texto TOML que se escribe en disco.
pub(crate) fn render(endpoints: &[WebhookEndpoint]) -> Result<String, String> {
    let file = WebhooksFile {
        schema_version: SCHEMA_VERSION,
        webhooks: endpoints.iter().map(Entry::from_endpoint).collect(),
    };
    let body = toml::to_string_pretty(&file).map_err(|error| error.to_string())?;
    Ok(format!("{HEADER}{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://discord.com/api/webhooks/1/TOKEN-SECRETO";
    const SECRET: &str = "secreto-hmac-123";

    fn endpoint(id: &str, name: &str) -> WebhookEndpoint {
        WebhookEndpoint {
            id: id.to_owned(),
            name: name.to_owned(),
            url: WebhookUrl::parse("http://192.168.1.5:8123/api/webhook/x").unwrap(),
            format: WebhookFormat::Generic,
            events: BTreeSet::from([WebhookEventType::Chat, WebhookEventType::Reward]),
            platforms: BTreeSet::from([WebhookPlatform::Twitch, WebhookPlatform::App]),
            secret: Some(WebhookSecret::new(SECRET).unwrap()),
            enabled: false,
        }
    }

    fn discord() -> WebhookEndpoint {
        WebhookEndpoint {
            url: WebhookUrl::parse(URL).unwrap(),
            format: WebhookFormat::Discord,
            secret: None,
            enabled: true,
            ..endpoint("d1", "Discord")
        }
    }

    #[test]
    fn ida_y_vuelta_conserva_todos_los_campos_y_el_orden() {
        let endpoints = vec![endpoint("e1", "Casa"), discord()];
        let text = render(&endpoints).unwrap();
        assert_eq!(parse(&text).unwrap(), endpoints);
    }

    #[test]
    fn el_archivo_lleva_la_cabecera_la_version_y_una_tabla_por_destino() {
        let text = render(&[endpoint("e1", "Casa"), discord()]).unwrap();
        assert!(text.starts_with("# SYON: destinos de webhooks."));
        assert!(text.contains("schema_version = 1"));
        assert_eq!(text.matches("[[webhook]]").count(), 2);
        assert!(text.contains("\"chat\"") && text.contains("\"reward\""));
        assert!(text.contains("format = \"discord\""));
    }

    #[test]
    fn una_lista_vacia_solo_lleva_la_version() {
        let text = render(&[]).unwrap();
        assert!(text.contains("schema_version = 1"));
        assert!(!text.contains("[[webhook]]"));
        assert_eq!(parse(&text).unwrap(), Vec::new());
    }

    #[test]
    fn un_archivo_sin_destinos_ni_version_es_una_lista_vacia() {
        assert_eq!(parse("").unwrap(), Vec::new());
    }

    #[test]
    fn los_campos_opcionales_tienen_valor_por_defecto() {
        let text = format!(
            "[[webhook]]\nid = \"a\"\nname = \"Mínimo\"\nurl = \"{URL}\"\nevents = [\"follow\"]\n"
        );
        let loaded = parse(&text).unwrap().remove(0);
        assert_eq!(loaded.format, WebhookFormat::Generic);
        assert_eq!(
            loaded.platforms,
            BTreeSet::from([WebhookPlatform::Kick, WebhookPlatform::Twitch])
        );
        assert!(loaded.enabled);
        assert!(loaded.secret.is_none());
    }

    #[test]
    fn las_claves_desconocidas_se_ignoran() {
        let text = format!(
            "futura = 1\n[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"{URL}\"\nevents = [\"chat\"]\notra = true\n"
        );
        assert_eq!(parse(&text).unwrap().len(), 1);
    }

    #[test]
    fn un_destino_incompleto_o_desconocido_se_rechaza_sin_citar_secretos() {
        let table = |extra: &str| {
            format!(
                "[[webhook]]\nid = \"a\"\nname = \"Casa\"\nurl = \"{URL}\"\nsecret = \"{SECRET}\"\n{extra}"
            )
        };
        let cases = [
            ("events = []\n", "hay que elegir al menos un evento"),
            ("", "hay que elegir al menos un evento"),
            ("events = [\"raid\"]\n", "evento desconocido «raid»"),
            (
                "events = [\"chat\"]\nformat = \"slack\"\n",
                "formato desconocido «slack»",
            ),
            (
                "events = [\"chat\"]\nplatforms = [\"youtube\"]\n",
                "plataforma desconocida «youtube»",
            ),
            (
                "events = [\"chat\"]\nplatforms = []\n",
                "al menos una plataforma",
            ),
            ("events = [\"test\"]\n", "`test` no se puede suscribir"),
        ];
        for (extra, expected) in cases {
            let error = parse(&table(extra)).unwrap_err();
            assert!(error.starts_with("destino 1 («Casa»): "), "{error}");
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("TOKEN-SECRETO"), "{error}");
            assert!(!error.contains(SECRET), "{error}");
        }
    }

    #[test]
    fn una_direccion_invalida_se_rechaza_sin_copiarla() {
        let text = "[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"https://user:clave-secreta@example.com/x\"\nevents = [\"chat\"]\n";
        let error = parse(text).unwrap_err();
        assert!(error.contains("destino 1 («N»)"), "{error}");
        assert!(error.contains("usuario ni contraseña"), "{error}");
        assert!(!error.contains("clave-secreta"), "{error}");
    }

    #[test]
    fn el_valor_ajeno_que_se_cita_va_recortado() {
        let long = "x".repeat(200);
        let text = format!(
            "[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"{URL}\"\nevents = [\"{long}\"]\n"
        );
        let error = parse(&text).unwrap_err();
        assert!(error.len() < 160, "{error}");
    }

    #[test]
    fn un_secreto_vacio_es_un_error() {
        let text = format!(
            "[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"{URL}\"\nformat = \"generic\"\nevents = [\"chat\"]\nsecret = \"\"\n"
        );
        assert!(parse(&text).unwrap_err().contains("secreto"));
    }

    #[test]
    fn los_identificadores_y_nombres_repetidos_se_rechazan() {
        let two = |id2: &str, name2: &str| {
            let table = |id: &str, name: &str| {
                format!(
                    "[[webhook]]\nid = \"{id}\"\nname = \"{name}\"\nurl = \"{URL}\"\nevents = [\"chat\"]\n"
                )
            };
            format!("{}{}", table("a", "Casa"), table(id2, name2))
        };
        assert!(parse(&two("b", "Otro")).is_ok());
        assert!(
            parse(&two("a", "Otro"))
                .unwrap_err()
                .contains("mismo identificador")
        );
        assert!(
            parse(&two("b", "casa"))
                .unwrap_err()
                .contains("mismo nombre")
        );
    }

    #[test]
    fn el_error_de_lectura_indica_la_linea_y_no_copia_el_contenido() {
        let text = format!("[[webhook]]\nid = \"a\"\nname = \"N\"\nurl = \"{URL}\"\nevents = 7\n");
        let error = parse(&text).unwrap_err();
        assert!(error.contains("línea 5"), "{error}");
        assert!(!error.contains("TOKEN-SECRETO"), "{error}");
    }

    #[test]
    fn un_toml_roto_se_rechaza() {
        assert!(parse("[[webhook\nid = ").is_err());
    }
}
