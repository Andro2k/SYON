//! Las operaciones bloqueantes del engine (`login`) no entran en pánico si se llaman desde dentro
//! de un runtime asíncrono: devuelven un error que dice qué hacer. Vive en su propio binario porque
//! `Engine::start` instala el registro global del proceso. No usa la red.

use std::env;
use syon_domain::Platform;
use syon_engine::{AppCredentials, AppPaths, Engine, LoginError};

#[test]
fn login_dentro_de_un_runtime_devuelve_un_error_en_lugar_de_entrar_en_panico() {
    let root = env::temp_dir().join(format!("syon-engine-blocking-{}", std::process::id()));
    let engine = match Engine::start(AppPaths::under(&root), "1.2.3") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };
    let app = AppCredentials {
        client_id: "cid".to_owned(),
        client_secret: "secreto-de-la-app".to_owned(),
    };
    // Un runtime ajeno al del engine, como el de quien lo use desde una tarea asíncrona.
    let outside = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();

    for platform in [Platform::Kick, Platform::Twitch] {
        let outcome = outside.block_on(async {
            engine.login(platform, &app, |_| {
                panic!("no debía pedir un inicio de sesión")
            })
        });
        let Err(LoginError::Failed(detail)) = outcome else {
            panic!("debía fallar con un error, y fue {outcome:?}");
        };
        assert!(detail.contains("tarea asíncrona"), "{platform:?}: {detail}");
        assert!(!detail.contains("secreto-de-la-app"), "{detail}");
    }
}
