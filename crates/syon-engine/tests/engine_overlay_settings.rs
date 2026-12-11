//! Guardar la sección `[overlay]` desde la interfaz: se escriben los widgets, se conserva el resto del archivo y los
//! ajustes activos se recargan; un valor fuera de rango no se escribe. Vive en su propio binario, con un único engine,
//! porque `Engine::start` instala el registro global del proceso. Lee `SYON_LOG` del entorno, que no debe estar definida
//! al ejecutar las pruebas.

use std::{env, fs};
use syon_app::{OverlayTheme, Widget};
use syon_engine::{AppPaths, Engine};

#[test]
fn save_overlay_escribe_los_widgets_conserva_el_resto_y_rechaza_lo_invalido() {
    let root = env::temp_dir().join(format!("syon-engine-overlay-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    // Sin servidor, para no ocupar el puerto 8090 mientras corren otras pruebas.
    fs::write(
        paths.settings_file(),
        "schema_version = 1\n\n[logging]\nlevel = \"debug\"\n\n[overlay]\nenabled = false\n",
    )
    .unwrap();
    let mut engine = match Engine::start(paths.clone(), "1.2.3") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };

    let mut overlay = engine.settings().overlay.clone();
    overlay.widgets.enabled = vec![Widget::Deaths, Widget::Clock];
    overlay.widgets.death_command = "muertes".to_owned();
    overlay.widgets.combo.min_combo = 7;
    overlay.appearance.theme = OverlayTheme::Light;
    let warnings = engine.save_overlay(overlay.clone()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(engine.settings().overlay, overlay);
    let text = fs::read_to_string(paths.settings_file()).unwrap();
    assert!(text.contains("muertes"), "{text}");
    assert!(
        text.contains("level = \"debug\""),
        "se conserva [logging]: {text}"
    );

    // Un combo de 1 queda fuera del rango (2 a 100): no se escribe y los ajustes activos no cambian.
    let before = fs::read_to_string(paths.settings_file()).unwrap();
    let mut invalid = overlay.clone();
    invalid.widgets.combo.min_combo = 1;
    assert!(engine.save_overlay(invalid).is_err());
    assert_eq!(fs::read_to_string(paths.settings_file()).unwrap(), before);
    assert_eq!(engine.settings().overlay, overlay);
    let _ = fs::remove_dir_all(&root);
}
