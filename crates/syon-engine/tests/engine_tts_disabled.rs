//! Con los ajustes por defecto la voz está apagada: el engine no arranca ningún trabajador.

use std::{env, fs};
use syon_engine::{AppPaths, Engine};

#[test]
fn por_defecto_la_voz_esta_apagada_y_el_engine_no_entrega_manejador() {
    let root = env::temp_dir().join(format!("syon-engine-tts-off-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    let engine = Engine::start(paths, "1.2.3").unwrap();
    assert!(engine.tts().is_none());
    // Y no hay consumidor de voz en el bus.
    assert!(engine.bus().stats().iter().all(|s| s.name != "tts_chat"));
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
