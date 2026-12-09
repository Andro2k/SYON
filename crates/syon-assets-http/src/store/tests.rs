use super::*;
use crate::test_support::{FakeServer, Reply};
use std::fs as std_fs;
use tempdir_like::TempDir;

/// Carpeta temporal que se borra al soltarla, sin añadir una dependencia solo para esto.
mod tempdir_like {
    use std::{
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    pub(super) struct TempDir(PathBuf);

    impl TempDir {
        pub(super) fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "syon-assets-http-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).expect("se puede crear la carpeta temporal");
            Self(path)
        }

        pub(super) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-resto-de-la-imagen-";
const GIF: &[u8] = b"GIF89a-resto-de-la-imagen-";

fn emote(platform: Platform, id: &str) -> EmoteImage {
    EmoteImage::new(platform, id).expect("identificador válido")
}

fn store_for(dir: &TempDir, server: &FakeServer) -> HttpImageStore {
    let mut store = HttpImageStore::new(dir.path()).expect("el cliente se construye");
    store.origin = Some(server.url());
    store
}

fn files_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = std_fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn descarga_guarda_y_devuelve_la_ruta() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(PNG)]).await;
    let store = store_for(&dir, &server);

    let path = store.fetch(&emote(Platform::Twitch, "25")).await.unwrap();

    assert_eq!(path, dir.path().join("images/twitch/25.png"));
    assert_eq!(std_fs::read(&path).unwrap(), PNG);
    assert_eq!(server.paths(), ["/twitch/25"]);
}

#[tokio::test]
async fn la_segunda_peticion_sale_de_la_cache() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(PNG)]).await;
    let store = store_for(&dir, &server);
    let emote = emote(Platform::Kick, "37226");

    let first = store.fetch(&emote).await.unwrap();
    let second = store.fetch(&emote).await.unwrap();

    assert_eq!(first, second);
    assert_eq!(server.paths().len(), 1);
}

#[tokio::test]
async fn la_cache_sobrevive_a_un_almacen_nuevo() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(GIF)]).await;
    let emote = emote(Platform::Twitch, "7");
    let first = store_for(&dir, &server).fetch(&emote).await.unwrap();

    let restarted = store_for(&dir, &server);
    let again = restarted.fetch(&emote).await.unwrap();

    assert_eq!(first, again);
    assert_eq!(server.paths().len(), 1);
}

#[tokio::test]
async fn la_extension_sale_de_los_bytes_y_no_de_la_direccion() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(GIF)]).await;

    let path = store_for(&dir, &server)
        .fetch(&emote(Platform::Kick, "1"))
        .await
        .unwrap();

    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("gif"));
}

#[tokio::test]
async fn cada_plataforma_tiene_su_carpeta() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(PNG)]).await;
    let store = store_for(&dir, &server);

    let twitch = store.fetch(&emote(Platform::Twitch, "25")).await.unwrap();
    let kick = store.fetch(&emote(Platform::Kick, "25")).await.unwrap();

    assert_ne!(twitch, kick);
    assert_eq!(server.paths(), ["/twitch/25", "/kick/25"]);
}

#[tokio::test]
async fn lo_que_no_es_una_imagen_no_se_guarda() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(b"<html>hola</html>")]).await;

    let result = store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await;

    assert_eq!(result, Err(ImageError::NotAnImage));
    assert!(files_in(&dir.path().join("images/twitch")).is_empty());
}

#[tokio::test]
async fn un_estado_de_error_no_se_guarda() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::status(404)]).await;

    let result = store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await;

    assert_eq!(result, Err(ImageError::Rejected(404)));
    assert!(files_in(&dir.path().join("images/twitch")).is_empty());
}

#[tokio::test]
async fn una_imagen_que_anuncia_demasiado_peso_se_rechaza() {
    let dir = TempDir::new();
    let mut body = PNG.to_vec();
    body.resize(MAX_IMAGE_BYTES + 1, 0);
    let server = FakeServer::start(vec![Reply::ok(&body)]).await;

    let result = store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await;

    assert_eq!(result, Err(ImageError::TooLarge));
    assert!(files_in(&dir.path().join("images/twitch")).is_empty());
}

#[tokio::test]
async fn una_imagen_sin_longitud_anunciada_tambien_tiene_tope() {
    let dir = TempDir::new();
    let mut body = PNG.to_vec();
    body.resize(MAX_IMAGE_BYTES + 1, 0);
    let server = FakeServer::start(vec![Reply::ok(&body).without_length()]).await;

    let result = store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await;

    assert_eq!(result, Err(ImageError::TooLarge));
}

#[tokio::test]
async fn una_imagen_justo_en_el_tope_se_guarda() {
    let dir = TempDir::new();
    let mut body = PNG.to_vec();
    body.resize(MAX_IMAGE_BYTES, 0);
    let server = FakeServer::start(vec![Reply::ok(&body)]).await;

    let path = store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await
        .unwrap();

    assert_eq!(
        std_fs::metadata(path).unwrap().len(),
        MAX_IMAGE_BYTES as u64
    );
}

#[tokio::test]
async fn no_quedan_archivos_temporales() {
    let dir = TempDir::new();
    let server = FakeServer::start(vec![Reply::ok(PNG)]).await;

    store_for(&dir, &server)
        .fetch(&emote(Platform::Twitch, "25"))
        .await
        .unwrap();

    assert_eq!(files_in(&dir.path().join("images/twitch")), ["25.png"]);
}

#[tokio::test]
async fn sin_servidor_no_se_pudo_descargar() {
    let dir = TempDir::new();
    // Se reserva un puerto y se suelta: nadie escucha en él.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let mut store = HttpImageStore::new(dir.path()).unwrap();
    store.origin = Some(format!("http://{addr}"));

    let result = store.fetch(&emote(Platform::Twitch, "25")).await;

    assert!(
        matches!(result, Err(ImageError::Unreachable(_))),
        "{result:?}"
    );
}

#[test]
fn sin_origen_de_prueba_la_direccion_es_la_del_cdn() {
    let dir = TempDir::new();
    let store = HttpImageStore::new(dir.path()).unwrap();
    let emote = emote(Platform::Kick, "37226");
    assert_eq!(
        store.url_for(&emote),
        "https://files.kick.com/emotes/37226/fullsize"
    );
}
