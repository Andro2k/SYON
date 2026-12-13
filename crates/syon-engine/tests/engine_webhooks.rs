//! Webhooks salientes de punta a punta: `Engine::start` lee `webhooks.toml`, un evento publicado en
//! el bus llega por HTTP a un servidor local con sus cabeceras y su firma, `reload_webhooks` cambia
//! los destinos sin parar el servicio y un archivo ilegible se avisa sin perder los destinos
//! actuales. `Engine::start` instala el registro y el hook de pánico del proceso, así que este
//! archivo tiene una sola prueba y su propio binario.

use std::{
    collections::HashMap,
    env, fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use syon_app::EventSink;
use syon_domain::{Event, EventKind, Platform, Timestamp, User};
use syon_engine::{AppPaths, Engine};

const TOKEN: &str = "TOKEN-DEL-TEST-123";
const SECRET: &str = "secreto-del-test-123";

struct Request {
    line: String,
    headers: HashMap<String, String>,
    body: String,
}

/// Servidor local que responde 204 a todo y pasa cada petición a la prueba.
fn serve() -> (SocketAddr, mpsc::Receiver<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            thread::spawn(move || {
                if let Some(request) = read_request(&stream) {
                    let _ = tx.send(request);
                }
                let mut stream = stream;
                let _ = stream.write_all(
                    b"HTTP/1.1 204 No Content\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                );
            });
        }
    });
    (addr, rx)
}

fn read_request(mut stream: &TcpStream) -> Option<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        if let Some(position) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break position + 4;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let line = lines.next()?.to_owned();
    let headers: HashMap<String, String> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let length = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    while buffer.len() < header_end + length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    Some(Request {
        line,
        headers,
        body: String::from_utf8_lossy(&buffer[header_end..header_end + length]).into_owned(),
    })
}

fn webhooks_toml(addr: SocketAddr, event: &str, secret: bool) -> String {
    let secret = if secret {
        format!("secret = \"{SECRET}\"\n")
    } else {
        String::new()
    };
    format!(
        "[[webhook]]\nid = \"e-{event}\"\nname = \"Destino {event}\"\nurl = \"http://{addr}/hook?token={TOKEN}\"\nevents = [\"{event}\"]\nplatforms = [\"kick\"]\n{secret}"
    )
}

fn publish(engine: &Engine, kind: EventKind) {
    engine.bus().publish(Event {
        platform: Platform::Kick,
        received_at: Timestamp::from_unix_ms(1_764_890_000_000),
        kind,
    });
}

fn reward() -> EventKind {
    EventKind::RewardRedeemed {
        user: User::new("ana"),
        title: "Hidratarse".to_owned(),
        input: None,
    }
}

fn follow() -> EventKind {
    EventKind::Followed {
        user: User::new("bob"),
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn un_evento_del_bus_llega_al_destino_y_los_destinos_se_recargan_en_caliente() {
    let root = env::temp_dir().join(format!("syon-engine-webhooks-{}", std::process::id()));
    let paths = AppPaths::under(&root);
    fs::create_dir_all(paths.config_dir()).unwrap();
    let (addr, requests) = serve();
    fs::write(paths.webhooks_file(), webhooks_toml(addr, "reward", true)).unwrap();

    let engine = match Engine::start(paths.clone(), "9.9.9") {
        Ok(engine) => engine,
        Err(error) => panic!("el engine debía arrancar: {error}"),
    };

    // Arranca con los destinos de webhooks.toml y entrega el evento que piden.
    publish(&engine, follow());
    publish(&engine, reward());
    let request = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("el canje debía llegar al destino");
    assert!(
        request
            .line
            .starts_with(&format!("POST /hook?token={TOKEN} ")),
        "{}",
        request.line
    );
    assert_eq!(request.headers["content-type"], "application/json");
    assert_eq!(request.headers["user-agent"], "SYON-Webhooks/1");
    assert_eq!(request.headers["x-syon-event-id"].len(), 32);
    assert_eq!(request.headers["x-syon-timestamp"], "1764890000000");
    let signature = &request.headers["x-syon-signature-256"];
    assert_eq!(signature.len(), 64, "{signature}");
    assert!(signature.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(
        request.body.contains("\"type\":\"reward\""),
        "{}",
        request.body
    );
    assert!(request.body.contains("\"title\":\"Hidratarse\""));
    assert!(wait_for(|| engine.webhook_stats().unwrap().delivered == 1));
    // El seguidor no lo pidió: no llega nada más.
    assert!(requests.recv_timeout(Duration::from_millis(300)).is_err());

    // Recarga en caliente: el destino nuevo recibe seguidores y el anterior ya no recibe canjes.
    fs::write(paths.webhooks_file(), webhooks_toml(addr, "follow", false)).unwrap();
    assert_eq!(engine.reload_webhooks().unwrap(), 1);
    publish(&engine, reward());
    publish(&engine, follow());
    let request = requests
        .recv_timeout(Duration::from_secs(5))
        .expect("el seguidor debía llegar al destino nuevo");
    assert!(
        request.body.contains("\"type\":\"follow\""),
        "{}",
        request.body
    );
    assert!(!request.headers.contains_key("x-syon-signature-256"));
    assert!(requests.recv_timeout(Duration::from_millis(300)).is_err());

    // Un archivo ilegible es un error y los destinos actuales se conservan.
    fs::write(paths.webhooks_file(), "esto no es [[toml").unwrap();
    assert!(engine.reload_webhooks().is_err());
    publish(&engine, follow());
    assert!(requests.recv_timeout(Duration::from_secs(5)).is_ok());
    assert_eq!(
        fs::read_to_string(paths.webhooks_file()).unwrap(),
        "esto no es [[toml",
        "un archivo ilegible no se toca"
    );

    // Sin archivo, la recarga deja la lista vacía.
    fs::remove_file(paths.webhooks_file()).unwrap();
    assert_eq!(engine.reload_webhooks().unwrap(), 0);
    publish(&engine, follow());
    assert!(requests.recv_timeout(Duration::from_millis(300)).is_err());

    // El registro cuenta lo que pasó, sin la dirección ni el secreto.
    let log = fs::read_to_string(paths.log_file()).unwrap();
    assert!(
        log.contains("webhooks: 1 destinos cargados, 1 activos"),
        "{log}"
    );
    assert!(log.contains("webhooks: no se recargaron"), "{log}");
    assert!(!log.contains(TOKEN), "{log}");
    assert!(!log.contains(SECRET), "{log}");
    assert!(!log.contains(&addr.to_string()), "{log}");
    drop(engine);
    let _ = fs::remove_dir_all(&root);
}
