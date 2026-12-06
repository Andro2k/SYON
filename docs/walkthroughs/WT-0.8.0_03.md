# WT-0.8.0_03: webhooks salientes (F8)

## Contexto

El autor aceptó el [diseño 014](../designs/014-webhooks-salientes.md) el 2026-12-05 con D1 a D7 tal como se
recomendaban (P53): cabeceras `X-SYON-*`, direcciones y secretos en `webhooks.toml` junto a `credentials.toml`, los tipos
de evento de la tabla, una entrega en vuelo por destino, `hmac` con su ADR, constantes de MiniKick sin sección
`[webhooks]` y comandos `/webhooks` en la TUI. Este cambio ejecuta su plan de parches (P54). El diseño sale de los
webhooks de MiniKick (`e4d7502`); no se copió código.

## Cambios por capa

- **`syon-app`:** `webhooks.rs` con el modelo (`WebhookEndpoint`, `WebhookEvent`, `WebhookEventType` con su carril
  crítico o efímero, `WebhookUrl` y `WebhookSecret` que no salen en `Debug`), la validación de un destino y de una lista
  (`validate_endpoints`: sin identificadores ni nombres repetidos), `DeliveryResponse` con la regla de reintento (sin
  respuesta, 408, 429 y 5xx) y los puertos `WebhookSender` y `WebhookEndpointStore`. Sin dependencias nuevas.
- **`syon-webhook-reqwest` (crate nuevo):** formato genérico y de Discord (con `allowed_mentions` vacío y valores
  recortados), firma HMAC-SHA256 y `POST` con `reqwest`, sin seguir redirecciones y con 3 s para conectar y 5 s en total.
  Un fallo de red se describe con un texto fijo porque el mensaje de `reqwest` trae la dirección. Dependencia nueva:
  `hmac` 0.12 ([ADR-0035](../adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)).
- **`syon-storage-credentials`:** `TomlWebhookStore` sobre `webhooks.toml` (una tabla `[[webhook]]` por destino, `0600` en
  Unix, escritura atómica compartida con las credenciales). Un archivo ilegible es un error que no copia el contenido y
  no se sobrescribe.
- **`syon-engine`:** el consumidor `webhooks` del bus, la traducción de eventos, una tarea por destino con una entrega en
  vuelo, la cola común de 1000 con carriles al 80 % y al 100 %, cuatro intentos con espera aleatoria o `Retry-After` (tope
  de 30 s), `Engine::reload_webhooks`, `Engine::webhook_stats`, el cierre con hasta 1,5 s de espera y el redactor, que
  aprende las direcciones y secretos cargados y oculta el token de las direcciones de Discord.
- **`syon`:** `syon webhooks list|add|remove|enable|disable|test` (la dirección entra por la entrada estándar) y
  `/webhooks list|test|enable|disable|reload` en la TUI; añadir y quitar solo en la terminal.
- **Documentación:** diseño 014 a `Implementado`, ADR-0035, paridad, `docs/deps.md`, `AGENTS.md`, los README de los
  crates, P54 a «Hecho» y P60 (el contraste en vivo, del autor).

## Aclaraciones de diseño tomadas al implementar

- `X-SYON-Timestamp` y el `timestamp` del cuerpo son el momento en que SYON recibió el evento, no el del envío: un
  reintento lleva la misma firma que el primer intento y el receptor puede deduplicar por `X-SYON-Event-Id`. Un receptor
  que rechace marcas viejas tiene que dejar un margen mayor que lo que tarda la cola en reintentar.
- Un archivo `webhooks.toml` ilegible no se aparta como `.invalid` (el diseño lo decía por analogía con
  `settings.toml`): es un error que no se sobrescribe, como `credentials.toml`, y el engine arranca sin destinos o
  conserva los actuales al recargar. El diseño se corrigió en el parche del almacén.
- Un destino tiene su propia cola y su tarea, y reintenta el trabajo de la cabeza antes de pasar al siguiente: se
  conserva el orden por destino, y un destino caído acumula trabajos que cuentan en el tope común.
- `--events test` se rechaza al analizar los argumentos, no solo al guardar.

## Parches

1. `docs(estado): reservar el frente de la ejecución de F8 (P54)`
2. `docs(adr): aceptar el diseño 014 y registrar el ADR-0035 de webhooks`
3. `feat(app): modelar los webhooks salientes y sus puertos`
4. `feat(webhook-reqwest): añadir el adaptador de entrega de webhooks`
5. `feat(storage-credentials): guardar los destinos de webhooks en webhooks.toml`
6. `feat(engine): entregar webhooks salientes con cola, carriles y reintentos`
7. `feat(syon): gestionar los webhooks con syon webhooks y /webhooks`
8. `docs(estado): cerrar F8 con el walkthrough WT-0.8.0_03`

## Archivos afectados

- `crates/syon-app/` (`webhooks.rs`, `lib.rs`, README)
- `crates/syon-webhook-reqwest/` (nuevo)
- `crates/syon-storage-credentials/` (`webhooks.rs`, `webhooks_format.rs`, `store.rs`, `lib.rs`, README)
- `crates/syon-engine/` (`webhooks.rs`, `webhook_events.rs`, `engine.rs`, `redact.rs`, `paths.rs`, `lib.rs`, README,
  `tests/engine_webhooks.rs` y `tests/engine_recovery.rs`)
- `crates/syon/` (`webhooks.rs`, `cli.rs`, `commands.rs`, `main.rs`, `tui/commands.rs`, `tests/cli.rs`, README)
- `Cargo.toml`, `Cargo.lock`, `docs/deps.md`, `AGENTS.md`
- `docs/adr/0034-*.md`, `docs/adr/README.md`, `docs/designs/014-*.md`, `docs/designs/README.md`
- `docs/requirements/paridad.md`, `docs/estado.md` y este walkthrough

## Verificación

Esta verificación **no es la completa que pide `AGENTS.md`**: se cortó a petición del autor antes de exportar. Qué se ejecutó y qué no:

**Ejecutado antes de rebasar sobre `origin/master` (`3383ff7`)**, en la copia de trabajo, con `fmt --check`, `clippy -D warnings` sobre cada crate tocado, `cargo xtask docs-check` y `cargo xtask arch-check` (16 crates) en verde, y estas pruebas:

- `syon-app`, `webhooks`: 22 pruebas del modelo, la validación y la regla de reintento.
- `syon-webhook-reqwest`: 27 pruebas con un servidor local (cabeceras, firma contra el vector 2 de la RFC 4231, 2xx, 429 con `Retry-After`, 5xx, 4xx, 302 sin seguir, destino caído, plazo agotado y destinos inválidos).
- `syon-storage-credentials`: 38 pruebas (las del almacén de credenciales siguen pasando tras compartir la escritura atómica).
- `syon-engine`: 219 pruebas unitarias, de ellas 33 de webhooks con reloj virtual, y las de integración, incluida `engine_webhooks` de punta a punta con un servidor local y `engine_recovery` actualizada para contar el consumidor `webhooks`.
- `syon`: 72 pruebas unitarias y 15 de `tests/cli.rs`, con `syon webhooks add|list|test|disable|remove` sobre un `webhooks.toml` real y un servidor local.
- `cargo machete .`: sin dependencias sin usar.

**Tras rebasar dos veces sobre `origin/master`** (la última base es `14d4ec5`; hubo conflictos en `engine.rs`, `cli.rs`, `commands.rs`, `tui/commands.rs`, `Cargo.toml` y los documentos, resueltos a mano, y `Cargo.lock` se regeneró desde el de `origin` solo con la entrada de `hmac` y del crate nuevo): `cargo fmt --all --check`, `cargo check --workspace --locked --tests`, `cargo xtask docs-check` y `cargo xtask arch-check` (16 crates) en verde, y compila con el `rand` 0.10 de Dependabot sin tocar código. **No se volvieron a ejecutar las pruebas ni `clippy`** del workspace entero.

**Sin ejecutar en ningún momento:** `cargo deny` (no se pudo instalar aquí) y la prueba en un clon limpio con `git am` sin `-3` y `target` propio.

Por eso la CI (o `cargo xtask verify`) tiene que dar el visto bueno antes de integrar.

## Riesgos conocidos

- **Sin contraste en vivo (P60):** nada se ha probado contra un canal real de Discord ni contra un receptor del
  streamer. Las pruebas usan un servidor local y reproducen respuestas, plazos y caídas, pero no la red real.
- **`hmac` duplicado en el árbol:** `hmac` 0.12 convive con el 0.13 que traen `zip` y `pbkdf2`; `cargo deny` lo avisa
  (`multiple-versions = "warn"`) hasta que `sha2` suba a 0.11.
- **Los secretos están en claro en disco**, como los tokens OAuth; en Windows los permisos de la carpeta de datos se
  restringen a mano (P21).
- **Sin cola en disco:** un reinicio pierde lo pendiente, y el cierre espera hasta 1,5 s a lo que está en vuelo.
- **El chat sale de la máquina** si el streamer elige ese tipo; la documentación del subcomando lo dice y nada se envía
  sin elegir eventos.
- **Los eventos que el dominio no modela** (`cheer`, `raid`, `goal`, `command`) siguen fuera de la v1.
- **La música** (`music`) existe como tipo, pero hasta que F7 la publique nada lo emite.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-05 · base 14d4ec5 · parches 0001 a 0008 · concluido
