//! `Engine::start_reward_catalogs` prepara solo el catálogo de recompensas de cada plataforma, a partir de la
//! sesión guardada y sin abrir nunca el navegador (P56). Vive en su propio binario porque `Engine::start`
//! instala el registro global del proceso. No usa la red: una sesión vigente no la toca y sin sesión no se
//! llega a ella.

use std::{env, fs, sync::mpsc, time::Duration};
use syon_app::{CatalogError, CredentialStore, Credentials};
use syon_domain::{Platform, Timestamp};
use syon_engine::{
    AppCredentials, AppPaths, CatalogStart, CatalogStartError, Engine, PlatformCredentials,
};
use syon_platform_kick::DEFAULT_SCOPES as KICK_SCOPES;
use syon_storage_credentials::TomlCredentialStore;

/// Milisegundos de un año: la sesión de la prueba no vence mientras corre.
const YEAR_MS: i64 = 365 * 24 * 60 * 60 * 1000;

fn app() -> AppCredentials {
    AppCredentials {
        client_id: "cid".to_owned(),
        client_secret: "secreto-de-la-app".to_owned(),
    }
}

fn outcome(starts: &[CatalogStart], platform: Platform) -> &Result<(), CatalogStartError> {
    &starts
        .iter()
        .find(|start| start.platform == platform)
        .expect("la plataforma pedida debe estar en el resultado")
        .outcome
}

#[test]
fn prepara_el_catalogo_solo_con_sesion_guardada_y_sin_abrir_el_navegador() {
    let root = env::temp_dir().join(format!("syon-engine-catalog-start-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(paths.settings_file(), "[overlay]\nenabled = false\n").unwrap();
    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let both = [Platform::Kick, Platform::Twitch];

    // Sin las credenciales de la aplicación no hay nada que preparar.
    let starts = engine.start_reward_catalogs(&both, &PlatformCredentials::default());
    assert_eq!(
        starts
            .iter()
            .map(|start| start.platform)
            .collect::<Vec<_>>(),
        both,
        "un resultado por plataforma pedida y en el mismo orden"
    );
    for platform in both {
        assert_eq!(
            outcome(&starts, platform),
            &Err(CatalogStartError::MissingCredentials)
        );
    }

    // Con las credenciales pero sin sesión guardada: no se abre el navegador, se dice que falta la sesión.
    let credentials = PlatformCredentials {
        kick: Some(app()),
        twitch: Some(app()),
    };
    let starts = engine.start_reward_catalogs(&both, &credentials);
    for platform in both {
        assert_eq!(
            outcome(&starts, platform),
            &Err(CatalogStartError::NoSession)
        );
    }

    // Con una sesión vigente de Kick se registra su catálogo; Twitch, que sigue sin sesión, no.
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    TomlCredentialStore::new(paths.credentials_file())
        .save(
            Platform::Kick,
            &Credentials {
                access_token: "token-de-acceso".to_owned(),
                refresh_token: Some("token-de-renovacion".to_owned()),
                expires_at: Some(Timestamp::from_unix_ms(now_ms + YEAR_MS)),
                scopes: KICK_SCOPES.iter().map(|s| (*s).to_owned()).collect(),
            },
        )
        .unwrap();
    let starts = engine.start_reward_catalogs(&both, &credentials);
    assert_eq!(outcome(&starts, Platform::Kick), &Ok(()));
    assert_eq!(
        outcome(&starts, Platform::Twitch),
        &Err(CatalogStartError::NoSession)
    );

    // Lo que falló no deja un catálogo registrado: responde enseguida, sin red.
    let (tx, rx) = mpsc::channel();
    engine.list_platform_rewards(Platform::Twitch, move |result| tx.send(result).unwrap());
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(10)).unwrap(),
        Err(CatalogError::NotAvailable)
    );

    // Ni los tokens ni el secreto de la aplicación llegan al registro.
    let log = fs::read_to_string(paths.log_file()).unwrap();
    for secret in [
        "token-de-acceso",
        "token-de-renovacion",
        "secreto-de-la-app",
    ] {
        assert!(!log.contains(secret), "el registro filtra {secret}");
    }
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
