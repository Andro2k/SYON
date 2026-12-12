//! Con el puerto del overlay ocupado, `Engine::start` avisa en el registro y sigue sin overlay: ni falla el
//! arranque ni se detienen las demás piezas, y las recompensas siguen atendiéndose con el overlay de registro.
//! Vive en su propio binario porque `Engine::start` instala el registro global del proceso.

mod common;

use common::*;
use std::{fs, net::TcpListener};
use syon_app::{EventSink, RewardDisplay, RewardKey, RewardMapping, RewardPosition, RewardStore};
use syon_domain::{Event, EventKind, Platform, Timestamp, User};
use syon_engine::{AppPaths, Engine};
use syon_storage_sqlite::SqliteRewardStore;

#[test]
fn port_conflict_warns_without_stopping_platforms() {
    let root = fresh_root("overlay-conflict");
    let paths = AppPaths::under(&root);
    // Otro programa ocupa el puerto.
    let occupant = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = occupant.local_addr().unwrap().port();
    write_overlay_settings(&paths, true, port);

    let media = root.join("medios");
    fs::create_dir_all(&media).unwrap();
    let file = media.join("premio.png");
    fs::write(&file, b"x").unwrap();
    SqliteRewardStore::new(paths.database_file())
        .save(&[RewardMapping::new(
            RewardKey::new(Platform::Kick, "Premio").unwrap(),
            file,
            RewardDisplay {
                position: RewardPosition::Random,
                ..RewardDisplay::default()
            },
        )
        .unwrap()])
        .unwrap();

    // El arranque no falla.
    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    assert_eq!(engine.overlay_addr(), None);
    assert!(engine.overlay_publisher().is_none());
    let log = wait_for_log(&paths, "ya está en uso");
    assert!(log.contains("engine: el overlay no arrancó"), "{log}");
    assert!(
        log.contains(&format!("el puerto {port} del overlay ya está en uso")),
        "{log}"
    );
    // El token no se escribe ni siquiera al fallar.
    let token = syon_storage_credentials::TomlCredentialStore::new(paths.credentials_file())
        .overlay_token()
        .unwrap()
        .unwrap_or_default();
    assert!(token.is_empty() || !log.contains(token.trim()));

    // El ocupante sigue siendo el dueño del puerto y el resto del engine funciona: las plataformas
    // desactivadas no arrancan nada y las recompensas se atienden con el overlay de registro.
    assert!(engine.connection_status().is_empty());
    engine.bus().publish(Event {
        platform: Platform::Kick,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::RewardRedeemed {
            user: User::new("alguien"),
            title: "Premio".to_owned(),
            input: None,
        },
    });
    let log = wait_for_log(&paths, "enviada al overlay");
    assert!(
        log.contains("recompensas: \"Premio\" enviada al overlay"),
        "{log}"
    );
    drop(occupant);
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
