//! `syon webhooks list|add|remove|enable|disable|test` (diseño 014, sección 6): gestiona los
//! destinos de los webhooks salientes mientras no hay interfaz. Habla con los puertos
//! `WebhookEndpointStore` y `WebhookSender`, así que se prueba sin disco ni red; `commands::webhooks`
//! lo conecta con `webhooks.toml`, con `reqwest` y con `stdin`, `stdout` y `stderr`.
//!
//! Nada de lo que imprime lleva la dirección ni el secreto de un destino, salvo el secreto recién
//! generado por `add --generate-secret`, que se muestra una sola vez porque lo pidió quien lo escribe.

use crate::{
    cli::{WebhookAdd, WebhooksCommand},
    events::sanitize,
};
use std::{
    io::{BufRead, Write},
    time::Instant,
};
use syon_app::{
    DeliveryResponse, WebhookEndpoint, WebhookEndpointStore, WebhookFormat, WebhookSecret,
    WebhookSender, WebhookUrl, validate_endpoints,
};
use syon_engine::{generate_webhook_secret, new_webhook_endpoint_id, webhook_test_event};

/// Resultado de un envío de prueba: si el destino lo aceptó y la línea para la persona.
pub struct TestReport {
    /// `true` si el destino respondió con un 2xx.
    pub ok: bool,
    /// Qué decir. No lleva la dirección ni el secreto.
    pub line: String,
}

/// Ejecuta el comando. Devuelve `false` si no pudo hacer lo pedido; el motivo ya salió por `err`.
/// `input` es de donde `add` lee la dirección.
pub fn execute(
    store: &dyn WebhookEndpointStore,
    sender: &dyn WebhookSender,
    command: WebhooksCommand,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    match command {
        WebhooksCommand::List => list(store, out, err),
        WebhooksCommand::Add(add) => add_endpoint(store, add, input, out, err),
        WebhooksCommand::Remove { target } => remove(store, &target, out, err),
        WebhooksCommand::Enable { target } => set_enabled(store, &target, true, out, err),
        WebhooksCommand::Disable { target } => set_enabled(store, &target, false, out, err),
        WebhooksCommand::Test { target } => test(store, sender, &target, out, err),
    }
}

fn load_all(store: &dyn WebhookEndpointStore, err: &mut dyn Write) -> Option<Vec<WebhookEndpoint>> {
    match store.load() {
        Ok(endpoints) => Some(endpoints),
        Err(error) => {
            let _ = writeln!(err, "{error}");
            None
        }
    }
}

fn save_all(
    store: &dyn WebhookEndpointStore,
    endpoints: &[WebhookEndpoint],
    err: &mut dyn Write,
) -> bool {
    match store.save(endpoints) {
        Ok(()) => true,
        Err(error) => {
            let _ = writeln!(err, "{error}");
            false
        }
    }
}

/// Posición del destino con ese identificador o, si no hay, con ese nombre (sin distinguir
/// mayúsculas).
fn find(endpoints: &[WebhookEndpoint], target: &str) -> Option<usize> {
    let target = target.trim();
    endpoints
        .iter()
        .position(|endpoint| endpoint.id == target)
        .or_else(|| {
            endpoints
                .iter()
                .position(|endpoint| endpoint.name.trim().eq_ignore_ascii_case(target))
        })
}

fn not_found(target: &str, err: &mut dyn Write) -> bool {
    let _ = writeln!(
        err,
        "No hay ningún destino «{}». Mira los nombres con `syon webhooks list`.",
        sanitize(target)
    );
    false
}

/// Busca el destino que pidió la persona. El motivo de un fallo sale por `err`.
pub fn locate(
    store: &dyn WebhookEndpointStore,
    target: &str,
    err: &mut dyn Write,
) -> Option<WebhookEndpoint> {
    let mut endpoints = load_all(store, err)?;
    match find(&endpoints, target) {
        Some(index) => Some(endpoints.swap_remove(index)),
        None => {
            not_found(target, err);
            None
        }
    }
}

fn join<T: Copy>(items: impl IntoIterator<Item = T>, name: impl Fn(T) -> &'static str) -> String {
    items.into_iter().map(name).collect::<Vec<_>>().join(", ")
}

fn describe(endpoint: &WebhookEndpoint) -> String {
    format!(
        "{} [{}, {}] host {}; eventos: {}; plataformas: {}; firma: {}",
        sanitize(&endpoint.name),
        endpoint.format.as_str(),
        if endpoint.enabled {
            "activo"
        } else {
            "desactivado"
        },
        endpoint.url.host(),
        join(endpoint.events.iter().copied(), |kind| kind.as_str()),
        join(endpoint.platforms.iter().copied(), |p| p.as_str()),
        if endpoint.secret.is_some() {
            "sí"
        } else {
            "no"
        },
    )
}

fn list(store: &dyn WebhookEndpointStore, out: &mut dyn Write, err: &mut dyn Write) -> bool {
    let Some(endpoints) = load_all(store, err) else {
        return false;
    };
    if endpoints.is_empty() {
        let _ = writeln!(
            out,
            "No hay destinos de webhooks. Añade uno con `syon webhooks add <nombre> --events <lista>`."
        );
        return true;
    }
    for endpoint in &endpoints {
        let _ = writeln!(out, "{}", describe(endpoint));
    }
    true
}

fn add_endpoint(
    store: &dyn WebhookEndpointStore,
    add: WebhookAdd,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let _ = write!(
        err,
        "Dirección del destino (se lee de la entrada estándar, no queda en el historial): "
    );
    let _ = err.flush();
    let mut line = String::new();
    if input.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
        let _ = writeln!(err, "\nNo se recibió ninguna dirección.");
        return false;
    }
    let url = match WebhookUrl::parse(&line) {
        Ok(url) => url,
        Err(error) => {
            let _ = writeln!(err, "{error}");
            return false;
        }
    };
    let secret = add.generate_secret.then(generate_webhook_secret);
    let endpoint = WebhookEndpoint {
        id: new_webhook_endpoint_id(),
        name: add.name.trim().to_owned(),
        url,
        format: add.format,
        events: add.events.into_iter().collect(),
        platforms: add.platforms.into_iter().collect(),
        secret: secret
            .clone()
            .and_then(|secret| WebhookSecret::new(secret).ok()),
        enabled: true,
    };
    let Some(mut endpoints) = load_all(store, err) else {
        return false;
    };
    endpoints.push(endpoint.clone());
    if let Err(error) = validate_endpoints(&endpoints) {
        let _ = writeln!(err, "{error}");
        return false;
    }
    if !save_all(store, &endpoints, err) {
        return false;
    }
    let _ = writeln!(out, "Destino añadido: {}", describe(&endpoint));
    if let Some(secret) = secret {
        let _ = writeln!(
            out,
            "Secreto de firma (se muestra una sola vez, cópialo ahora): {secret}"
        );
        let _ = writeln!(
            out,
            "El receptor comprueba X-SYON-Signature-256: el HMAC-SHA256 de «<X-SYON-Timestamp>.<cuerpo>» con ese secreto, en hexadecimal."
        );
    }
    if !endpoint.url.is_https() && endpoint.format != WebhookFormat::Discord {
        let _ = writeln!(
            out,
            "Aviso: la dirección usa http y la carga viaja sin cifrar. Está bien en una red local; en internet usa https."
        );
    }
    true
}

fn remove(
    store: &dyn WebhookEndpointStore,
    target: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let Some(mut endpoints) = load_all(store, err) else {
        return false;
    };
    let Some(index) = find(&endpoints, target) else {
        return not_found(target, err);
    };
    let removed = endpoints.remove(index);
    if !save_all(store, &endpoints, err) {
        return false;
    }
    let _ = writeln!(out, "Destino «{}» quitado.", sanitize(&removed.name));
    true
}

fn set_enabled(
    store: &dyn WebhookEndpointStore,
    target: &str,
    enabled: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let Some(mut endpoints) = load_all(store, err) else {
        return false;
    };
    let Some(index) = find(&endpoints, target) else {
        return not_found(target, err);
    };
    let state = if enabled { "activo" } else { "desactivado" };
    let name = sanitize(&endpoints[index].name);
    if endpoints[index].enabled == enabled {
        let _ = writeln!(out, "El destino «{name}» ya estaba {state}.");
        return true;
    }
    endpoints[index].enabled = enabled;
    if !save_all(store, &endpoints, err) {
        return false;
    }
    let _ = writeln!(out, "Destino «{name}» {state}.");
    true
}

/// Envía un evento `test` a `endpoint` y cuenta qué respondió y cuánto tardó. No pasa por la cola y
/// funciona aunque el destino esté desactivado.
pub async fn send_test(sender: &dyn WebhookSender, endpoint: &WebhookEndpoint) -> TestReport {
    let name = sanitize(&endpoint.name);
    let started = Instant::now();
    let response = sender.send(endpoint, &webhook_test_event()).await;
    let millis = started.elapsed().as_millis();
    let ok = response.is_success();
    let line = if ok {
        format!(
            "Prueba a «{name}»: el destino respondió {} en {millis} ms.",
            response.status
        )
    } else {
        format!(
            "Prueba a «{name}» fallida ({millis} ms): {}.",
            failure_reason(&response)
        )
    };
    TestReport { ok, line }
}

fn failure_reason(response: &DeliveryResponse) -> String {
    match (&response.detail, response.status) {
        (Some(detail), _) => detail.clone(),
        (None, status) if response.is_retryable() => {
            format!("el destino respondió {status}; en una entrega real se reintentaría")
        }
        (None, status) => format!("el destino respondió {status}; no se reintentaría"),
    }
}

fn test(
    store: &dyn WebhookEndpointStore,
    sender: &dyn WebhookSender,
    target: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let Some(endpoint) = locate(store, target, err) else {
        return false;
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = writeln!(err, "No se pudo crear el runtime de la prueba: {error}");
            return false;
        }
    };
    let report = runtime.block_on(send_test(sender, &endpoint));
    if report.ok {
        let _ = writeln!(out, "{}", report.line);
    } else {
        let _ = writeln!(err, "{}", report.line);
    }
    report.ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::BTreeSet,
        io::Cursor,
        sync::{Mutex, PoisonError},
    };
    use syon_app::{WebhookEventType, WebhookPlatform, WebhookSendFuture, WebhookStoreError};

    const URL: &str = "https://discord.com/api/webhooks/123/TOKEN-QUE-NO-SALE";
    const SECRET: &str = "secreto-que-no-sale-1";

    #[derive(Default)]
    struct MemoryStore {
        endpoints: Mutex<Vec<WebhookEndpoint>>,
        broken: bool,
    }

    impl MemoryStore {
        fn with(endpoints: Vec<WebhookEndpoint>) -> Self {
            Self {
                endpoints: Mutex::new(endpoints),
                broken: false,
            }
        }

        fn snapshot(&self) -> Vec<WebhookEndpoint> {
            self.endpoints
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    impl WebhookEndpointStore for MemoryStore {
        fn load(&self) -> Result<Vec<WebhookEndpoint>, WebhookStoreError> {
            if self.broken {
                return Err(WebhookStoreError::Invalid {
                    path: "webhooks.toml".into(),
                    detail: "destino 1 («a»): ilegible".to_owned(),
                });
            }
            Ok(self.snapshot())
        }

        fn save(&self, endpoints: &[WebhookEndpoint]) -> Result<(), WebhookStoreError> {
            *self
                .endpoints
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = endpoints.to_vec();
            Ok(())
        }
    }

    struct FakeSender {
        response: DeliveryResponse,
        sent: Mutex<Vec<WebhookEventType>>,
    }

    impl FakeSender {
        fn new(response: DeliveryResponse) -> Self {
            Self {
                response,
                sent: Mutex::new(Vec::new()),
            }
        }
    }

    impl WebhookSender for FakeSender {
        fn send<'a>(
            &'a self,
            _: &'a WebhookEndpoint,
            event: &'a syon_app::WebhookEvent,
        ) -> WebhookSendFuture<'a> {
            self.sent.lock().unwrap().push(event.kind);
            let response = self.response.clone();
            Box::pin(async move { response })
        }
    }

    fn endpoint(name: &str) -> WebhookEndpoint {
        WebhookEndpoint {
            id: format!("id-{name}"),
            name: name.to_owned(),
            url: WebhookUrl::parse(URL).unwrap(),
            format: WebhookFormat::Discord,
            events: BTreeSet::from([WebhookEventType::Reward, WebhookEventType::Chat]),
            platforms: BTreeSet::from([WebhookPlatform::Kick]),
            secret: None,
            enabled: true,
        }
    }

    fn signed(name: &str) -> WebhookEndpoint {
        WebhookEndpoint {
            format: WebhookFormat::Generic,
            secret: Some(WebhookSecret::new(SECRET).unwrap()),
            ..endpoint(name)
        }
    }

    struct Run {
        ok: bool,
        out: String,
        err: String,
    }

    fn run(store: &MemoryStore, sender: &FakeSender, command: WebhooksCommand, input: &str) -> Run {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ok = execute(
            store,
            sender,
            command,
            &mut Cursor::new(input.to_owned()),
            &mut out,
            &mut err,
        );
        Run {
            ok,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn quick(store: &MemoryStore, command: WebhooksCommand) -> Run {
        run(
            store,
            &FakeSender::new(DeliveryResponse::received(204, None)),
            command,
            "",
        )
    }

    fn add_command(name: &str, generate_secret: bool) -> WebhooksCommand {
        WebhooksCommand::Add(WebhookAdd {
            name: name.to_owned(),
            format: WebhookFormat::Generic,
            events: vec![WebhookEventType::Reward, WebhookEventType::Chat],
            platforms: vec![WebhookPlatform::Kick, WebhookPlatform::Twitch],
            generate_secret,
        })
    }

    fn target(name: &str) -> String {
        name.to_owned()
    }

    #[test]
    fn sin_destinos_la_lista_lo_dice_y_dice_como_anadir() {
        let result = quick(&MemoryStore::default(), WebhooksCommand::List);
        assert!(result.ok);
        assert!(
            result.out.contains("No hay destinos de webhooks"),
            "{}",
            result.out
        );
        assert!(result.out.contains("syon webhooks add"));
    }

    #[test]
    fn la_lista_muestra_el_host_y_nunca_la_direccion_ni_el_secreto() {
        let store = MemoryStore::with(vec![endpoint("Discord"), signed("Casa")]);
        let result = quick(&store, WebhooksCommand::List);
        assert!(result.ok);
        let lines: Vec<_> = result.out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0],
            "Discord [discord, activo] host discord.com; eventos: reward, chat; plataformas: kick; firma: no"
        );
        assert!(lines[1].contains("[generic, activo]"));
        assert!(lines[1].ends_with("firma: sí"));
        for text in [&result.out, &result.err] {
            assert!(!text.contains("TOKEN-QUE-NO-SALE"), "{text}");
            assert!(!text.contains(SECRET), "{text}");
            assert!(!text.contains("/api/webhooks"), "{text}");
        }
    }

    #[test]
    fn la_lista_limpia_los_caracteres_de_control_del_nombre() {
        let mut named = endpoint("Dis\u{1b}[31mcord");
        named.id = "x".to_owned();
        let result = quick(&MemoryStore::with(vec![named]), WebhooksCommand::List);
        assert!(!result.out.contains('\u{1b}'));
    }

    #[test]
    fn add_lee_la_direccion_de_la_entrada_y_no_la_imprime() {
        let store = MemoryStore::default();
        let result = run(
            &store,
            &FakeSender::new(DeliveryResponse::received(204, None)),
            add_command("Casa", false),
            "https://example.com/hook/TOKEN-QUE-NO-SALE\n",
        );
        assert!(result.ok, "{}", result.err);
        let saved = store.snapshot();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Casa");
        assert_eq!(
            saved[0].url.expose(),
            "https://example.com/hook/TOKEN-QUE-NO-SALE"
        );
        assert_eq!(saved[0].id.len(), 32);
        assert!(saved[0].enabled);
        assert!(saved[0].secret.is_none());
        assert_eq!(
            saved[0].platforms,
            BTreeSet::from([WebhookPlatform::Kick, WebhookPlatform::Twitch])
        );
        assert!(
            result
                .out
                .contains("Destino añadido: Casa [generic, activo] host example.com")
        );
        for text in [&result.out, &result.err] {
            assert!(!text.contains("TOKEN-QUE-NO-SALE"), "{text}");
        }
        assert!(result.err.contains("Dirección del destino"));
        assert!(!result.out.contains("Aviso"));
    }

    #[test]
    fn add_con_secreto_generado_lo_muestra_una_sola_vez() {
        let store = MemoryStore::default();
        let result = run(
            &store,
            &FakeSender::new(DeliveryResponse::received(204, None)),
            add_command("Casa", true),
            "https://example.com/hook\n",
        );
        assert!(result.ok, "{}", result.err);
        let secret = store.snapshot()[0].secret.clone().unwrap();
        assert_eq!(secret.expose().len(), 64);
        assert!(
            result
                .out
                .contains(&format!("cópialo ahora): {}", secret.expose()))
        );
        assert!(result.out.contains("X-SYON-Signature-256"));
        let list = quick(&store, WebhooksCommand::List);
        assert!(!list.out.contains(secret.expose()));
        assert!(list.out.contains("firma: sí"));
    }

    #[test]
    fn add_avisa_si_la_direccion_es_http_y_no_es_discord() {
        let result = run(
            &MemoryStore::default(),
            &FakeSender::new(DeliveryResponse::received(204, None)),
            add_command("Casa", false),
            "http://192.168.1.5:8123/api/webhook/x\n",
        );
        assert!(result.ok);
        assert!(
            result.out.contains("Aviso: la dirección usa http"),
            "{}",
            result.out
        );
    }

    #[test]
    fn add_rechaza_una_direccion_vacia_o_invalida_sin_citarla() {
        for input in ["", "\n", "   \n"] {
            let store = MemoryStore::default();
            let result = run(
                &store,
                &FakeSender::new(DeliveryResponse::received(204, None)),
                add_command("Casa", false),
                input,
            );
            assert!(!result.ok);
            assert!(
                result.err.contains("No se recibió ninguna dirección"),
                "{}",
                result.err
            );
            assert!(store.snapshot().is_empty());
        }
        let store = MemoryStore::default();
        let result = run(
            &store,
            &FakeSender::new(DeliveryResponse::received(204, None)),
            add_command("Casa", false),
            "https://usuario:clave-secreta@example.com/x\n",
        );
        assert!(!result.ok);
        assert!(
            result.err.contains("usuario ni contraseña"),
            "{}",
            result.err
        );
        assert!(!result.err.contains("clave-secreta"));
        assert!(store.snapshot().is_empty());
    }

    #[test]
    fn add_rechaza_un_nombre_repetido_y_no_guarda() {
        let store = MemoryStore::with(vec![endpoint("Casa")]);
        let result = run(
            &store,
            &FakeSender::new(DeliveryResponse::received(204, None)),
            add_command("casa", false),
            "https://example.com/hook\n",
        );
        assert!(!result.ok);
        assert!(result.err.contains("mismo nombre"), "{}", result.err);
        assert_eq!(store.snapshot().len(), 1);
    }

    #[test]
    fn un_almacen_ilegible_hace_fallar_cada_accion_sin_tocarlo() {
        let store = MemoryStore {
            broken: true,
            ..MemoryStore::default()
        };
        for command in [
            WebhooksCommand::List,
            WebhooksCommand::Remove {
                target: target("a"),
            },
            WebhooksCommand::Enable {
                target: target("a"),
            },
            WebhooksCommand::Disable {
                target: target("a"),
            },
            WebhooksCommand::Test {
                target: target("a"),
            },
            add_command("Casa", false),
        ] {
            let result = run(
                &store,
                &FakeSender::new(DeliveryResponse::received(204, None)),
                command,
                "https://example.com/hook\n",
            );
            assert!(!result.ok);
            assert!(result.err.contains("ilegible"), "{}", result.err);
        }
        assert!(store.snapshot().is_empty());
    }

    #[test]
    fn remove_busca_por_nombre_sin_distinguir_mayusculas_o_por_id() {
        let store = MemoryStore::with(vec![endpoint("Casa"), endpoint("Discord")]);
        let by_name = quick(
            &store,
            WebhooksCommand::Remove {
                target: target("  CASA "),
            },
        );
        assert!(by_name.ok);
        assert_eq!(by_name.out, "Destino «Casa» quitado.\n");
        let by_id = quick(
            &store,
            WebhooksCommand::Remove {
                target: target("id-Discord"),
            },
        );
        assert!(by_id.ok);
        assert!(store.snapshot().is_empty());
    }

    #[test]
    fn un_destino_que_no_existe_se_dice_sin_cambiar_nada() {
        let store = MemoryStore::with(vec![endpoint("Casa")]);
        for command in [
            WebhooksCommand::Remove {
                target: target("Otro\u{1b}"),
            },
            WebhooksCommand::Enable {
                target: target("Otro"),
            },
            WebhooksCommand::Disable {
                target: target("Otro"),
            },
            WebhooksCommand::Test {
                target: target("Otro"),
            },
        ] {
            let result = quick(&store, command);
            assert!(!result.ok);
            assert!(
                result.err.contains("No hay ningún destino «Otro»"),
                "{}",
                result.err
            );
            assert!(!result.err.contains('\u{1b}'));
        }
        assert_eq!(store.snapshot().len(), 1);
    }

    #[test]
    fn enable_y_disable_cambian_el_interruptor_y_son_idempotentes() {
        let store = MemoryStore::with(vec![endpoint("Casa")]);
        let off = quick(
            &store,
            WebhooksCommand::Disable {
                target: target("Casa"),
            },
        );
        assert_eq!(off.out, "Destino «Casa» desactivado.\n");
        assert!(!store.snapshot()[0].enabled);
        let again = quick(
            &store,
            WebhooksCommand::Disable {
                target: target("Casa"),
            },
        );
        assert!(again.ok);
        assert_eq!(again.out, "El destino «Casa» ya estaba desactivado.\n");
        let on = quick(
            &store,
            WebhooksCommand::Enable {
                target: target("Casa"),
            },
        );
        assert_eq!(on.out, "Destino «Casa» activo.\n");
        assert!(store.snapshot()[0].enabled);
        let list = quick(&store, WebhooksCommand::List);
        assert!(list.out.contains("activo"));
    }

    #[test]
    fn test_envia_un_evento_de_prueba_y_cuenta_el_estado() {
        let store = MemoryStore::with(vec![signed("Casa")]);
        let sender = FakeSender::new(DeliveryResponse::received(204, None));
        let result = run(
            &store,
            &sender,
            WebhooksCommand::Test {
                target: target("Casa"),
            },
            "",
        );
        assert!(result.ok, "{}", result.err);
        assert!(
            result
                .out
                .starts_with("Prueba a «Casa»: el destino respondió 204 en "),
            "{}",
            result.out
        );
        assert_eq!(*sender.sent.lock().unwrap(), [WebhookEventType::Test]);
    }

    #[test]
    fn test_funciona_con_un_destino_desactivado() {
        let mut off = signed("Casa");
        off.enabled = false;
        let store = MemoryStore::with(vec![off]);
        let sender = FakeSender::new(DeliveryResponse::received(200, None));
        let result = run(
            &store,
            &sender,
            WebhooksCommand::Test {
                target: target("Casa"),
            },
            "",
        );
        assert!(result.ok);
        assert_eq!(sender.sent.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_fallido_sale_con_error_y_dice_si_se_reintentaria() {
        let store = MemoryStore::with(vec![signed("Casa")]);
        for (response, expected) in [
            (
                DeliveryResponse::received(500, None),
                "respondió 500; en una entrega real se reintentaría",
            ),
            (
                DeliveryResponse::received(404, None),
                "respondió 404; no se reintentaría",
            ),
            (
                DeliveryResponse::unreachable("plazo agotado"),
                "plazo agotado",
            ),
            (
                DeliveryResponse::rejected("destino no válido: x"),
                "destino no válido: x",
            ),
        ] {
            let result = run(
                &store,
                &FakeSender::new(response),
                WebhooksCommand::Test {
                    target: target("Casa"),
                },
                "",
            );
            assert!(!result.ok);
            assert!(result.out.is_empty());
            assert!(
                result.err.starts_with("Prueba a «Casa» fallida ("),
                "{}",
                result.err
            );
            assert!(result.err.contains(expected), "{}", result.err);
            assert!(!result.err.contains("TOKEN-QUE-NO-SALE"));
            assert!(!result.err.contains(SECRET));
        }
    }
}
