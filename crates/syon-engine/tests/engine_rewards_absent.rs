//! Sin asociaciones guardadas, el engine arranca el servicio de recompensas vacío y no inventa ninguna (diseño 008, sección 6). Vive en su propio binario porque
//! `Engine::start` instala el registro global del proceso. No usa la red.

use std::{
    env, fs, thread,
    time::{Duration, Instant},
};
use syon_app::RewardStore;
use syon_engine::{AppPaths, Engine};
use syon_storage_sqlite::SqliteRewardStore;

#[test]
fn sin_archivo_no_hay_asociaciones() {
    let root = env::temp_dir().join(format!("syon-engine-rewards-none-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let log = loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains("recompensas: 0 asociaciones cargadas") || Instant::now() > deadline {
            break log;
        }
        thread::sleep(Duration::from_millis(20));
    };
    drop(engine);

    assert!(
        log.contains("recompensas: 0 asociaciones cargadas, 0 descartadas"),
        "{log}"
    );
    // La base es compartida y otro servicio puede crearla: lo que no debe haber es asociaciones.
    let load = SqliteRewardStore::new(paths.database_file())
        .load()
        .unwrap();
    assert!(load.mappings.is_empty());
    let _ = fs::remove_dir_all(&root);
}
