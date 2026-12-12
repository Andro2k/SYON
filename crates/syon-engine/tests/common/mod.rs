//! Utilidades de las pruebas del overlay: un cliente HTTP y un cliente WebSocket mínimos sobre `TcpStream`
//! (sin dependencias de prueba) y los ajustes de un engine con el overlay en un puerto libre.

#![allow(dead_code)]

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    time::{Duration, Instant},
};
use syon_engine::AppPaths;
use syon_storage_credentials::TomlCredentialStore;

/// Un puerto libre de loopback: se abre y se suelta.
pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Escribe `settings.toml` con el overlay en `port` (y apagado si `enabled` es falso).
pub fn write_overlay_settings(paths: &AppPaths, enabled: bool, port: u16) {
    fs::create_dir_all(paths.config_dir()).unwrap();
    fs::write(
        paths.settings_file(),
        format!("[overlay]\nenabled = {enabled}\nport = {port}\n"),
    )
    .unwrap();
}

/// Token que el engine guardó en `credentials.toml`.
pub fn read_token(paths: &AppPaths) -> String {
    TomlCredentialStore::new(paths.credentials_file())
        .overlay_token()
        .unwrap()
        .unwrap()
}

/// `GET` con `Host` y token correctos; devuelve la respuesta entera (cabeceras y cuerpo).
pub fn http_get(addr: SocketAddr, path_and_query: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        addr.port()
    )
    .unwrap();
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    response
}

pub fn status_line(response: &[u8]) -> String {
    String::from_utf8_lossy(response)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

pub fn body(response: &[u8]) -> &[u8] {
    let start = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(response.len(), |i| i + 4);
    &response[start..]
}

/// Abre un WebSocket de lectura al tema y espera el `101`.
pub fn ws_connect(addr: SocketAddr, topic: &str, token: &str) -> TcpStream {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET /ws?topic={topic}&token={token} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\n\
         Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
        addr.port()
    )
    .unwrap();
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    assert!(status_line(&head).contains("101"), "{}", status_line(&head));
    stream
}

/// Lee la siguiente trama de texto (las del servidor no llevan máscara); salta `ping` y `pong`.
pub fn ws_read_text(stream: &mut TcpStream) -> String {
    loop {
        let mut header = [0_u8; 2];
        stream.read_exact(&mut header).unwrap();
        let opcode = header[0] & 0x0f;
        let mut length = u64::from(header[1] & 0x7f);
        if length == 126 {
            let mut extra = [0_u8; 2];
            stream.read_exact(&mut extra).unwrap();
            length = u64::from(u16::from_be_bytes(extra));
        } else if length == 127 {
            let mut extra = [0_u8; 8];
            stream.read_exact(&mut extra).unwrap();
            length = u64::from_be_bytes(extra);
        }
        let mut payload = vec![0_u8; usize::try_from(length).unwrap()];
        stream.read_exact(&mut payload).unwrap();
        if opcode == 1 {
            return String::from_utf8(payload).unwrap();
        }
    }
}

/// Espera a que el registro contenga `text` y devuelve su contenido.
pub fn wait_for_log(paths: &AppPaths, text: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let log = fs::read_to_string(paths.log_file()).unwrap_or_default();
        if log.contains(text) || Instant::now() > deadline {
            return log;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Raíz temporal única y vacía para un engine de prueba.
pub fn fresh_root(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("syon-engine-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    root
}

pub fn exists(path: &Path) -> bool {
    path.exists()
}
