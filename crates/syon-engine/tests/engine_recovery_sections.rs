//! Arranque del engine con una sección inválida en `settings.toml` (P18). `Engine::start` instala
//! el registro del proceso, así que este archivo tiene una sola prueba y su propio binario.

use std::{env, fs};
use syon_app::Settings;
use syon_engine::{AppPaths, Engine};

#[test]
fn una_seccion_invalida_se_descarta_y_el_resto_de_los_ajustes_se_conserva() {
    let root = env::temp_dir().join(format!("syon-engine-sections-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    let original =
        "[logging]\nlevel = \"debug\"\n\n[kick]\nchannel = \"ana\"\n\n[tts]\nqueue_size = 500\n";
    fs::write(paths.settings_file(), original).unwrap();

    let engine = match Engine::start(paths.clone(), "9.9.9") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };

    // `[tts]` usa sus valores por defecto; lo demás se conserva.
    assert_eq!(engine.settings().tts, Settings::default().tts);
    assert_eq!(engine.settings().kick.channel, "ana");
    assert_eq!(engine.settings().logging.level, syon_app::LogLevel::Debug);

    // El archivo sigue en su sitio con su contenido y hay una copia idéntica.
    assert_eq!(fs::read_to_string(paths.settings_file()).unwrap(), original);
    let copia = paths.config_dir().join("settings.toml.invalid");
    assert_eq!(fs::read_to_string(copia).unwrap(), original);

    // El registro deja constancia de la sección descartada y de dónde quedó la copia.
    let log = fs::read_to_string(paths.log_file()).unwrap();
    assert!(log.contains("WARN"), "{log}");
    assert!(log.contains("sección [tts] descartada"), "{log}");
    assert!(log.contains("tts.queue_size"), "{log}");
    assert!(
        log.contains("el archivo original quedó copiado en"),
        "{log}"
    );
    assert!(log.contains("engine: listo"), "{log}");
    let _ = fs::remove_dir_all(&root);
}
