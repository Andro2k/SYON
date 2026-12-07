//! Perfiles de cliente de YouTube: los nombres, versiones y cabeceras con que el cliente se
//! presenta. **Son lo que YouTube cambia cada pocas semanas** y no se fijan en el diseño: este es
//! el único sitio donde se actualizan (diseño 011, sección 5). Los valores de abajo son los de
//! referencia con que se escribió el cliente y **no se han contrastado con YouTube real**: eso lo
//! hace el contraste en vivo del parche 6 del plan.

use serde_json::{Value, json};

/// Dirección de la API interna de YouTube. El cliente solo pide a este host (`hosts.rs`).
pub(crate) const API_BASE: &str = "https://www.youtube.com/youtubei/v1";

/// Dirección del sitio de YouTube, de donde se baja el script del reproductor (D10). Es un host de
/// la lista de `hosts.rs`.
pub(crate) const SITE_BASE: &str = "https://www.youtube.com";

/// Página que nombra el reproductor vigente: de su ruta (`…/s/player/<id>/…`) sale el identificador.
pub(crate) const PLAYER_ID_PAGE: &str = "/iframe_api";

/// Ruta del script del reproductor para un identificador de ocho caracteres hexadecimales, que
/// `player_id_from` ya validó. Cambia cuando YouTube reorganiza sus rutas: se actualiza aquí.
pub(crate) fn player_script_path(player_id: &str) -> String {
    format!("/s/player/{player_id}/player_ias.vflset/en_US/base.js")
}

/// Parte fija de la miniatura de una pista: `{THUMBNAIL_BASE}/{id}/hqdefault.jpg`. Es una
/// dirección conocida, no sale de la respuesta, y es el host que el servidor de overlays admite
/// para las imágenes (ADR-0026).
pub(crate) const THUMBNAIL_BASE: &str = "https://i.ytimg.com/vi";

/// Filtro «solo vídeos» de la búsqueda de YouTube.
pub(crate) const SEARCH_VIDEOS_ONLY: &str = "EgIQAQ==";

/// Cómo se presenta el cliente en una petición.
pub(crate) struct ClientProfile {
    /// `clientName` del contexto.
    pub(crate) name: &'static str,
    /// `clientVersion` del contexto.
    pub(crate) version: &'static str,
    /// Número del cliente para la cabecera `X-YouTube-Client-Name`.
    pub(crate) header_id: &'static str,
    /// `User-Agent` de la petición.
    pub(crate) user_agent: &'static str,
    /// Campos extra del contexto del cliente (dispositivo y sistema, si los pide).
    extra: &'static [(&'static str, ExtraValue)],
    /// Página que embebe el reproductor, para los clientes embebidos (`thirdParty.embedUrl`).
    embed_url: Option<&'static str>,
}

enum ExtraValue {
    Text(&'static str),
    Number(u32),
}

impl ClientProfile {
    /// Verdadero para los clientes embebidos, que devuelven la firma cifrada y piden el
    /// `signatureTimestamp` del script del reproductor (D10).
    pub(crate) const fn is_embedded(&self) -> bool {
        self.embed_url.is_some()
    }

    /// El objeto `context` de la petición, con idioma español y región de EE. UU.
    pub(crate) fn context(&self) -> Value {
        let mut client = json!({
            "clientName": self.name,
            "clientVersion": self.version,
            "hl": "es",
            "gl": "US",
        });
        if let Some(object) = client.as_object_mut() {
            for (key, value) in self.extra {
                let value = match value {
                    ExtraValue::Text(text) => json!(text),
                    ExtraValue::Number(number) => json!(number),
                };
                object.insert((*key).to_owned(), value);
            }
        }
        let mut context = json!({ "client": client });
        if let Some(embed_url) = self.embed_url {
            context["thirdParty"] = json!({ "embedUrl": embed_url });
        }
        context
    }
}

/// Cliente de la web de YouTube, para la búsqueda.
pub(crate) const SEARCH_CLIENT: ClientProfile = ClientProfile {
    name: "WEB",
    version: "2.20250101.00.00",
    header_id: "1",
    user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
    extra: &[],
    embed_url: None,
};

/// Cliente de invitado de realidad virtual: de los que YouTube servía con direcciones directas y sin
/// PO token. Es el primero que se prueba.
pub(crate) const ANDROID_VR: ClientProfile = ClientProfile {
    name: "ANDROID_VR",
    version: "1.65.10",
    header_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
    extra: &[
        ("deviceMake", ExtraValue::Text("Oculus")),
        ("deviceModel", ExtraValue::Text("Quest 3")),
        ("osName", ExtraValue::Text("Android")),
        ("osVersion", ExtraValue::Text("12L")),
        ("androidSdkVersion", ExtraValue::Number(32)),
    ],
    embed_url: None,
};

/// Cliente de la aplicación de iOS. Se deja el último: sus direcciones suelen exigir un PO token.
pub(crate) const IOS: ClientProfile = ClientProfile {
    name: "IOS",
    version: "20.10.4",
    header_id: "5",
    user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
    extra: &[
        ("deviceMake", ExtraValue::Text("Apple")),
        ("deviceModel", ExtraValue::Text("iPhone16,2")),
        ("osName", ExtraValue::Text("iPhone")),
        ("osVersion", ExtraValue::Text("18.3.2.22D82")),
    ],
    embed_url: None,
};

/// Cliente de la aplicación de televisión.
pub(crate) const TV: ClientProfile = ClientProfile {
    name: "TVHTML5",
    version: "7.20250101.00.00",
    header_id: "7",
    user_agent: "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/Version",
    extra: &[],
    embed_url: None,
};

/// Cliente de televisión embebido en una página de terceros.
pub(crate) const TV_EMBEDDED: ClientProfile = ClientProfile {
    name: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
    version: "2.0",
    header_id: "85",
    user_agent: "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/Version",
    extra: &[],
    embed_url: Some("https://www.youtube.com/"),
};

/// Los clientes con que se pide el audio, en orden: si uno responde que no se puede reproducir (la
/// respuesta cambia de un cliente a otro) se prueba el siguiente. Qué cliente sirve direcciones
/// directas lo cambia YouTube sin aviso, así que esta lista es lo primero que se retoca.
pub(crate) const PLAYER_CLIENTS: [&ClientProfile; 4] = [&ANDROID_VR, &TV, &TV_EMBEDDED, &IOS];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_contexto_lleva_nombre_version_idioma_y_los_campos_extra() {
        let context = ANDROID_VR.context();
        assert_eq!(context["client"]["clientName"], "ANDROID_VR");
        assert_eq!(context["client"]["clientVersion"], ANDROID_VR.version);
        assert_eq!(context["client"]["hl"], "es");
        assert_eq!(context["client"]["androidSdkVersion"], 32);
        assert_eq!(SEARCH_CLIENT.context()["client"]["clientName"], "WEB");
        assert!(ANDROID_VR.context().get("thirdParty").is_none());
        assert!(TV_EMBEDDED.is_embedded());
        assert!(!ANDROID_VR.is_embedded() && !TV.is_embedded() && !IOS.is_embedded());
        assert_eq!(
            TV_EMBEDDED.context()["thirdParty"]["embedUrl"],
            "https://www.youtube.com/"
        );
    }

    #[test]
    fn los_clientes_de_audio_se_prueban_en_orden_y_se_distinguen() {
        let names: Vec<&str> = PLAYER_CLIENTS.iter().map(|client| client.name).collect();
        assert_eq!(
            names,
            [
                "ANDROID_VR",
                "TVHTML5",
                "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
                "IOS"
            ]
        );
        let mut ids: Vec<&str> = PLAYER_CLIENTS
            .iter()
            .map(|client| client.header_id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4, "cada cliente tiene su propio número");
        for client in PLAYER_CLIENTS {
            assert!(!client.version.is_empty() && !client.user_agent.is_empty());
            assert_eq!(client.context()["client"]["clientName"], client.name);
        }
    }
}
