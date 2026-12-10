//! `Engine::list_platform_rewards` entrega las recompensas de puntos del catálogo registrado para la plataforma
//! y, si no hay ninguno (plataforma apagada o sin sesión), avisa enseguida con `CatalogError::NotAvailable`. Vive
//! en su propio binario porque `Engine::start` instala el registro global del proceso. No usa la red.

use std::{env, fs, sync::Arc, sync::mpsc, time::Duration};
use syon_app::{CatalogError, CatalogFuture, PlatformReward, RewardCatalog};
use syon_domain::Platform;
use syon_engine::{AppPaths, Engine};

struct FakeKick;

impl RewardCatalog for FakeKick {
    fn platform(&self) -> Platform {
        Platform::Kick
    }

    fn list<'a>(&'a self) -> CatalogFuture<'a> {
        Box::pin(async {
            Ok(vec![
                PlatformReward {
                    id: "1".to_owned(),
                    title: "Baile".to_owned(),
                    cost: Some(500),
                    enabled: true,
                    description: String::new(),
                    color: String::new(),
                    requires_input: false,
                    editable: true,
                },
                PlatformReward {
                    id: "2".to_owned(),
                    title: "Risa".to_owned(),
                    cost: None,
                    enabled: false,
                    description: String::new(),
                    color: String::new(),
                    requires_input: false,
                    editable: true,
                },
            ])
        })
    }
}

fn ask(engine: &Engine, platform: Platform) -> Result<Vec<PlatformReward>, CatalogError> {
    let (tx, rx) = mpsc::channel();
    engine.list_platform_rewards(platform, move |result| {
        tx.send(result).unwrap();
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap()
}

#[test]
fn el_engine_lista_las_recompensas_de_la_plataforma_registrada() {
    let root = env::temp_dir().join(format!("syon-engine-catalog-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(paths.settings_file(), "[overlay]\nenabled = false\n").unwrap();

    let mut engine = Engine::start(paths.clone(), "1.2.3").unwrap();
    assert_eq!(
        ask(&engine, Platform::Kick),
        Err(CatalogError::NotAvailable),
        "sin catálogo registrado"
    );

    engine.add_reward_catalog(Arc::new(FakeKick));
    let rewards = ask(&engine, Platform::Kick).unwrap();
    let titles: Vec<&str> = rewards.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Baile", "Risa"]);
    assert_eq!(
        ask(&engine, Platform::Twitch),
        Err(CatalogError::NotAvailable),
        "cada plataforma tiene su catálogo"
    );

    // El registro del proceso escribe la hora local con desplazamiento, no UTC con «Z».
    let log = fs::read_to_string(paths.log_file()).unwrap();
    let first = log.lines().next().unwrap();
    let stamp = first.split(' ').next().unwrap();
    assert_eq!(stamp.len(), 29, "{first}");
    assert!(!stamp.ends_with('Z'), "{first}");
    assert!(matches!(stamp.as_bytes()[23], b'+' | b'-'), "{first}");
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
