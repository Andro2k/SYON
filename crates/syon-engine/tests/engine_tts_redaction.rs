//! Ningún registro de la voz contiene el texto leído ni un secreto (diseño 006, sección 11; P26).
//!
//! Un programa falso de `sh` hace de Kokoro: escribe un secreto en `stderr` y sale con error. El
//! detalle llega al engine dentro de `TtsError::Failed`, el trabajador lo registra y el registro lo
//! pasa por el redactor. Solo en Unix: en Windows no hay `sh` y el contraste lo hace el autor.

#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    thread,
    time::{Duration, Instant},
};
use syon_engine::{AppPaths, Engine};

#[test]
fn el_fallo_del_motor_se_registra_sin_el_secreto_de_stderr_ni_el_texto_leido() {
    let root = env::temp_dir().join(format!("syon-engine-tts-redact-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();

    // Una carpeta de modelo con los tres archivos que el adaptador exige, vacíos.
    let model = root.join("modelo");
    fs::create_dir_all(&model).unwrap();
    for file in ["model.onnx", "voices.bin", "tokens.txt"] {
        fs::write(model.join(file), b"").unwrap();
    }
    // El programa falso falla con un secreto en `stderr`.
    let program = root.join("kokoro-falso.sh");
    fs::write(
        &program,
        "#!/bin/sh\necho 'no se pudo cargar: access_token=SECRETO-12345' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        paths.settings_file(),
        format!(
            "[tts]\nenabled = true\n\n[tts.kokoro]\nexecutable = '{}'\nmodel_dir = '{}'\n",
            program.display(),
            model.display()
        ),
    )
    .unwrap();

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let tts = engine.tts().expect("la voz está activada");
    tts.speak("frase-privada-del-chat").unwrap();

    // Espera a que el trabajador registre el fallo.
    let deadline = Instant::now() + Duration::from_secs(10);
    let log = loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains("no se pudo sintetizar la voz") || Instant::now() > deadline {
            break log;
        }
        thread::sleep(Duration::from_millis(20));
    };
    drop(engine);

    assert!(log.contains("no se pudo sintetizar la voz"), "{log}");
    assert!(log.contains("[REDACTADO]"), "{log}");
    assert!(!log.contains("SECRETO-12345"), "{log}");
    assert!(!log.contains("frase-privada-del-chat"), "{log}");
    let _ = fs::remove_dir_all(&root);
}
