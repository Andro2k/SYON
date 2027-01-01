//! Cliente mínimo de obs-websocket 5 (diseño 032): al conectar, recarga las fuentes de navegador que apuntan a los
//! overlays de SYON. Nunca escribe en el registro la contraseña ni las direcciones, que llevan el token.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::time::Duration;
use syon_app::ObsStatus;
use tokio::{net::TcpStream, runtime::Handle, sync::watch, task::JoinHandle, time::sleep};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, protocol::frame::coding::CloseCode},
};

const RETRY: Duration = Duration::from_secs(5);
const RETRY_BAD_PASSWORD: Duration = Duration::from_secs(30);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
/// Código de cierre de obs-websocket cuando la autenticación falla.
const AUTH_FAILED: u16 = 4009;
/// Código de estado: OBS todavía está cargando.
const NOT_READY: u64 = 207;
const NOT_READY_ATTEMPTS: u32 = 30;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// La conexión en marcha. Al soltarla se cierra.
pub struct ObsLink(JoinHandle<()>);

impl Drop for ObsLink {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Dónde está OBS y qué servidor de overlays hay que recargar.
pub struct ObsTarget {
    pub port: u16,
    pub password: String,
    pub overlay_port: u16,
}

/// Por qué terminó un intento.
enum End {
    Closed,
    BadPassword,
}

impl ObsLink {
    /// Mantiene la conexión en segundo plano y cuenta cómo va en `status`.
    pub fn start(runtime: &Handle, target: ObsTarget, status: watch::Sender<ObsStatus>) -> Self {
        status.send_replace(ObsStatus::Waiting);
        Self(runtime.spawn(async move {
            loop {
                let wait = match session(&target, &status).await {
                    End::BadPassword => {
                        status.send_replace(ObsStatus::BadPassword);
                        RETRY_BAD_PASSWORD
                    }
                    End::Closed => {
                        status.send_replace(ObsStatus::Waiting);
                        RETRY
                    }
                };
                sleep(wait).await;
            }
        }))
    }
}

async fn session(target: &ObsTarget, status: &watch::Sender<ObsStatus>) -> End {
    let url = format!("ws://127.0.0.1:{}", target.port);
    // Que OBS no esté abierto es lo normal: no se registra.
    let Ok((mut socket, _)) = connect_async(url).await else {
        return End::Closed;
    };
    if let Err(end) = identify(&mut socket, &target.password).await {
        return end;
    }
    match refresh(&mut socket, target.overlay_port).await {
        Ok(refreshed) => {
            log::info!("obs: conectado; {refreshed} fuentes de SYON recargadas");
            status.send_replace(ObsStatus::Connected { refreshed });
        }
        Err(end) => return end,
    }
    // Se queda conectado para saber cuándo se cierra OBS.
    while let Some(Ok(message)) = socket.next().await {
        if message.is_close() {
            break;
        }
    }
    End::Closed
}

/// El siguiente mensaje JSON, o por qué ya no habrá más.
async fn receive(socket: &mut Socket) -> Result<Value, End> {
    loop {
        let next = tokio::time::timeout(RESPONSE_TIMEOUT, socket.next()).await;
        match next {
            Ok(Some(Ok(Message::Text(text)))) => {
                return serde_json::from_str(text.as_str()).map_err(|_| End::Closed);
            }
            Ok(Some(Ok(Message::Close(Some(frame))))) => {
                return Err(if frame.code == CloseCode::from(AUTH_FAILED) {
                    End::BadPassword
                } else {
                    End::Closed
                });
            }
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
            _ => return Err(End::Closed),
        }
    }
}

async fn send(socket: &mut Socket, value: Value) -> Result<(), End> {
    socket
        .send(Message::text(value.to_string()))
        .await
        .map_err(|_| End::Closed)
}

async fn identify(socket: &mut Socket, password: &str) -> Result<(), End> {
    let hello = receive(socket).await?;
    let mut data = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
    let auth = &hello["d"]["authentication"];
    if let (Some(challenge), Some(salt)) = (auth["challenge"].as_str(), auth["salt"].as_str()) {
        if password.is_empty() {
            return Err(End::BadPassword);
        }
        data["authentication"] = authentication(password, salt, challenge).into();
    }
    send(socket, json!({ "op": 1, "d": data })).await?;
    match receive(socket).await?["op"].as_u64() {
        Some(2) => Ok(()),
        _ => Err(End::Closed),
    }
}

/// La respuesta al reto de obs-websocket.
fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{password}{salt}")));
    STANDARD.encode(Sha256::digest(format!("{secret}{challenge}")))
}

/// Hace una petición y devuelve `responseData`, o `None` si OBS la rechaza.
async fn request(socket: &mut Socket, kind: &str, data: Value) -> Result<Option<Value>, End> {
    for _ in 0..NOT_READY_ATTEMPTS {
        let message = json!({ "op": 6, "d": { "requestType": kind, "requestId": kind, "requestData": data } });
        send(socket, message).await?;
        let mut response = receive(socket).await?;
        while response["op"].as_u64() != Some(7) {
            response = receive(socket).await?;
        }
        let outcome = &response["d"]["requestStatus"];
        if outcome["result"].as_bool() == Some(true) {
            return Ok(Some(response["d"]["responseData"].take()));
        }
        if outcome["code"].as_u64() != Some(NOT_READY) {
            return Ok(None);
        }
        sleep(Duration::from_secs(1)).await;
    }
    Err(End::Closed)
}

/// Recarga las fuentes de navegador de SYON y devuelve cuántas fueron.
async fn refresh(socket: &mut Socket, overlay_port: u16) -> Result<usize, End> {
    let list = request(
        socket,
        "GetInputList",
        json!({ "inputKind": "browser_source" }),
    )
    .await?;
    let names: Vec<String> = list
        .as_ref()
        .and_then(|data| data["inputs"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|input| input["inputName"].as_str().map(str::to_owned))
        .collect();
    let mut refreshed = 0;
    for name in names {
        let settings = request(socket, "GetInputSettings", json!({ "inputName": name })).await?;
        let ours = settings.is_some_and(|data| is_overlay(&data["inputSettings"], overlay_port));
        if !ours {
            continue;
        }
        let pressed = json!({ "inputName": name, "propertyName": "refreshnocache" });
        if request(socket, "PressInputPropertiesButton", pressed)
            .await?
            .is_some()
        {
            refreshed += 1;
        }
    }
    Ok(refreshed)
}

/// Si la fuente carga una página del servidor de overlays de SYON.
fn is_overlay(settings: &Value, port: u16) -> bool {
    if settings["is_local_file"].as_bool() == Some(true) {
        return false;
    }
    settings["url"].as_str().is_some_and(|url| {
        ["127.0.0.1", "localhost"]
            .iter()
            .any(|host| url.starts_with(&format!("http://{host}:{port}/")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn solo_reconoce_las_paginas_del_servidor_de_syon() {
        let url = |url: &str| json!({ "url": url });
        assert!(is_overlay(&url("http://127.0.0.1:8090/chat?token=x"), 8090));
        assert!(is_overlay(&url("http://localhost:8090/music"), 8090));
        assert!(!is_overlay(&url("http://127.0.0.1:80901/chat"), 8090));
        assert!(!is_overlay(&url("https://example.com/"), 8090));
    }

    #[tokio::test]
    async fn al_conectar_recarga_solo_la_fuente_de_syon() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let obs = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            let hello =
                json!({ "op": 0, "d": { "authentication": { "challenge": "c", "salt": "s" } } });
            socket.send(Message::text(hello.to_string())).await.unwrap();
            let mut pressed = Vec::new();
            let mut finished = false;
            while let Some(Ok(Message::Text(text))) = socket.next().await {
                let received: Value = serde_json::from_str(text.as_str()).unwrap();
                let data = &received["d"];
                let reply = if received["op"] == 1 {
                    assert_eq!(data["authentication"], authentication("clave", "s", "c"));
                    json!({ "op": 2, "d": {} })
                } else {
                    let name = data["requestData"]["inputName"].clone();
                    let response = match data["requestType"].as_str().unwrap() {
                        "GetInputList" => {
                            json!({ "inputs": [{ "inputName": "chat" }, { "inputName": "otra" }] })
                        }
                        "GetInputSettings" if name == "chat" => {
                            json!({ "inputSettings": { "url": "http://127.0.0.1:8090/chat" } })
                        }
                        "GetInputSettings" => {
                            // La fuente ajena es la última que pregunta el cliente.
                            finished = true;
                            json!({ "inputSettings": { "url": "https://example.com" } })
                        }
                        _ => {
                            pressed.push(name);
                            json!({})
                        }
                    };
                    json!({ "op": 7, "d": { "requestStatus": { "result": true }, "responseData": response } })
                };
                socket.send(Message::text(reply.to_string())).await.unwrap();
                if finished {
                    break;
                }
            }
            // El socket se devuelve para que la conexión siga abierta mientras se comprueba el estado.
            (pressed, socket)
        });
        let (status, mut seen) = watch::channel(ObsStatus::Off);
        let target = ObsTarget {
            port,
            password: "clave".to_owned(),
            overlay_port: 8090,
        };
        let _link = ObsLink::start(&Handle::current(), target, status);
        // Con tiempo límite: un fallo del protocolo debe romper la prueba, no colgar la CI.
        let limit = Duration::from_secs(10);
        let (pressed, _socket) = tokio::time::timeout(limit, obs)
            .await
            .expect("el OBS falso no recibió todas las peticiones")
            .unwrap();
        assert_eq!(pressed, vec![json!("chat")]);
        tokio::time::timeout(
            limit,
            seen.wait_for(|status| *status == ObsStatus::Connected { refreshed: 1 }),
        )
        .await
        .expect("el adaptador no llegó a conectarse")
        .unwrap();
    }
}
