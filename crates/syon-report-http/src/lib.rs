//! Envío de reportes (diseño 019, [ADR-0057](../../../docs/adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md)):
//! implementa [`ReportSink`] con un `POST` JSON a la función de Netlify de SYON, que reenvía el reporte a Discord. Es el
//! único sitio que conoce la forma de ese servidor. Envía una sola vez: no reintenta ni decide qué hacer con un fallo.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{Client, Error as ReqwestError, redirect::Policy};
use serde_json::{Value, json};
use std::{fmt, time::Duration};
use syon_app::{Report, ReportError, ReportFuture, ReportSink};

/// Dirección de la función de Netlify que recibe los reportes.
pub const OFFICIAL_URL: &str = "https://syonbot.netlify.app/api/report";
/// Plazo para abrir la conexión.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Plazo total de una petición. Es largo porque el reporte puede llevar varios MB de registro y capturas.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Valor de la cabecera `User-Agent`.
pub const USER_AGENT: &str = "SYON-Reportes/1";

/// Cabecera con la clave que la función exige.
const KEY_HEADER: &str = "x-syon-key";

/// Envía reportes con `reqwest`. Implementa [`ReportSink`].
#[derive(Clone)]
pub struct HttpReportSink {
    client: Client,
    url: String,
    key: String,
}

// A mano: un `Debug` derivado dejaría la clave en el log.
impl fmt::Debug for HttpReportSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpReportSink")
            .field("url", &self.url)
            .field("key", &"[oculta]")
            .finish_non_exhaustive()
    }
}

impl HttpReportSink {
    /// Envía a [`OFFICIAL_URL`] con la clave `key`.
    ///
    /// # Errors
    ///
    /// Si no se puede crear el cliente HTTP.
    pub fn official(key: &str) -> Result<Self, ReqwestError> {
        Self::new(OFFICIAL_URL, key)
    }

    /// Envía a `url` con la clave `key`; sirve para probar contra un servidor local.
    ///
    /// # Errors
    ///
    /// Si no se puede crear el cliente HTTP.
    pub fn new(url: &str, key: &str) -> Result<Self, ReqwestError> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            client,
            url: url.to_owned(),
            key: key.to_owned(),
        })
    }

    async fn deliver(&self, report: &Report) -> Result<(), ReportError> {
        let response = self
            .client
            .post(&self.url)
            .header(KEY_HEADER, &self.key)
            .json(&body(report))
            .send()
            .await
            .map_err(|error| ReportError::Unreachable(describe(&error).to_owned()))?;
        match response.status().as_u16() {
            200..=299 => Ok(()),
            status => Err(ReportError::Rejected(status)),
        }
    }
}

impl ReportSink for HttpReportSink {
    fn send<'a>(&'a self, report: &'a Report) -> ReportFuture<'a> {
        Box::pin(self.deliver(report))
    }
}

/// El cuerpo JSON que entiende la función: las capturas van en base64 y lo que falta, como `null`.
fn body(report: &Report) -> Value {
    let images: Vec<Value> = report
        .images
        .iter()
        .map(|image| json!({ "name": image.name, "data": STANDARD.encode(&image.bytes) }))
        .collect();
    json!({
        "kind": report.kind.slug(),
        "description": report.description,
        "contact": report.contact,
        "version": report.version,
        "system": report.system,
        "log": report.log,
        "images": images,
    })
}

/// Descripción corta de un fallo de red. El texto de `reqwest` incluye la dirección, así que nunca se reproduce.
fn describe(error: &ReqwestError) -> &'static str {
    if error.is_timeout() {
        "plazo agotado"
    } else if error.is_connect() {
        "no se pudo conectar"
    } else if error.is_builder() {
        "petición mal formada"
    } else if error.is_request() {
        "error al enviar la petición"
    } else {
        "error de red"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syon_app::{ReportFile, ReportKind};
    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::TcpListener,
        task::JoinHandle,
    };

    const JPEG: [u8; 4] = [0xff, 0xd8, 0xff, 0x01];

    fn report() -> Report {
        Report {
            kind: ReportKind::Bug,
            description: "No suena la voz".to_owned(),
            contact: Some("@ana".to_owned()),
            version: "0.10.1".to_owned(),
            system: "linux x86_64".to_owned(),
            log: Some("T1 INFO  [syon::arranque] inicio".to_owned()),
            images: vec![ReportFile {
                name: "captura-1.jpg".to_owned(),
                bytes: JPEG.to_vec(),
            }],
        }
    }

    /// Servidor local que atiende una sola petición y contesta `status`. Devuelve su dirección y, al terminar, la
    /// cabecera (en minúsculas) y el cuerpo que recibió.
    async fn serve_once(status: u16) -> (String, JoinHandle<(String, Vec<u8>)>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api/report", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut received = Vec::new();
            let mut chunk = [0_u8; 8192];
            let (head_end, length) = loop {
                let read = stream.read(&mut chunk).await.unwrap();
                assert!(read > 0, "la conexión se cerró antes de acabar la cabecera");
                received.extend_from_slice(&chunk[..read]);
                if let Some(end) = received.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&received[..end]).to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .map_or(0, |value| value.trim().parse::<usize>().unwrap());
                    break (end + 4, length);
                }
            };
            while received.len() < head_end + length {
                let read = stream.read(&mut chunk).await.unwrap();
                assert!(read > 0, "la conexión se cerró antes de acabar el cuerpo");
                received.extend_from_slice(&chunk[..read]);
            }
            let reply =
                format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            stream.write_all(reply.as_bytes()).await.unwrap();
            let head = String::from_utf8_lossy(&received[..head_end]).to_lowercase();
            (head, received[head_end..head_end + length].to_vec())
        });
        (url, task)
    }

    #[tokio::test]
    async fn envia_la_clave_y_el_reporte_como_json() {
        let (url, server) = serve_once(204).await;
        let sink = HttpReportSink::new(&url, "clave-de-prueba").unwrap();
        assert_eq!(sink.send(&report()).await, Ok(()));
        let (head, body) = server.await.unwrap();
        assert!(head.starts_with("post /api/report "), "{head}");
        assert!(head.contains("x-syon-key: clave-de-prueba"), "{head}");
        assert!(head.contains("content-type: application/json"), "{head}");
        let json: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["kind"], "error");
        assert_eq!(json["description"], "No suena la voz");
        assert_eq!(json["contact"], "@ana");
        assert_eq!(json["version"], "0.10.1");
        assert_eq!(json["system"], "linux x86_64");
        assert_eq!(json["log"], "T1 INFO  [syon::arranque] inicio");
        assert_eq!(json["images"][0]["name"], "captura-1.jpg");
        assert_eq!(json["images"][0]["data"], STANDARD.encode(JPEG));
    }

    #[tokio::test]
    async fn lo_que_falta_viaja_como_null_y_sin_capturas() {
        let (url, server) = serve_once(204).await;
        let sink = HttpReportSink::new(&url, "k").unwrap();
        let report = Report {
            contact: None,
            log: None,
            images: Vec::new(),
            ..report()
        };
        assert_eq!(sink.send(&report).await, Ok(()));
        let json: Value = serde_json::from_slice(&server.await.unwrap().1).unwrap();
        assert!(json["contact"].is_null());
        assert!(json["log"].is_null());
        assert_eq!(json["images"], json!([]));
    }

    #[tokio::test]
    async fn un_rechazo_del_servidor_se_informa_con_su_codigo() {
        for status in [401, 413, 429, 502] {
            let (url, _server) = serve_once(status).await;
            let sink = HttpReportSink::new(&url, "k").unwrap();
            assert_eq!(
                sink.send(&report()).await,
                Err(ReportError::Rejected(status))
            );
        }
    }

    #[tokio::test]
    async fn sin_servidor_dice_que_no_se_pudo_conectar_y_no_nombra_la_direccion() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/api/report", listener.local_addr().unwrap());
        drop(listener);
        let sink = HttpReportSink::new(&url, "k").unwrap();
        let Err(ReportError::Unreachable(reason)) = sink.send(&report()).await else {
            panic!("debía fallar con Unreachable");
        };
        assert_eq!(reason, "no se pudo conectar");
        assert!(!reason.contains("127.0.0.1"), "{reason}");
    }

    #[test]
    fn el_debug_no_deja_ver_la_clave() {
        let sink = HttpReportSink::new("http://localhost/x", "CLAVE-SECRETA").unwrap();
        let text = format!("{sink:?}");
        assert!(!text.contains("CLAVE-SECRETA"), "{text}");
        assert!(text.contains("[oculta]"), "{text}");
    }
}
