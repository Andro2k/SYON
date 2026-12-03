//! `Engine::start` arranca el servicio de recompensas con las asociaciones de `rewards.sqlite3` (diseño 008,
//! sección 5): un canje con medio llega al overlay de registro, uno sin medio o con el archivo ausente se
//! registra sin alerta, y `reload_rewards` aplica un archivo cambiado sin reiniciar. Vive en su propio
//! binario porque `Engine::start` instala el registro global del proceso. No usa la red.

use std::{
    env, fs, thread,
    time::{Duration, Instant},
};
use syon_app::{EventSink, RewardDisplay, RewardKey, RewardMapping, RewardPosition, RewardStore};
use syon_domain::{Event, EventKind, Platform, Timestamp, User};
use syon_engine::{AppPaths, Engine};
use syon_storage_sqlite::SqliteRewardStore;

fn redeemed(title: &str) -> Event {
    Event {
        platform: Platform::Kick,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::RewardRedeemed {
            user: User::new("usuario-privado-123"),
            title: title.to_owned(),
            input: Some("texto-privado-del-canje".to_owned()),
        },
    }
}

fn mapping(title: &str, media: &std::path::Path) -> RewardMapping {
    let key = RewardKey::new(Platform::Kick, title).unwrap();
    let display = RewardDisplay {
        position: RewardPosition::Random,
        ..RewardDisplay::default()
    };
    RewardMapping::new(key, media.to_path_buf(), display).unwrap()
}

/// Espera a que el registro contenga `text` y devuelve su contenido.
fn wait_for_log(paths: &AppPaths, text: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains(text) || Instant::now() > deadline {
            return log;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn el_engine_arranca_las_recompensas_con_el_archivo_y_las_recarga_bajo_demanda() {
    let root = env::temp_dir().join(format!("syon-engine-rewards-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    let media = root.join("medios");
    fs::create_dir_all(&media).unwrap();
    let existing = media.join("premio.png");
    fs::write(&existing, b"x").unwrap();
    let missing = media.join("falta.png");

    // Dos con la misma clave (gana la primera), una con el archivo ausente y una con medio.
    let store = SqliteRewardStore::new(paths.rewards_file());
    store
        .save(&[
            mapping("Premio", &existing),
            mapping("PREMIO", &missing),
            mapping("Sin archivo", &missing),
        ])
        .unwrap();

    // Esta prueba es del servicio de recompensas, que sin servidor de overlays registra cada alerta: con el
    // overlay encendido (por defecto) la alerta iría a las pantallas y no al registro.
    fs::write(paths.settings_file(), "[overlay]\nenabled = false\n").unwrap();
    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    engine.bus().publish(redeemed("Premio"));
    engine.bus().publish(redeemed("Sin archivo"));
    engine.bus().publish(redeemed("Otra"));
    let log = wait_for_log(&paths, "sin asociación para \"Otra\"");
    assert!(
        log.contains("recompensas: 2 asociaciones cargadas, 1 descartadas"),
        "{log}"
    );
    assert!(
        log.contains("\"PREMIO\" de Kick está repetida; gana la primera"),
        "{log}"
    );
    assert!(
        log.contains("recompensas: alerta \"Premio\" (Image)"),
        "{log}"
    );
    assert!(
        log.contains("recompensas: el archivo de \"Sin archivo\" no existe"),
        "{log}"
    );

    // Otro proceso cambia el archivo; el engine lo aplica al recargar.
    store.save(&[mapping("Nuevo", &existing)]).unwrap();
    engine.reload_rewards();
    engine.bus().publish(redeemed("Premio"));
    engine.bus().publish(redeemed("Nuevo"));
    let log = wait_for_log(&paths, "recompensas: alerta \"Nuevo\" (Image)");
    drop(engine);
    assert!(
        log.contains("recompensas: alerta \"Nuevo\" (Image)"),
        "{log}"
    );
    assert!(log.contains("sin asociación para \"Premio\""), "{log}");

    // Ni el usuario ni el texto del canje llegan al registro de las recompensas.
    assert!(!log.contains("usuario-privado-123"), "{log}");
    assert!(!log.contains("texto-privado-del-canje"), "{log}");
    let _ = fs::remove_dir_all(&root);
}
