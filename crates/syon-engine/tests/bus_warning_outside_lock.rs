//! El aviso de un consumidor saturado se escribe en el log con el cerrojo del bus ya suelto: un
//! `log` que a su vez usa el bus (aquí, suscribiéndose) no lo bloquea. Vive en su propio binario
//! porque instala el registro global del proceso. No usa la red.

use std::{
    sync::{Mutex, OnceLock, mpsc},
    thread,
    time::Duration,
};
use syon_app::EventSink;
use syon_domain::{Event, EventKind, Platform, Timestamp};
use syon_engine::EventBus;

static BUS: OnceLock<EventBus> = OnceLock::new();
static AVISOS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Registro que, al recibir el aviso, toca el cerrojo de escritura del bus, como haría uno que
/// tardara o reaccionara a lo que se escribe.
struct ReentrantLogger;

impl log::Log for ReentrantLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if record.args().to_string().contains("saturado") {
            AVISOS.lock().unwrap().push(record.args().to_string());
            if let Some(bus) = BUS.get() {
                let _rx = bus.subscribe("desde-el-log", 1);
            }
        }
    }

    fn flush(&self) {}
}

fn event() -> Event {
    Event {
        platform: Platform::Kick,
        received_at: Timestamp::from_unix_ms(0),
        kind: EventKind::StreamEnded,
    }
}

#[test]
fn el_aviso_de_saturacion_no_se_escribe_con_el_cerrojo_del_bus_tomado() {
    log::set_logger(&ReentrantLogger).unwrap();
    log::set_max_level(log::LevelFilter::Warn);
    let bus = BUS.get_or_init(EventBus::new).clone();
    let _lento = bus.subscribe("lento", 1);

    let (done, finished) = mpsc::channel();
    let worker = {
        let bus = bus.clone();
        thread::spawn(move || {
            // El primero llena la cola; el segundo se descarta y provoca el aviso.
            bus.publish(event());
            bus.publish(event());
            done.send(()).unwrap();
        })
    };

    finished
        .recv_timeout(Duration::from_secs(5))
        .expect("publicar se bloqueó: el aviso se escribió con el cerrojo del bus tomado");
    worker.join().unwrap();
    let avisos = AVISOS.lock().unwrap();
    assert_eq!(avisos.len(), 1, "{avisos:?}");
    assert!(avisos[0].contains("«lento»"), "{avisos:?}");
}
