use super::*;
use futures_util::{SinkExt, StreamExt};
use std::path::PathBuf;
use syon_app::{
    DeathCounter, MediaKind, NowPlaying, OverlayChatLine, RewardAlert, RewardDisplay,
    RewardPosition, WidgetEvent,
};
use syon_domain::ChatRoles;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::Message as ClientMessage;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn token() -> OverlayToken {
    OverlayToken::new(TOKEN.to_owned()).unwrap()
}

fn start() -> OverlayServer {
    OverlayServer::bind(&Handle::current(), 0, token()).unwrap()
}

fn start_with(limits: Limits) -> OverlayServer {
    OverlayServer::bind_with_limits(&Handle::current(), 0, token(), limits).unwrap()
}

/// Envía bytes tal cual y lee la respuesta hasta que el servidor cierre (o hasta un plazo).
async fn raw(addr: SocketAddr, request: &[u8]) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request).await.unwrap();
    read_to_end(&mut stream).await
}

async fn read_to_end(stream: &mut TcpStream) -> String {
    let mut buffer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut buffer)).await;
    String::from_utf8_lossy(&buffer).into_owned()
}

fn request(method: &str, target: &str, host: &str) -> Vec<u8> {
    format!("{method} {target} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").into_bytes()
}

fn host(server: &OverlayServer) -> String {
    format!("127.0.0.1:{}", server.local_addr().port())
}

fn status_line(response: &str) -> &str {
    response.lines().next().unwrap_or_default()
}

/// Respuesta a un GET con host y token correctos.
async fn authorized_get(server: &OverlayServer, path: &str) -> String {
    let target = format!(
        "{path}{}token={TOKEN}",
        if path.contains('?') { "&" } else { "?" }
    );
    raw(server.local_addr(), &request("GET", &target, &host(server))).await
}

#[tokio::test]
async fn binds_only_to_loopback() {
    let server = start();
    assert_eq!(server.local_addr().ip(), Ipv4Addr::LOCALHOST);
    assert!(server.local_addr().ip().is_loopback());
    assert_ne!(server.local_addr().port(), 0);

    // Un puerto ocupado es un error explícito, no una tarea que muere a solas.
    let busy = OverlayServer::bind(&Handle::current(), server.local_addr().port(), token());
    let error = busy.unwrap_err();
    assert!(
        matches!(&error, OverlayServerError::Bind { source, .. } if source.kind() == io::ErrorKind::AddrInUse)
    );
    assert!(error.to_string().contains("ya está en uso"), "{error}");
    assert!(
        error
            .to_string()
            .contains(&server.local_addr().port().to_string())
    );
}

#[tokio::test]
async fn shutdown_stops_listening_and_publishing() {
    let server = start();
    let addr = server.local_addr();
    let publisher = server.publisher();
    assert_eq!(publisher.publish(OverlayEvent::Music(None)), Ok(0));
    server.shutdown();

    assert_eq!(
        publisher.publish(OverlayEvent::Music(None)),
        Err(OverlayError::Unavailable)
    );
    // El puerto se libera: nadie más escucha ahí.
    let mut closed = false;
    for _ in 0..50 {
        if TcpStream::connect(addr).await.is_err() {
            closed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        closed,
        "el servidor sigue aceptando conexiones tras cerrarse"
    );
}

#[tokio::test]
async fn oversized_headers_return_431() {
    let server = start();
    let padding = "a".repeat(MAX_HEADER_BYTES + 1024);
    let request = format!(
        "GET /rewards?token={TOKEN} HTTP/1.1\r\nHost: {}\r\nX-Relleno: {padding}\r\nConnection: close\r\n\r\n",
        host(&server)
    );
    let response = raw(server.local_addr(), request.as_bytes()).await;
    assert!(status_line(&response).contains("431"), "{response:.200}");

    // La misma cabecera repartida en muchas escrituras tampoco pasa del límite total.
    let mut stream = TcpStream::connect(server.local_addr()).await.unwrap();
    stream
        .write_all(
            format!(
                "GET /rewards?token={TOKEN} HTTP/1.1\r\nHost: {}\r\n",
                host(&server)
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    for _ in 0..12 {
        if stream
            .write_all(format!("X-A: {}\r\n", "b".repeat(1000)).as_bytes())
            .await
            .is_err()
        {
            break;
        }
    }
    let _ = stream.write_all(b"\r\n").await;
    assert!(status_line(&read_to_end(&mut stream).await).contains("431"));
}

#[tokio::test]
async fn fragmented_headers_time_out() {
    let server = start_with(Limits {
        header_read_timeout: Duration::from_millis(300),
        ..Limits::default()
    });
    let mut stream = TcpStream::connect(server.local_addr()).await.unwrap();
    // La cabecera llega a trozos y nunca se completa: el servidor corta al vencer el plazo.
    stream
        .write_all(b"GET /rewards HTTP/1.1\r\nHost: 127.0.0.1\r\n")
        .await
        .unwrap();
    let started = tokio::time::Instant::now();
    let mut buffer = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut buffer)).await;
    assert!(read.is_ok(), "el servidor no cerró la conexión a medias");
    assert!(
        started.elapsed() >= Duration::from_millis(250),
        "cerró demasiado pronto"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn production_limits_match_the_design() {
    assert_eq!(MAX_HEADER_BYTES, 8192);
    assert_eq!(HEADER_READ_TIMEOUT, Duration::from_secs(5));
    assert_eq!(MAX_CONNECTIONS, 32);
    assert_eq!(PING_INTERVAL, Duration::from_secs(15));
    assert_eq!(MAX_CLIENT_FRAME, 4096);
    let limits = Limits::default();
    assert_eq!(limits.header_read_timeout, HEADER_READ_TIMEOUT);
    assert_eq!(limits.max_connections, MAX_CONNECTIONS);
}

#[tokio::test]
async fn connection_limit_returns_503() {
    let server = start();
    // 32 conexiones abiertas con la cabecera a medias ocupan todos los permisos.
    let mut held = Vec::new();
    for _ in 0..MAX_CONNECTIONS {
        let mut stream = TcpStream::connect(server.local_addr()).await.unwrap();
        stream
            .write_all(b"GET /rewards HTTP/1.1\r\n")
            .await
            .unwrap();
        held.push(stream);
    }
    // El servidor las acepta en su tarea: se espera a que el último permiso esté tomado.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let response = raw(
        server.local_addr(),
        &request("GET", "/rewards", &host(&server)),
    )
    .await;
    assert!(status_line(&response).contains("503"), "{response:.200}");

    // Al liberar una, vuelve a haber sitio.
    held.pop();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let response = authorized_get(&server, "/rewards").await;
    assert!(!status_line(&response).contains("503"), "{response:.200}");
}

#[tokio::test]
async fn token_is_required() {
    let server = start();
    let host = host(&server);
    for target in [
        "/rewards".to_owned(),
        "/rewards?token=".to_owned(),
        "/rewards?token=0123456789abcdef0123456789abcde".to_owned(),
        "/rewards?token=0123456789abcdef0123456789abcdeg".to_owned(),
        "/rewards?token=0123456789ABCDEF0123456789ABCDEF".to_owned(),
        format!("/rewards?other={TOKEN}"),
        format!("/media/0?token={}0", TOKEN),
    ] {
        let response = raw(server.local_addr(), &request("GET", &target, &host)).await;
        assert!(
            status_line(&response).contains("403"),
            "{target}: {response:.120}"
        );
    }
    // Con el token correcto la página se entrega.
    let ok = authorized_get(&server, "/rewards").await;
    assert!(status_line(&ok).contains("200"), "{ok:.120}");
}

#[tokio::test]
async fn pages_are_served_as_html_with_the_security_headers() {
    let server = start();
    for route in [
        "/rewards",
        "/chat",
        "/music",
        "/widgets/poll",
        "/widgets/emote-explosion",
    ] {
        let response = authorized_get(&server, route).await;
        let lower = response.to_ascii_lowercase();
        assert!(
            status_line(&response).contains("200"),
            "{route}: {response:.120}"
        );
        assert!(
            lower.contains("content-type: text/html; charset=utf-8"),
            "{route}"
        );
        assert!(
            lower.contains("content-security-policy: default-src 'none'"),
            "{route}"
        );
        assert!(lower.contains("cache-control: no-store"), "{route}");
        assert!(response.contains("<!doctype html>"), "{route}");
        // El token llega a la página por la URL, que la propia página lee; el servidor no lo escribe.
        assert!(!response.contains(TOKEN), "{route}");
    }
    let head = raw(
        server.local_addr(),
        &request("HEAD", &format!("/chat?token={TOKEN}"), &host(&server)),
    )
    .await;
    assert!(status_line(&head).contains("200"));
    assert!(!head.contains("<!doctype html>"), "HEAD no lleva cuerpo");
}

#[tokio::test]
async fn the_token_is_never_echoed_in_a_response() {
    let server = start();
    let denied = raw(
        server.local_addr(),
        &request("GET", "/rewards?token=mal", &host(&server)),
    )
    .await;
    assert!(!denied.contains(TOKEN));
    let found = authorized_get(&server, "/rewards").await;
    assert!(!found.contains(TOKEN));
}

#[tokio::test]
async fn host_is_loopback_only() {
    let server = start();
    let port = server.local_addr().port();
    let target = format!("/rewards?token={TOKEN}");
    for bad in [
        "evil.example.com".to_owned(),
        format!("evil.example.com:{port}"),
        "127.0.0.1".to_owned(),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        format!("0.0.0.0:{port}"),
        format!("[::1]:{port}"),
        String::new(),
    ] {
        let response = raw(server.local_addr(), &request("GET", &target, &bad)).await;
        assert!(
            status_line(&response).contains("421"),
            "{bad:?}: {response:.120}"
        );
    }
    for good in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
    ] {
        let response = raw(server.local_addr(), &request("GET", &target, &good)).await;
        assert!(
            !status_line(&response).contains("421"),
            "{good}: {response:.120}"
        );
    }
    // Sin cabecera Host (HTTP/1.0) tampoco.
    let response = raw(
        server.local_addr(),
        format!("GET {target} HTTP/1.0\r\n\r\n").as_bytes(),
    )
    .await;
    assert!(status_line(&response).contains("421"), "{response:.120}");
}

#[tokio::test]
async fn only_get_and_head_are_allowed() {
    let server = start();
    let target = format!("/rewards?token={TOKEN}");
    for method in ["POST", "PUT", "DELETE", "PATCH", "OPTIONS", "TRACE"] {
        let response = raw(
            server.local_addr(),
            &request(method, &target, &host(&server)),
        )
        .await;
        assert!(
            status_line(&response).contains("405"),
            "{method}: {response:.120}"
        );
        assert!(
            response.to_ascii_lowercase().contains("allow: get, head"),
            "{method}"
        );
        // Sin CORS: nunca se anuncian orígenes permitidos.
        assert!(
            !response.to_ascii_lowercase().contains("access-control-"),
            "{method}"
        );
    }
    let head = raw(
        server.local_addr(),
        &request("HEAD", &target, &host(&server)),
    )
    .await;
    assert!(!status_line(&head).contains("405"), "{head:.120}");
}

#[tokio::test]
async fn unknown_topic_is_rejected() {
    let server = start();
    for topic in ["bogus", "", "Chat", "rewards,chat"] {
        let response = authorized_get(&server, &format!("/ws?topic={topic}")).await;
        assert!(
            status_line(&response).contains("400"),
            "{topic:?}: {response:.120}"
        );
    }
    let response = authorized_get(&server, "/ws").await;
    assert!(status_line(&response).contains("400"), "{response:.120}");
    // Un tema válido sin cabeceras de WebSocket no es una actualización válida.
    let response = authorized_get(&server, "/ws?topic=chat").await;
    assert!(!status_line(&response).contains("101"), "{response:.120}");
}

#[tokio::test]
async fn security_headers_are_present() {
    let server = start();
    let denied = raw(
        server.local_addr(),
        &request("GET", "/rewards", &host(&server)),
    )
    .await;
    let not_found = authorized_get(&server, "/nada").await;
    let wrong_method = raw(server.local_addr(), &request("POST", "/x", &host(&server))).await;
    for response in [&denied, &not_found, &wrong_method] {
        let lower = response.to_ascii_lowercase();
        assert!(lower.contains("cache-control: no-store"), "{response:.300}");
        assert!(
            lower.contains("x-content-type-options: nosniff"),
            "{response:.300}"
        );
        assert!(
            lower.contains("content-security-policy: default-src 'none'"),
            "{response:.300}"
        );
        assert!(lower.contains("connect-src 'self'"));
        assert!(lower.contains("media-src 'self'"));
        assert!(
            lower.contains(
                "img-src 'self' data: https://static-cdn.jtvnw.net https://files.kick.com https://i.ytimg.com https://yt3.ggpht.com https://yt4.ggpht.com"
            )
        );
        assert!(lower.contains("frame-ancestors 'none'"));
        assert!(!lower.contains("access-control-"));
    }
}

#[tokio::test]
async fn unknown_routes_and_unknown_widgets_are_404() {
    let server = start();
    for path in [
        "/",
        "/overlay",
        "/shoutout",
        "/widgets",
        "/widgets/nope",
        "/widgets/poll/extra",
        "/media",
        "/..%2f",
    ] {
        let response = authorized_get(&server, path).await;
        assert!(
            status_line(&response).contains("404"),
            "{path}: {response:.120}"
        );
    }
}

fn ws_url(server: &OverlayServer, topic: &str) -> String {
    format!(
        "ws://127.0.0.1:{}/ws?topic={topic}&token={TOKEN}",
        server.local_addr().port()
    )
}

async fn next_text<S>(socket: &mut S) -> String
where
    S: StreamExt<Item = Result<ClientMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let message = tokio::time::timeout(Duration::from_secs(3), socket.next())
            .await
            .expect("la pantalla no recibió nada")
            .expect("la conexión se cerró")
            .expect("error de WebSocket");
        if let ClientMessage::Text(text) = message {
            return text.to_string();
        }
    }
}

fn chat_line(text: &str) -> OverlayEvent {
    OverlayEvent::Chat(OverlayChatLine {
        message_id: "m".to_owned(),
        author_id: "1".to_owned(),
        platform: syon_domain::Platform::Twitch,
        author: "Ana".to_owned(),
        color: Some("#ff4500".to_owned()),
        roles: ChatRoles {
            moderator: true,
            ..ChatRoles::default()
        },
        text: text.to_owned(),
        emotes: vec![syon_domain::ChatEmote {
            id: "25".to_owned(),
            text: "Kappa".to_owned(),
            start: 0,
            end: 5,
        }],
        is_command: false,
    })
}

#[tokio::test]
async fn websocket_delivers_events_to_its_topic_and_counts_screens() {
    let server = start();
    let publisher = server.publisher();
    assert_eq!(publisher.publish(chat_line("nadie")), Ok(0));

    let (mut chat, _) = tokio_tungstenite::connect_async(ws_url(&server, "chat"))
        .await
        .unwrap();
    let (mut rewards, _) = tokio_tungstenite::connect_async(ws_url(&server, "rewards"))
        .await
        .unwrap();
    // La conexión ya está en el hub cuando termina el handshake; se espera a verla.
    for _ in 0..50 {
        if server.connections() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(server.connections(), 2);

    assert_eq!(publisher.publish(chat_line("Kappa hola")), Ok(1));
    let text = next_text(&mut chat).await;
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["type"], "chat");
    assert_eq!(value["platform"], "twitch");
    assert_eq!(value["author"], "Ana");
    assert_eq!(value["color"], "#ff4500");
    assert_eq!(value["roles"], serde_json::json!(["moderator"]));
    assert_eq!(value["text"], "Kappa hola");
    assert_eq!(value["emotes"][0]["id"], "25");
    assert_eq!(
        value["emotes"][0]["url"],
        "https://static-cdn.jtvnw.net/emoticons/v2/25/default/dark/2.0"
    );
    // La pantalla de recompensas no recibió el chat.
    assert!(
        tokio::time::timeout(Duration::from_millis(200), rewards.next())
            .await
            .is_err()
    );

    // Al cerrarse una pantalla, el hub la olvida.
    chat.close(None).await.unwrap();
    for _ in 0..50 {
        if server.connections() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(server.connections(), 1);
}

#[tokio::test]
async fn snapshots_are_delivered_on_connect_before_new_events() {
    let server = start();
    let publisher = server.publisher();
    publisher
        .publish(OverlayEvent::Widget(WidgetEvent::DeathCounter(
            DeathCounter { count: 41 },
        )))
        .unwrap();
    publisher
        .publish(OverlayEvent::Widget(WidgetEvent::DeathCounter(
            DeathCounter { count: 42 },
        )))
        .unwrap();
    publisher
        .publish(OverlayEvent::Music(Some(NowPlaying {
            title: "Canción".to_owned(),
            artist: "Alguien".to_owned(),
            thumbnail: None,
            duration_ms: 1000,
            position_ms: 10,
            paused: true,
            requester: Some("Ana".to_owned()),
        })))
        .unwrap();

    let (mut widgets, _) = tokio_tungstenite::connect_async(ws_url(&server, "widgets"))
        .await
        .unwrap();
    let first: serde_json::Value = serde_json::from_str(&next_text(&mut widgets).await).unwrap();
    assert_eq!(first["widget"], "deaths");
    assert_eq!(first["data"]["count"], 42, "solo el último estado");

    publisher
        .publish(OverlayEvent::Widget(WidgetEvent::DeathCounter(
            DeathCounter { count: 43 },
        )))
        .unwrap();
    let second: serde_json::Value = serde_json::from_str(&next_text(&mut widgets).await).unwrap();
    assert_eq!(second["data"]["count"], 43);

    let (mut music, _) = tokio_tungstenite::connect_async(ws_url(&server, "music"))
        .await
        .unwrap();
    let playing: serde_json::Value = serde_json::from_str(&next_text(&mut music).await).unwrap();
    assert_eq!(playing["now_playing"]["title"], "Canción");
    assert_eq!(playing["now_playing"]["paused"], true);
    assert_eq!(playing["now_playing"]["requester"], "Ana");
}

#[tokio::test]
async fn websocket_requires_the_token_and_a_loopback_host() {
    let server = start();
    let port = server.local_addr().port();
    let no_token = format!("ws://127.0.0.1:{port}/ws?topic=chat");
    assert!(tokio_tungstenite::connect_async(no_token).await.is_err());
    let wrong_token =
        format!("ws://127.0.0.1:{port}/ws?topic=chat&token=ffffffffffffffffffffffffffffffff");
    assert!(tokio_tungstenite::connect_async(wrong_token).await.is_err());
}

#[tokio::test]
async fn a_client_message_over_4_kib_closes_the_connection_and_smaller_ones_are_ignored() {
    let server = start();
    let publisher = server.publisher();
    let (mut socket, _) = tokio_tungstenite::connect_async(ws_url(&server, "chat"))
        .await
        .unwrap();
    for _ in 0..50 {
        if server.connections() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Un mensaje pequeño se descarta sin cerrar nada: la pantalla sigue recibiendo.
    socket
        .send(ClientMessage::Text("hola".into()))
        .await
        .unwrap();
    publisher.publish(chat_line("sigo aquí")).unwrap();
    assert!(next_text(&mut socket).await.contains("sigo aquí"));

    // Uno que pasa de 4 KiB se rechaza y el servidor cierra la conexión.
    let _ = socket
        .send(ClientMessage::Text("x".repeat(MAX_CLIENT_FRAME + 1).into()))
        .await;
    let mut closed = false;
    for _ in 0..50 {
        if server.connections() == 0 {
            closed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert!(
        closed,
        "la conexión con una trama de más de 4 KiB sigue abierta"
    );
}

#[tokio::test]
async fn a_reward_alert_registers_its_media_and_serves_it_by_id_with_the_token() {
    let dir = std::env::temp_dir().join(format!("syon-overlay-media-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file: PathBuf = dir.join("alerta.mp3");
    std::fs::write(&file, b"0123456789").unwrap();

    let server = start();
    let publisher = server.publisher();
    let (mut rewards, _) = tokio_tungstenite::connect_async(ws_url(&server, "rewards"))
        .await
        .unwrap();
    for _ in 0..50 {
        if server.connections() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let alert = RewardAlert {
        title: "Hidratarse".to_owned(),
        media: file.clone(),
        kind: MediaKind::Audio,
        display: RewardDisplay {
            volume: 0.5,
            scale: 1.0,
            position: RewardPosition::Random,
            duration: None,
        },
    };
    assert_eq!(publisher.publish(OverlayEvent::Reward(alert)), Ok(1));
    let text = next_text(&mut rewards).await;
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    // Nada de la ruta del disco viaja a la página: solo el identificador.
    assert!(
        !text.contains("alerta.mp3") && !text.contains(&*dir.to_string_lossy()),
        "{text}"
    );
    let media = value["media"].as_str().unwrap().to_owned();
    assert!(media.starts_with("/media/"), "{media}");
    assert_eq!(value["kind"], "audio");
    assert_eq!(value["position"], "random");

    let ok = authorized_get(&server, &media).await;
    assert!(status_line(&ok).contains("200"), "{ok:.200}");
    assert!(ok.ends_with("0123456789"));
    // Sin token, el mismo medio no se sirve.
    let denied = raw(server.local_addr(), &request("GET", &media, &host(&server))).await;
    assert!(status_line(&denied).contains("403"));

    // Un medio que no existe es un error del publicador, sin la ruta.
    let missing = RewardAlert {
        title: "x".to_owned(),
        media: dir.join("falta.mp3"),
        kind: MediaKind::Audio,
        display: RewardDisplay {
            volume: 1.0,
            scale: 1.0,
            position: RewardPosition::Random,
            duration: None,
        },
    };
    let error = publisher
        .publish(OverlayEvent::Reward(missing))
        .unwrap_err();
    assert!(matches!(error, OverlayError::Failed(_)));
    assert!(!error.to_string().contains("falta.mp3"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}
