//! Con `[overlay] enabled = true`, `Engine::start` abre el servidor en el puerto de los ajustes, crea el
//! token y arranca el consumidor del chat (diseño 009). Vive en su propio binario porque `Engine::start`
//! instala el registro global del proceso. Solo usa loopback.

mod common;

use common::*;
use std::{fs, time::Duration};
use syon_app::EventSink;
use syon_domain::{
    ChatEmote, ChatMessage, ChatRoles, Event, EventKind, MessageId, Platform, Timestamp, User,
};
use syon_engine::{AppPaths, Engine};

fn chat(text: &str) -> Event {
    Event {
        platform: Platform::Twitch,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::Chat(ChatMessage {
            id: MessageId::new("m-1"),
            author: User::new("Ana"),
            author_id: None,
            roles: ChatRoles::default(),
            is_self: None,
            text: text.to_owned(),
            emotes: vec![ChatEmote {
                id: "25".to_owned(),
                text: "Kappa".to_owned(),
                start: 0,
                end: 5,
            }],
            color: None,
        }),
    }
}

#[test]
fn enabled_overlay_binds_and_starts_services() {
    let root = fresh_root("overlay-enabled");
    let paths = AppPaths::under(&root);
    let port = free_port();
    write_overlay_settings(&paths, true, port);

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let addr = engine.overlay_addr().expect("el overlay debía arrancar");
    assert_eq!(addr.ip().to_string(), "127.0.0.1");
    assert_eq!(addr.port(), port);
    assert!(engine.overlay_publisher().is_some());

    // El token existe, es de 128 bits y nunca se escribió en el registro.
    let token = read_token(&paths);
    assert_eq!(token.len(), 32);
    let log = wait_for_log(&paths, "engine: overlay en http://127.0.0.1:");
    assert!(
        log.contains("engine: overlay en http://127.0.0.1:"),
        "{log}"
    );
    assert!(!log.contains(&token), "el token apareció en el registro");

    // Sirve páginas con token y rechaza sin él.
    let page = http_get(addr, &format!("/chat?token={token}"));
    assert!(status_line(&page).contains("200"), "{}", status_line(&page));
    assert!(status_line(&http_get(addr, "/chat")).contains("403"));

    // El consumidor del chat está suscrito al bus y su línea llega a una pantalla conectada.
    assert!(
        engine
            .bus()
            .stats()
            .iter()
            .any(|s| s.name == "overlay_chat")
    );
    // El consumidor de los widgets también arranca.
    assert!(engine.bus().stats().iter().any(|s| s.name == "widgets"));
    assert_eq!(engine.overlay_connections(), 0);
    let mut screen = ws_connect(addr, "chat", &token);
    for _ in 0..200 {
        if engine.overlay_connections() == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(engine.overlay_connections(), 1);
    // Al conectarse, la pantalla recibe primero los ajustes del chat.
    let config = ws_read_text(&mut screen);
    assert!(config.contains("\"type\":\"config\""), "{config}");
    engine.bus().publish(chat("Kappa hola"));
    let text = ws_read_text(&mut screen);
    assert!(text.contains("\"type\":\"chat\""), "{text}");
    assert!(text.contains("\"platform\":\"twitch\""), "{text}");
    assert!(text.contains("\"author\":\"Ana\""), "{text}");
    assert!(text.contains("\"is_command\":false"), "{text}");
    assert!(
        text.contains("static-cdn.jtvnw.net/emoticons/v2/25/"),
        "{text}"
    );

    // Al soltar el engine el servidor se detiene y libera el puerto.
    drop(screen);
    drop(engine);
    let mut freed = false;
    for _ in 0..100 {
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            freed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        freed,
        "el puerto del overlay no se liberó al soltar el engine"
    );
    let _ = fs::remove_dir_all(&root);
}
