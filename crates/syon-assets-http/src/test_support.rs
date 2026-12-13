//! Servidor HTTP local de prueba: responde según una lista fija y anota las rutas que le piden.

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// Cómo responde el servidor a una petición.
#[derive(Clone)]
pub(crate) struct Reply {
    status: u16,
    body: Vec<u8>,
    send_length: bool,
}

impl Reply {
    /// `200` con `body`.
    pub(crate) fn ok(body: &[u8]) -> Self {
        Self {
            status: 200,
            body: body.to_vec(),
            send_length: true,
        }
    }

    /// Solo el estado, sin cuerpo.
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            body: Vec::new(),
            send_length: true,
        }
    }

    /// No anuncia `content-length`: el cuerpo termina al cerrar la conexión.
    pub(crate) fn without_length(mut self) -> Self {
        self.send_length = false;
        self
    }
}

/// El servidor en marcha. Contesta con las respuestas por orden y repite la última.
pub(crate) struct FakeServer {
    addr: SocketAddr,
    paths: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Rutas pedidas hasta ahora, en orden.
    pub(crate) fn paths(&self) -> Vec<String> {
        self.paths.lock().unwrap().clone()
    }

    pub(crate) async fn start(replies: Vec<Reply>) -> Self {
        assert!(!replies.is_empty());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let replies = Arc::new(replies);
        let served = Arc::new(AtomicUsize::new(0));
        let log = Arc::clone(&paths);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (log, replies, served) =
                    (Arc::clone(&log), Arc::clone(&replies), Arc::clone(&served));
                tokio::spawn(async move {
                    let mut buffer = Vec::new();
                    let mut chunk = [0_u8; 1024];
                    while !buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                        match stream.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => buffer.extend_from_slice(&chunk[..read]),
                        }
                    }
                    let head = String::from_utf8_lossy(&buffer).into_owned();
                    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
                    let index = served.fetch_add(1, Ordering::SeqCst);
                    log.lock().unwrap().push(path);
                    let reply = &replies[index.min(replies.len() - 1)];
                    let mut text = format!("HTTP/1.1 {} X\r\nconnection: close\r\n", reply.status);
                    if reply.send_length {
                        text.push_str(&format!("content-length: {}\r\n", reply.body.len()));
                    }
                    text.push_str("\r\n");
                    let _ = stream.write_all(text.as_bytes()).await;
                    let _ = stream.write_all(&reply.body).await;
                    let _ = stream.shutdown().await;
                });
            }
        });
        Self { addr, paths }
    }
}

/// Carpeta temporal que se borra al soltarla, sin añadir una dependencia solo para esto.
pub(crate) struct TempDir(std::path::PathBuf);

impl TempDir {
    /// Crea una carpeta nueva y vacía en la carpeta temporal del sistema.
    pub(crate) fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "syon-assets-http-covers-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("se puede crear la carpeta temporal");
        Self(path)
    }

    /// Ruta de la carpeta.
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
