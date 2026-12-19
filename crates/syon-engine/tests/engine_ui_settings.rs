//! Guardar las preferencias de la interfaz: se escribe `[ui]`, se conserva el resto del archivo y los ajustes activos
//! se recargan; y no se escribe nada si el archivo tiene una sección inválida. Vive en su propio binario, con un único
//! engine, porque `Engine::start` instala el registro global del proceso. Lee `SYON_LOG` del entorno, que no debe estar
//! definida al ejecutar las pruebas.

use std::{env, fs};
use syon_app::UiSettings;
use syon_domain::Platform;
use syon_engine::{AppPaths, Engine};

#[test]
fn save_ui_escribe_la_seccion_ui_conserva_el_resto_y_no_pisa_un_archivo_invalido() {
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

    // Con un archivo válido: escribe `[ui]`, conserva `[logging]` y recarga los ajustes activos.
    let ui = UiSettings {
        theme: "Catppuccin Mocha".to_owned(),
        language: "es".to_owned(),
        keep_in_background: true,
        check_updates: false,
        auto_install_updates: true,
        onboarding_done: true,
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

    // Conectar y desconectar una plataforma guardan `enabled` y, en Kick, el canal sin espacios.
    let warnings = engine
        .save_platform(Platform::Kick, true, Some("  micanal "))
        .unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(engine.settings().kick.enabled);
    assert_eq!(engine.settings().kick.channel, "micanal");
    engine
        .save_platform(Platform::Kick, false, Some("   "))
        .unwrap();
    assert!(!engine.settings().kick.enabled);
    assert_eq!(
        engine.settings().kick.channel,
        "micanal",
        "un canal en blanco no borra el guardado"
    );
    engine.save_platform(Platform::Twitch, true, None).unwrap();
    assert!(engine.settings().twitch.enabled);
    assert!(
        !engine.stop_platform(Platform::Kick),
        "no había conector que detener"
    );

    // Con una sección inválida en disco: no se guarda nada, porque guardar la cambiaría por sus valores por defecto.
    let invalid = "schema_version = 1\n\n[tts]\nqueue_size = \"muchos\"\n";
    fs::write(paths.settings_file(), invalid).unwrap();
    let error = engine.save_ui(UiSettings::default()).unwrap_err();
    assert!(error.contains("no se guardó"), "{error}");
    assert_eq!(fs::read_to_string(paths.settings_file()).unwrap(), invalid);
    assert_eq!(engine.settings().ui, ui, "los ajustes activos no cambian");
    let _ = fs::remove_dir_all(&root);
}
