//! Conexiones abiertas por tema, sus colas acotadas y el último estado que se reenvía.

use crate::json::{Encoded, Topic};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::Notify;

/// Mensajes que espera una conexión antes de descartar los más antiguos.
pub(crate) const QUEUE_CAPACITY: usize = 256;

/// Cola de una conexión. Publicar nunca espera: si está llena, se descarta el mensaje más antiguo.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    items: Mutex<VecDeque<String>>,
    notify: Notify,
    dropped: AtomicU64,
}

impl Queue {
    /// Añade un mensaje. Devuelve `true` si hubo que descartar el más antiguo.
    pub(crate) fn push(&self, message: String) -> bool {
        let dropped = {
            let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
            let dropped = items.len() >= QUEUE_CAPACITY;
            if dropped {
                items.pop_front();
            }
            items.push_back(message);
            dropped
        };
        if dropped {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        self.notify.notify_one();
        dropped
    }

    /// Saca todo lo pendiente, en orden.
    pub(crate) fn take_all(&self) -> Vec<String> {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.drain(..).collect()
    }

    /// Espera a que haya algo nuevo.
    pub(crate) async fn wait(&self) {
        self.notify.notified().await;
    }

    /// Mensajes descartados por estar llena.
    pub(crate) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// Las conexiones y el último estado de cada clave que se reenvía.
#[derive(Debug, Default)]
pub(crate) struct Hub {
    next_id: u64,
    connections: HashMap<u64, (Topic, Arc<Queue>)>,
    snapshots: BTreeMap<String, (Topic, String)>,
}

impl Hub {
    /// Registra una conexión con su cola ya llena con el último estado del tema.
    pub(crate) fn register(&mut self, topic: Topic) -> (u64, Arc<Queue>) {
        let id = self.next_id;
        self.next_id += 1;
        let queue = Arc::new(Queue::default());
        for (snapshot_topic, json) in self.snapshots.values() {
            if *snapshot_topic == topic {
                queue.push(json.clone());
            }
        }
        self.connections.insert(id, (topic, Arc::clone(&queue)));
        (id, queue)
    }

    pub(crate) fn unregister(&mut self, id: u64) {
        self.connections.remove(&id);
    }

    /// Entrega el evento a las conexiones de su tema y recuerda su estado. Devuelve a cuántas llegó.
    pub(crate) fn publish(&mut self, event: Encoded) -> usize {
        if let Some(key) = event.snapshot_key {
            self.snapshots
                .insert(key, (event.topic, event.json.clone()));
        }
        let mut delivered = 0;
        for (topic, queue) in self.connections.values() {
            if *topic == event.topic {
                if queue.push(event.json.clone()) {
                    log::warn!(
                        "overlay: una pantalla va lenta y se descartó su mensaje más antiguo"
                    );
                }
                delivered += 1;
            }
        }
        delivered
    }

    /// Conexiones abiertas.
    pub(crate) fn connections(&self) -> usize {
        self.connections.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(topic: Topic, key: Option<&str>, json: &str) -> Encoded {
        Encoded {
            topic,
            snapshot_key: key.map(str::to_owned),
            json: json.to_owned(),
        }
    }

    #[test]
    fn queue_drops_exactly_one_oldest_event_when_the_257th_arrives() {
        let queue = Queue::default();
        for n in 0..QUEUE_CAPACITY {
            assert!(!queue.push(n.to_string()));
        }
        assert_eq!(queue.dropped(), 0);
        assert!(queue.push("nuevo".to_owned()));
        assert_eq!(queue.dropped(), 1);

        let items = queue.take_all();
        assert_eq!(items.len(), QUEUE_CAPACITY);
        assert_eq!(items[0], "1", "se descartó el 0, el más antiguo");
        assert_eq!(items.last().unwrap(), "nuevo");
        assert!(queue.take_all().is_empty());
    }

    #[test]
    fn a_slow_screen_loses_only_its_own_events() {
        let mut hub = Hub::default();
        let (_, slow) = hub.register(Topic::Rewards);
        let (_, fast) = hub.register(Topic::Rewards);
        let (_, other_topic) = hub.register(Topic::Chat);

        let mut seen_by_fast = 0;
        for n in 0..=QUEUE_CAPACITY {
            let delivered = hub.publish(event(Topic::Rewards, None, &n.to_string()));
            assert_eq!(delivered, 2);
            // La rápida se vacía en cada evento; la lenta nunca.
            seen_by_fast += fast.take_all().len();
        }
        assert_eq!(seen_by_fast, QUEUE_CAPACITY + 1);
        assert_eq!(fast.dropped(), 0);
        assert_eq!(slow.dropped(), 1);
        assert_eq!(slow.take_all().len(), QUEUE_CAPACITY);
        assert!(other_topic.take_all().is_empty());
    }

    #[test]
    fn a_new_connection_gets_the_last_state_of_its_topic_first() {
        let mut hub = Hub::default();
        // Sin nadie conectado, el estado se recuerda y el evento llega a cero pantallas.
        assert_eq!(hub.publish(event(Topic::Widgets, Some("deaths"), "d1")), 0);
        hub.publish(event(Topic::Widgets, Some("deaths"), "d2"));
        hub.publish(event(Topic::Widgets, Some("score"), "s1"));
        hub.publish(event(Topic::Widgets, None, "pasajero"));
        hub.publish(event(Topic::Music, Some("music"), "m1"));
        hub.publish(event(Topic::Chat, None, "c1"));

        let (_, widgets) = hub.register(Topic::Widgets);
        assert_eq!(
            widgets.take_all(),
            ["d2", "s1"],
            "solo el último de cada clave y nada pasajero"
        );
        let (_, music) = hub.register(Topic::Music);
        assert_eq!(music.take_all(), ["m1"]);
        let (_, chat) = hub.register(Topic::Chat);
        assert!(chat.take_all().is_empty(), "el chat no se reenvía");
        let (_, rewards) = hub.register(Topic::Rewards);
        assert!(rewards.take_all().is_empty());
    }

    #[test]
    fn unregistering_stops_deliveries_and_counts_connections() {
        let mut hub = Hub::default();
        let (id, queue) = hub.register(Topic::Chat);
        assert_eq!(hub.connections(), 1);
        assert_eq!(hub.publish(event(Topic::Chat, None, "a")), 1);
        hub.unregister(id);
        assert_eq!(hub.connections(), 0);
        assert_eq!(hub.publish(event(Topic::Chat, None, "b")), 0);
        assert_eq!(queue.take_all(), ["a"]);
    }
}
