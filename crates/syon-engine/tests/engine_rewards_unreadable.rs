//! Un `rewards.sqlite3` ilegible no impide arrancar el engine: se avisa en el registro, el servicio arranca sin
//! asociaciones y el archivo no se toca (diseño 008, sección 6). Vive en su propio binario porque
//! `Engine::start` instala el registro global del proceso. No usa la red.

use std::{
    env, fs, thread,
    time::{Duration, Instant},
};
use syon_app::EventSink;
use syon_domain::{Event, EventKind, Platform, Timestamp, User};
use syon_engine::{AppPaths, Engine};

#[test]
fn con_el_archivo_ilegible_el_engine_arranca_sin_asociaciones_y_no_lo_toca() {
    let root = env::temp_dir().join(format!("syon-engine-rewards-bad-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::create_dir_all(paths.data_dir()).unwrap();
    let content = b"esto no es SQLite, es texto suelto que no debe perderse".to_vec();
    fs::write(paths.rewards_file(), &content).unwrap();

    let engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    engine.bus().publish(Event {
        platform: Platform::Twitch,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::RewardRedeemed {
            user: User::new("alguien"),
            title: "Premio".to_owned(),
            input: None,
        },
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let log = loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains("sin asociación para \"Premio\"") || Instant::now() > deadline {
            break log;
        }
        thread::sleep(Duration::from_millis(20));
    };
    drop(engine);

    assert!(
        log.contains("recompensas: no se pudieron cargar, se arranca sin asociaciones"),
        "{log}"
    );
    assert!(log.contains("sin asociación para \"Premio\""), "{log}");
    assert!(!log.contains("texto suelto"), "{log}");
    assert_eq!(fs::read(paths.rewards_file()).unwrap(), content);
    let _ = fs::remove_dir_all(&root);
}
