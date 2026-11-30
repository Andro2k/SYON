//! Con `[tts] enabled = true` el engine arranca la voz, la entrega por `Engine::tts` y, con
//! `read_chat`, suscribe al bus el consumidor del chat. Sin el
//! motor ni el modelo instalados, una frase falla con un aviso en el registro y no hace nada más:
//! ni abre el dispositivo de audio ni lanza ningún programa.

use std::{env, fs};
use syon_app::TtsError;
use syon_engine::{AppPaths, Engine};

#[test]
fn con_la_voz_activada_el_engine_entrega_el_manejador_y_valida_lo_que_se_encola() {
    let root = env::temp_dir().join(format!("syon-engine-tts-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(
        paths.settings_file(),
        "[tts]\nenabled = true\nread_chat = true\nqueue_size = 2\n",
    )
    .unwrap();
    let engine = Engine::start(paths, "1.2.3").unwrap();
    let tts = engine.tts().expect("la voz está activada");
    // `read_chat` suscribe al bus el consumidor que lee el chat.
    let names: Vec<String> = engine.bus().stats().into_iter().map(|s| s.name).collect();
    assert!(names.contains(&"tts_chat".to_owned()), "{names:?}");
    assert_eq!(tts.speak("   "), Err(TtsError::Empty));
    assert_eq!(tts.speak("hola"), Ok(()));
    tts.stop();
    assert_eq!(tts.queued(), 0);
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
