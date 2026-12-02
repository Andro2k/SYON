//! Medios de las recompensas: se registran por ruta canónica y se sirven solo por identificador opaco.

use axum::{
    body::{Body, Bytes},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::Response,
};
use futures_util::stream;
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Mutex,
};
use syon_app::MediaKind;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, SeekFrom},
};

/// Registros que se recuerdan; al pasar de este número se olvida el más antiguo.
pub(crate) const MAX_MEDIA_IDS: usize = 1024;

/// Tamaño de cada lectura al servir un medio.
const CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone)]
struct Entry {
    path: PathBuf,
    kind: MediaKind,
}

#[derive(Debug, Default)]
struct Inner {
    next_id: u64,
    by_id: HashMap<u64, Entry>,
    by_path: HashMap<PathBuf, u64>,
    order: VecDeque<u64>,
}

/// Registro de medios. Un `id` desconocido no existe, haya o no un archivo así en el disco.
#[derive(Debug, Default)]
pub(crate) struct MediaRegistry {
    inner: Mutex<Inner>,
}

impl MediaRegistry {
    /// Registra la ruta canónica de un medio y devuelve su identificador. `None` si el archivo no existe o
    /// su extensión no es de un tipo admitido: así nada que no sea un medio se puede publicar.
    pub(crate) fn register(&self, path: &Path) -> Option<u64> {
        let kind = MediaKind::from_path(path)?;
        let canonical = std::fs::canonicalize(path).ok()?;
        if !canonical.is_file() {
            return None;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = inner.by_path.get(&canonical).copied() {
            return Some(id);
        }
        let id = inner.next_id;
        inner.next_id += 1;
        inner.by_path.insert(canonical.clone(), id);
        inner.by_id.insert(
            id,
            Entry {
                path: canonical,
                kind,
            },
        );
        inner.order.push_back(id);
        while inner.order.len() > MAX_MEDIA_IDS {
            if let Some(old) = inner.order.pop_front()
                && let Some(entry) = inner.by_id.remove(&old)
            {
                inner.by_path.remove(&entry.path);
            }
        }
        Some(id)
    }

    /// Ruta y tipo de un `id` registrado.
    fn resolve(&self, id: u64) -> Option<Entry> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.by_id.get(&id).cloned()
    }

    /// Cuántos registros se recuerdan.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .by_id
            .len()
    }

    /// Sirve un medio registrado, con `Range` para vídeo y audio. Un `id` desconocido, un archivo que
    /// ya no está o una ruta que ya no resuelve a la registrada dan `404`.
    pub(crate) async fn serve(&self, id: &str, method: &Method, headers: &HeaderMap) -> Response {
        let Some(entry) = id.parse::<u64>().ok().and_then(|id| self.resolve(id)) else {
            return status(StatusCode::NOT_FOUND);
        };
        // La ruta se vuelve a resolver: si ahora apunta a otro archivo (un enlace cambiado), no se sirve.
        match tokio::fs::canonicalize(&entry.path).await {
            Ok(current) if current == entry.path => {}
            _ => return status(StatusCode::NOT_FOUND),
        }
        let Ok(mut file) = File::open(&entry.path).await else {
            return status(StatusCode::NOT_FOUND);
        };
        let Ok(length) = file.metadata().await.map(|m| m.len()) else {
            return status(StatusCode::NOT_FOUND);
        };
        let range = match headers.get(header::RANGE) {
            None => None,
            Some(value) => match parse_range(value, length) {
                Some(range) => Some(range),
                None => return unsatisfiable(length),
            },
        };
        let (start, end, partial) = match range {
            Some((start, end)) => (start, end, true),
            None => (0, length.saturating_sub(1), false),
        };
        let size = if length == 0 { 0 } else { end - start + 1 };

        let mut response = Response::builder()
            .status(if partial {
                StatusCode::PARTIAL_CONTENT
            } else {
                StatusCode::OK
            })
            .header(header::CONTENT_TYPE, content_type(&entry.path, entry.kind))
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, size);
        if partial {
            response = response.header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{length}"),
            );
        }
        let body = if *method == Method::HEAD || size == 0 {
            Body::empty()
        } else {
            if start > 0 && file.seek(SeekFrom::Start(start)).await.is_err() {
                return status(StatusCode::NOT_FOUND);
            }
            Body::from_stream(chunks(file, size))
        };
        response
            .body(body)
            .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
    }
}

/// Lee `remaining` bytes del archivo en trozos, sin cargarlo entero en memoria.
fn chunks(
    file: File,
    remaining: u64,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> {
    stream::unfold((file, remaining), |(mut file, remaining)| async move {
        if remaining == 0 {
            return None;
        }
        let want = usize::try_from(remaining).unwrap_or(CHUNK).min(CHUNK);
        let mut buffer = vec![0_u8; want];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(read) => {
                buffer.truncate(read);
                let left = remaining - read as u64;
                Some((Ok(Bytes::from(buffer)), (file, left)))
            }
            Err(error) => Some((Err(error), (file, 0))),
        }
    })
}

/// Interpreta `Range: bytes=…` con un solo intervalo. `None` si no es válido o no cabe en el archivo.
fn parse_range(value: &HeaderValue, length: u64) -> Option<(u64, u64)> {
    let text = value.to_str().ok()?.trim();
    let spec = text.strip_prefix("bytes=")?;
    if spec.contains(',') || length == 0 {
        return None;
    }
    let (first, last) = spec.split_once('-')?;
    let (start, end) = match (first.trim(), last.trim()) {
        ("", suffix) => {
            let suffix: u64 = suffix.parse().ok()?;
            if suffix == 0 {
                return None;
            }
            (length.saturating_sub(suffix), length - 1)
        }
        (first, "") => (first.parse().ok()?, length - 1),
        (first, last) => (
            first.parse().ok()?,
            last.parse::<u64>().ok()?.min(length - 1),
        ),
    };
    (start <= end && start < length).then_some((start, end))
}

fn unsatisfiable(length: u64) -> Response {
    Response::builder()
        .status(StatusCode::RANGE_NOT_SATISFIABLE)
        .header(header::CONTENT_RANGE, format!("bytes */{length}"))
        .header(header::CONTENT_LENGTH, 0)
        .body(Body::empty())
        .unwrap_or_else(|_| status(StatusCode::RANGE_NOT_SATISFIABLE))
}

fn status(code: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = code;
    response
}

/// `Content-Type` según la extensión; solo las de [`MediaKind`].
fn content_type(path: &Path, kind: MediaKind) -> &'static str {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "wma" => "audio/x-ms-wma",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        _ => match kind {
            MediaKind::Image => "image/*",
            MediaKind::Video => "video/*",
            MediaKind::Audio => "audio/*",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use std::{
        fs,
        sync::atomic::{AtomicU32, Ordering},
    };

    /// Carpeta temporal única que se borra al soltarla.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("syon-media-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn range(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, HeaderValue::from_str(value).unwrap());
        headers
    }

    async fn body(response: Response) -> Vec<u8> {
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec()
    }

    #[tokio::test]
    async fn unknown_id_is_404() {
        let registry = MediaRegistry::default();
        for id in ["0", "7", "abc", "-1", "18446744073709551616", ""] {
            let response = registry.serve(id, &Method::GET, &HeaderMap::new()).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{id:?}");
        }
    }

    #[tokio::test]
    async fn unregistered_path_is_never_served() {
        let dir = TempDir::new();
        let registered = dir.write("a.png", b"png");
        let secret = dir.write("secreto.txt", b"no se sirve");
        let registry = MediaRegistry::default();

        let id = registry.register(&registered).unwrap();
        // Solo se sirve lo registrado, y por su número: la ruta no es una entrada.
        assert_eq!(
            registry
                .serve(&id.to_string(), &Method::GET, &HeaderMap::new())
                .await
                .status(),
            StatusCode::OK
        );
        for bad in [
            secret.to_string_lossy().into_owned(),
            "../secreto.txt".to_owned(),
            "a.png".to_owned(),
        ] {
            assert_eq!(
                registry
                    .serve(&bad, &Method::GET, &HeaderMap::new())
                    .await
                    .status(),
                StatusCode::NOT_FOUND
            );
        }
        // Una extensión que no es de medio, o un archivo que no existe, no se registra.
        assert_eq!(registry.register(&secret), None);
        assert_eq!(registry.register(&dir.0.join("falta.png")), None);
        assert_eq!(registry.register(&dir.0), None);
    }

    #[tokio::test]
    async fn a_whole_file_is_served_with_its_type_and_length_and_head_has_no_body() {
        let dir = TempDir::new();
        let path = dir.write("v.mp4", b"0123456789");
        let registry = MediaRegistry::default();
        let id = registry.register(&path).unwrap().to_string();

        let response = registry.serve(&id, &Method::GET, &HeaderMap::new()).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "video/mp4");
        assert_eq!(response.headers()[header::CONTENT_LENGTH], "10");
        assert_eq!(response.headers()[header::ACCEPT_RANGES], "bytes");
        assert_eq!(body(response).await, b"0123456789");

        let head = registry.serve(&id, &Method::HEAD, &HeaderMap::new()).await;
        assert_eq!(head.status(), StatusCode::OK);
        assert_eq!(head.headers()[header::CONTENT_LENGTH], "10");
        assert!(body(head).await.is_empty());
    }

    #[tokio::test]
    async fn valid_range_returns_partial_content() {
        let dir = TempDir::new();
        let path = dir.write("a.mp3", b"0123456789");
        let registry = MediaRegistry::default();
        let id = registry.register(&path).unwrap().to_string();

        for (spec, expected, content_range) in [
            ("bytes=2-5", "2345", "bytes 2-5/10"),
            ("bytes=7-", "789", "bytes 7-9/10"),
            ("bytes=-3", "789", "bytes 7-9/10"),
            ("bytes=0-0", "0", "bytes 0-0/10"),
            // Un final que pasa del archivo se recorta.
            ("bytes=8-999", "89", "bytes 8-9/10"),
        ] {
            let response = registry.serve(&id, &Method::GET, &range(spec)).await;
            assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT, "{spec}");
            assert_eq!(
                response.headers()[header::CONTENT_RANGE],
                content_range,
                "{spec}"
            );
            assert_eq!(body(response).await, expected.as_bytes(), "{spec}");
        }
    }

    #[tokio::test]
    async fn invalid_range_is_rejected() {
        let dir = TempDir::new();
        let path = dir.write("a.wav", b"0123456789");
        let empty = dir.write("vacio.wav", b"");
        let registry = MediaRegistry::default();
        let id = registry.register(&path).unwrap().to_string();
        let empty_id = registry.register(&empty).unwrap().to_string();

        for spec in [
            "bytes=10-",
            "bytes=5-2",
            "bytes=0-1,3-4",
            "bytes=-0",
            "bytes=a-b",
            "items=0-1",
            "bytes=",
            "0-1",
        ] {
            let response = registry.serve(&id, &Method::GET, &range(spec)).await;
            assert_eq!(
                response.status(),
                StatusCode::RANGE_NOT_SATISFIABLE,
                "{spec}"
            );
            assert_eq!(
                response.headers()[header::CONTENT_RANGE],
                "bytes */10",
                "{spec}"
            );
        }
        // Un archivo vacío no tiene ningún intervalo posible, pero sin `Range` se sirve vacío.
        assert_eq!(
            registry
                .serve(&empty_id, &Method::GET, &range("bytes=0-0"))
                .await
                .status(),
            StatusCode::RANGE_NOT_SATISFIABLE
        );
        let whole = registry
            .serve(&empty_id, &Method::GET, &HeaderMap::new())
            .await;
        assert_eq!(whole.status(), StatusCode::OK);
        assert!(body(whole).await.is_empty());
    }

    #[tokio::test]
    async fn a_large_file_is_streamed_in_chunks_and_a_range_starts_in_the_right_place() {
        let dir = TempDir::new();
        let data: Vec<u8> = (0..(CHUNK * 2 + 123)).map(|n| (n % 251) as u8).collect();
        let path = dir.write("grande.webm", &data);
        let registry = MediaRegistry::default();
        let id = registry.register(&path).unwrap().to_string();

        let all = registry.serve(&id, &Method::GET, &HeaderMap::new()).await;
        assert_eq!(body(all).await, data);
        let start = CHUNK + 10;
        let part = registry
            .serve(&id, &Method::GET, &range(&format!("bytes={start}-")))
            .await;
        assert_eq!(body(part).await, data[start..]);
    }

    #[tokio::test]
    async fn a_path_that_now_resolves_elsewhere_is_not_served() {
        let dir = TempDir::new();
        let path = dir.write("a.png", b"uno");
        let registry = MediaRegistry::default();
        let id = registry.register(&path).unwrap().to_string();
        fs::remove_file(&path).unwrap();
        assert_eq!(
            registry
                .serve(&id, &Method::GET, &HeaderMap::new())
                .await
                .status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn registering_the_same_file_twice_reuses_its_id() {
        let dir = TempDir::new();
        let path = dir.write("a.png", b"x");
        let registry = MediaRegistry::default();
        let first = registry.register(&path).unwrap();
        assert_eq!(registry.register(&path), Some(first));
        // Una ruta con `.` da el mismo archivo canónico.
        let dotted = dir.0.join(".").join("a.png");
        assert_eq!(registry.register(&dotted), Some(first));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn media_registry_keeps_only_1024_recent_ids() {
        let dir = TempDir::new();
        let registry = MediaRegistry::default();
        let total = MAX_MEDIA_IDS + 76;
        let ids: Vec<u64> = (0..total)
            .map(|n| {
                registry
                    .register(&dir.write(&format!("m{n}.png"), b"x"))
                    .unwrap()
            })
            .collect();

        assert_eq!(registry.len(), MAX_MEDIA_IDS);
        // Los 76 más antiguos se olvidaron; los más recientes siguen.
        assert!(registry.resolve(ids[0]).is_none());
        assert!(registry.resolve(ids[75]).is_none());
        assert!(registry.resolve(ids[76]).is_some());
        assert!(registry.resolve(ids[total - 1]).is_some());
        // Un archivo olvidado se puede volver a registrar y recibe un id nuevo.
        let again = registry.register(&dir.0.join("m0.png")).unwrap();
        assert!(!ids.contains(&again));
    }
}
