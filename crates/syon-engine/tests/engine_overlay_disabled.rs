//! Con `[overlay] enabled = false`, `Engine::start` no abre ningún puerto ni crea el token. Vive en su propio
//! binario porque `Engine::start` instala el registro global del proceso.

mod common;

use common::*;
use std::fs;
use syon_engine::{AppPaths, Engine};

#[test]
fn disabled_overlay_does_not_bind() {
    let root = fresh_root("overlay-disabled");
    let paths = AppPaths::under(&root);
    let port = free_port();
    write_overlay_settings(&paths, false, port);

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    assert_eq!(engine.overlay_addr(), None);
    assert!(engine.overlay_publisher().is_none());
    assert_eq!(engine.overlay_connections(), 0);
    assert!(
        !engine
            .bus()
            .stats()
            .iter()
            .any(|s| s.name == "overlay_chat" || s.name == "widgets")
    );

    // Nadie escucha en el puerto de los ajustes y no se creó el token.
    assert!(
        std::net::TcpListener::bind(("127.0.0.1", port)).is_ok(),
        "el overlay desactivado abrió el puerto"
    );
    assert!(!exists(&paths.overlay_token_file()));
    let log = wait_for_log(&paths, "engine: overlay desactivado en los ajustes");
    assert!(
        log.contains("engine: overlay desactivado en los ajustes"),
        "{log}"
    );
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
