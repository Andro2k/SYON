//! `Engine::reload_settings` recarga los comandos de `settings.toml` al vuelo y conserva los
//! ajustes activos si el archivo queda inválido.

use std::{env, fs};
use syon_engine::{AppPaths, Engine};

#[test]
fn reload_settings_aplica_cambios_y_protege_errores() {
    let root = env::temp_dir().join(format!("syon-engine-reload-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.settings_file().parent().unwrap()).unwrap();
    fs::write(
        paths.settings_file(),
        "[[chat.commands]]\nname = \"hola\"\nresponse = \"uno\"\n",
    )
    .unwrap();

    let mut engine = Engine::start(paths.clone(), "0.1.0-test").unwrap();
    assert_eq!(engine.settings().chat.commands.len(), 1);
    assert_eq!(engine.settings().chat.commands[0].response, "uno");

    fs::write(
        paths.settings_file(),
        "[[chat.commands]]\nname = \"hola\"\nresponse = \"dos\"\n",
    )
    .unwrap();
    assert_eq!(engine.reload_settings(), Ok(Vec::new()));
    assert_eq!(engine.settings().chat.commands[0].response, "dos");

    fs::write(paths.settings_file(), "esto no es toml [").unwrap();
    assert!(engine.reload_settings().is_err());
    assert_eq!(engine.settings().chat.commands[0].response, "dos");

    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
