//! `Engine::reward_store` da acceso al `rewards.sqlite3` del engine: lo que se guarda con los casos de uso de
//! `syon-app` se lee de vuelta y `reload_rewards` lo aplica sin fallar.

use std::{env, fs};
use syon_app::{NewMapping, add_mapping, remove_mapping};
use syon_domain::Platform;
use syon_engine::{AppPaths, Engine};

#[test]
fn el_almacen_del_engine_guarda_y_devuelve_las_asociaciones() {
    let root = env::temp_dir().join(format!("syon-engine-reward-store-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = AppPaths::under(&root);
    let media = root.join("baile.mp4");
    fs::create_dir_all(&root).unwrap();
    fs::write(&media, b"x").unwrap();

    let engine = Engine::start(paths.clone(), "0.1.0-test").unwrap();
    let store = engine.reward_store();
    assert!(store.load().unwrap().mappings.is_empty());

    let added = add_mapping(
        store.as_ref(),
        NewMapping {
            platform: Platform::Twitch,
            title: "Baile".to_owned(),
            media: media.clone(),
            volume: None,
            scale: None,
            position: None,
            duration: None,
        },
    )
    .unwrap();
    assert!(!added.replaced);
    assert!(paths.rewards_file().is_file());
    engine.reload_rewards();

    let loaded = engine.reward_store().load().unwrap();
    assert_eq!(loaded.mappings.len(), 1);
    assert_eq!(loaded.mappings[0].key().title(), "Baile");

    remove_mapping(store.as_ref(), Platform::Twitch, "baile").unwrap();
    assert!(engine.reward_store().load().unwrap().mappings.is_empty());

    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
