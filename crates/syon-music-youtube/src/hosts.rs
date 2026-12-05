//! Lista fija de hosts con los que el cliente habla (diseño 011, sección 10). Es lo que impide que
//! una respuesta rara de YouTube mande al equipo a otra parte: se aplica a cada petición, a cada
//! redirección y a cada dirección de audio que llega en una respuesta.

use reqwest::Url;

/// Dominios de YouTube y de su servidor de medios. Un host entra si es el dominio o un subdominio
/// suyo (`rr1---sn-abc.googlevideo.com`); `youtube.com.otro.com` no entra.
const ALLOWED_DOMAINS: &[&str] = &["youtube.com", "googlevideo.com"];

/// Quién puede recibir una petición del cliente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HostPolicy {
    /// Solo en las pruebas: permite `http://127.0.0.1:<puerto>` en ese puerto, que es el servidor
    /// falso. En producción es siempre `None`.
    test_loopback_port: Option<u16>,
}

impl HostPolicy {
    /// La política de producción: solo `https` y solo los dominios de la lista.
    pub(crate) const fn youtube() -> Self {
        Self {
            test_loopback_port: None,
        }
    }

    /// Política de pruebas: la de producción más el servidor falso en ese puerto.
    #[cfg(test)]
    pub(crate) const fn with_test_server(port: u16) -> Self {
        Self {
            test_loopback_port: Some(port),
        }
    }

    /// Verdadero si se puede pedir esa dirección: sin usuario ni contraseña, sin puerto distinto
    /// del `443` y con un host de la lista.
    pub(crate) fn allows(&self, url: &Url) -> bool {
        if !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        if let Some(port) = self.test_loopback_port
            && url.scheme() == "http"
            && url.host_str() == Some("127.0.0.1")
            && url.port() == Some(port)
        {
            return true;
        }
        if url.scheme() != "https" || url.port().is_some_and(|port| port != 443) {
            return false;
        }
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.to_ascii_lowercase();
        ALLOWED_DOMAINS.iter().any(|domain| {
            host == *domain
                || host
                    .strip_suffix(domain)
                    .is_some_and(|rest| rest.ends_with('.') && rest.len() > 1)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(text: &str) -> bool {
        HostPolicy::youtube().allows(&Url::parse(text).unwrap())
    }

    #[test]
    fn acepta_youtube_y_su_servidor_de_medios() {
        assert!(allowed("https://www.youtube.com/youtubei/v1/player"));
        assert!(allowed("https://youtube.com/x"));
        assert!(allowed("https://music.youtube.com/x"));
        assert!(allowed(
            "https://rr1---sn-abc123.googlevideo.com/videoplayback?a=b"
        ));
        assert!(allowed("https://WWW.YouTube.com:443/x"));
    }

    #[test]
    fn rechaza_otros_hosts_aunque_los_nombres_parezcan_de_youtube() {
        assert!(!allowed("https://youtube.com.otro.com/x"));
        assert!(!allowed("https://otro.com/youtube.com"));
        assert!(!allowed("https://notyoutube.com/x"));
        assert!(!allowed("https://googlevideo.com.evil.net/x"));
        assert!(!allowed("https://evilgooglevideo.com/x"));
        assert!(!allowed("https://example.com/x"));
    }

    #[test]
    fn rechaza_usuario_puerto_esquema_y_direcciones_ip() {
        assert!(!allowed("https://youtube.com@otro.com/x"));
        assert!(!allowed("https://usuario:clave@www.youtube.com/x"));
        assert!(!allowed("https://www.youtube.com:8443/x"));
        assert!(!allowed("http://www.youtube.com/x"));
        assert!(!allowed("https://127.0.0.1/x"));
        assert!(!allowed("https://[::1]/x"));
        assert!(!allowed("ftp://www.youtube.com/x"));
    }

    #[test]
    fn el_servidor_de_pruebas_solo_se_admite_en_su_puerto() {
        let policy = HostPolicy::with_test_server(4000);
        assert!(policy.allows(&Url::parse("http://127.0.0.1:4000/x").unwrap()));
        assert!(!policy.allows(&Url::parse("http://127.0.0.1:4001/x").unwrap()));
        assert!(!policy.allows(&Url::parse("http://localhost:4000/x").unwrap()));
        assert!(!HostPolicy::youtube().allows(&Url::parse("http://127.0.0.1:4000/x").unwrap()));
    }
}
