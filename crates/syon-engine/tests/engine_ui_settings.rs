//! Guardar las preferencias de la interfaz: se escribe `[ui]`, se conserva el resto del archivo y los ajustes activos
//! se recargan. Vive en su propio binario porque `Engine::start` instala el registro global del proceso. Lee
//! `SYON_LOG` del entorno, que no debe estar definida al ejecutar las pruebas.

use std::{env, fs};
use syon_app::UiSettings;
use syon_engine::{AppPaths, Engine};

#[test]
fn save_ui_escribe_la_seccion_ui_conserva_el_resto_y_recarga() {
    let root = env::temp_dir().join(format!("syon-engine-ui-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(
        paths.settings_file(),
        "schema_version = 1\n\n[logging]\nlevel = \"debug\"\n",
    )
    .unwrap();
    let mut engine = match Engine::start(paths.clone(), "1.2.3") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };
    assert_eq!(engine.settings().ui, UiSettings::default());

    let ui = UiSettings {
        theme: "Catppuccin Mocha".to_owned(),
        language: "es".to_owned(),
        keep_in_background: true,
    };
    let warnings = engine.save_ui(ui.clone()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");

    assert_eq!(engine.settings().ui, ui);
    let text = fs::read_to_string(paths.settings_file()).unwrap();
    assert!(text.contains("[ui]"), "{text}");
    assert!(text.contains("Catppuccin Mocha"), "{text}");
    assert!(
        text.contains("level = \"debug\""),
        "se conserva [logging]: {text}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn save_ui_no_escribe_si_el_archivo_tiene_una_seccion_invalida() {
    let root = env::temp_dir().join(format!("syon-engine-ui-bad-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    let text = "schema_version = 1\n\n[tts]\nqueue_size = \"muchos\"\n";
    fs::write(paths.settings_file(), text).unwrap();
    let mut engine = match Engine::start(paths.clone(), "1.2.3") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };

    let error = engine.save_ui(UiSettings::default()).unwrap_err();
    assert!(error.contains("no se guardó"), "{error}");
    assert_eq!(fs::read_to_string(paths.settings_file()).unwrap(), text);
    let _ = fs::remove_dir_all(&root);
}
