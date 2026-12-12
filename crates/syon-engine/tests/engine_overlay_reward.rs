//! Un canje con medio asociado llega a la pantalla de recompensas con un identificador opaco, nunca con la ruta
//! del disco, y el medio se sirve por ese identificador y con el token. Vive en su propio binario porque
//! `Engine::start` instala el registro global del proceso. Solo usa loopback.

mod common;

use common::*;
use std::{fs, time::Duration};
use syon_app::{EventSink, RewardDisplay, RewardKey, RewardMapping, RewardPosition, RewardStore};
use syon_domain::{Event, EventKind, Platform, Timestamp, User};
use syon_engine::{AppPaths, Engine};
use syon_storage_sqlite::SqliteRewardStore;

#[test]
fn reward_media_is_published_by_registered_id() {
    let root = fresh_root("overlay-reward");
    let paths = AppPaths::under(&root);
    write_overlay_settings(&paths, true, free_port());

    let media = root.join("medios secretos");
    fs::create_dir_all(&media).unwrap();
    let file = media.join("premio.png");
    fs::write(&file, b"contenido-del-medio").unwrap();
    SqliteRewardStore::new(paths.database_file())
        .save(&[RewardMapping::new(
            RewardKey::new(Platform::Kick, "Premio").unwrap(),
            file.clone(),
            RewardDisplay {
                position: RewardPosition::Random,
                ..RewardDisplay::default()
            },
        )
        .unwrap()])
        .unwrap();

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let addr = engine.overlay_addr().unwrap();
    let token = read_token(&paths);
    let mut screen = ws_connect(addr, "rewards", &token);
    for _ in 0..200 {
        if engine.overlay_connections() == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    engine.bus().publish(Event {
        platform: Platform::Kick,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::RewardRedeemed {
            user: User::new("usuario-privado-123"),
            title: "Premio".to_owned(),
            input: Some("texto-privado-del-canje".to_owned()),
        },
    });
    let text = ws_read_text(&mut screen);
    assert!(text.contains("\"type\":\"reward\""), "{text}");
    assert!(text.contains("\"kind\":\"image\""), "{text}");
    // Ni la ruta del disco ni lo que escribió quien canjeó viajan a la página.
    for secret in [
        "medios secretos",
        "premio.png",
        "usuario-privado-123",
        "texto-privado-del-canje",
    ] {
        assert!(
            !text.contains(secret),
            "{secret} llegó a la pantalla: {text}"
        );
    }
    let id = text
        .split("\"media\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("el mensaje no trae media");
    assert!(id.starts_with("/media/"), "{id}");

    // El medio se sirve por su identificador y con el token; sin él, no.
    let served = http_get(addr, &format!("{id}?token={token}"));
    assert!(
        status_line(&served).contains("200"),
        "{}",
        status_line(&served)
    );
    assert_eq!(body(&served), b"contenido-del-medio");
    assert!(status_line(&http_get(addr, id)).contains("403"));
    assert!(status_line(&http_get(addr, &format!("/media/99999?token={token}"))).contains("404"));

    let log = wait_for_log(&paths, "enviada al overlay");
    assert!(
        log.contains("recompensas: \"Premio\" enviada al overlay"),
        "{log}"
    );
    assert!(!log.contains(&token));
    drop(screen);
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
