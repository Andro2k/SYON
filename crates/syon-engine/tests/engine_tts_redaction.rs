//! Ningún registro de la voz contiene el texto leído (diseño 006, sección 11; P26).
//!
//! Sin el modelo Supertonic-3 instalado, el engine arranca con la voz no disponible: cada frase falla,
//! el trabajador registra el fallo y el registro no debe llevar la frase del chat. La carga real
//! del modelo se prueba aparte, con el modelo, en `syon-tts-supertonic`.

use std::{
    env, fs, thread,
    time::{Duration, Instant},
};
use syon_engine::{AppPaths, Engine};

#[test]
fn el_fallo_del_motor_se_registra_sin_el_texto_leido() {
    let root = env::temp_dir().join(format!("syon-engine-tts-redact-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(paths.settings_file(), "[tts]\nenabled = true\n").unwrap();

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let tts = engine.tts().expect("la voz está activada");
    tts.speak("frase-privada-del-chat").unwrap();

    // Espera a que el trabajador registre el fallo de la frase.
    let deadline = Instant::now() + Duration::from_secs(10);
    let log = loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains("el motor de voz no está disponible") || Instant::now() > deadline {
            break log;
        }
        thread::sleep(Duration::from_millis(20));
    };
    drop(engine);

    assert!(log.contains("el motor de voz no está disponible"), "{log}");
    assert!(!log.contains("frase-privada-del-chat"), "{log}");
    let _ = fs::remove_dir_all(&root);
}
