//! Perfiles de cliente de YouTube: los nombres, versiones y cabeceras con que el cliente se
//! presenta. **Son lo que YouTube cambia cada pocas semanas** y no se fijan en el diseño: este es
//! el único sitio donde se actualizan (diseño 011, sección 5). Los valores de abajo son los de
//! referencia con que se escribió el cliente y **no se han contrastado con YouTube real**: eso lo
//! hace el contraste en vivo del parche 6 del plan.

use serde_json::{Value, json};

/// Dirección de la API interna de YouTube. El cliente solo pide a este host (`hosts.rs`).
pub(crate) const API_BASE: &str = "https://www.youtube.com/youtubei/v1";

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
}

enum ExtraValue {
    Text(&'static str),
    Number(u32),
}

impl ClientProfile {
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
        json!({ "client": client })
    }
}

/// Cliente de la web de YouTube, para la búsqueda.
pub(crate) const SEARCH_CLIENT: ClientProfile = ClientProfile {
    name: "WEB",
    version: "2.20250101.00.00",
    header_id: "1",
    user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
    extra: &[],
};

/// Cliente de invitado para pedir el audio: de los que YouTube sirve con URLs directas y sin PO
/// token. Si deja de servirlas, el chat recibe un error claro (D5) y el cambio se hace aquí.
pub(crate) const PLAYER_CLIENT: ClientProfile = ClientProfile {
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
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_contexto_lleva_nombre_version_idioma_y_los_campos_extra() {
        let context = PLAYER_CLIENT.context();
        assert_eq!(context["client"]["clientName"], "ANDROID_VR");
        assert_eq!(context["client"]["clientVersion"], PLAYER_CLIENT.version);
        assert_eq!(context["client"]["hl"], "es");
        assert_eq!(context["client"]["androidSdkVersion"], 32);
        assert_eq!(SEARCH_CLIENT.context()["client"]["clientName"], "WEB");
    }
}
