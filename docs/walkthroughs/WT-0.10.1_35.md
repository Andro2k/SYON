# WT-0.10.1_35: limpieza de código muerto en crates/

## Contexto

El autor pidió revisar `crates/` en busca de lo que no se usa y estorba. Un barrido estático (grafo de crates, dependencias
declaradas, `features`, archivos incrustados y funciones públicas sin llamadas) dio un resultado limpio salvo cinco funciones
públicas que solo llamaban las pruebas. El autor aprobó quitar tres (`is_idle`, `thumbnail_file_name`, `list_subscriptions`) y
conservar los dos envoltorios `event_from_publication` y `event_from_notification`. Base: `73671a9` (`ui/design-system`, ya con
`gpui-kit =1.0.0`).

## Parches

- `docs(estado)`: toma el frente y reserva este walkthrough.
- `refactor(app)`: quita `MusicQueue::is_idle` y `thumbnail_file_name`.
- `refactor(twitch)`: quita `TwitchApi::list_subscriptions` y sus tipos.
- `docs(walkthrough)`: este documento y el cierre de la fila.

## Cambios por capa

- **`syon-app`:** `MusicQueue::is_idle` (tres aserciones de una prueba que la usaban; el resto de cada prueba sigue igual) y
  `thumbnail_file_name` con su prueba y su reexportación. El nombre de la caché de miniaturas lo calcula
  `syon-engine::thumbnails::cache_name`, con la ruta, el tamaño y la fecha del medio.
- **`syon-platform-twitch`:** `list_subscriptions`, `SubscriptionList` y `ListedSubscription` (esta última solo la usaba la
  primera), la prueba `listar_devuelve_las_suscripciones_los_costes_y_el_cursor`, la reexportación y las menciones del README.
- **No se tocó** `docs/adr/0016-oauth-y-api-de-twitch.md`, que aún nombra `list_subscriptions`: un ADR registra lo que se decidió
  en su momento. Los envoltorios `event_from_publication` (Kick) y `event_from_notification` (Twitch) se quedan: son la forma
  pública sin usuario propio de funciones que sí usa el código.

## Archivos afectados

`crates/syon-app/src/{lib.rs,music.rs,rewards.rs}`, `crates/syon-platform-twitch/{README.md,src/api.rs,src/lib.rs}`,
`docs/estado.md`, `docs/frentes-hechos.md` y este walkthrough.

## Verificación

- `syon-app`: 238 pruebas en verde (239 antes; sale la de `thumbnail_file_name`); `clippy -D warnings` sin avisos.
- `syon-platform-twitch`: 100 pruebas en verde; `clippy -D warnings` sin avisos.
- `cargo fmt --all --check` y `docs-check`: sin problemas.
- Ningún otro crate nombra las funciones quitadas (búsqueda en todo `crates/`), pero **no se compilaron `syon-engine`, `syon-ui` ni
  `syon`**; `cargo xtask verify`, `deny` y `machete` los ejecuta el autor.
- Entorno de la IA: Rust 1.97 con `--ignore-rust-version` (el repositorio fija 1.100.1).

## Observación, sin cambios

`syon-app::thumbnail_file_name` documentaba un hash FNV-1a estable entre versiones, y el `cache_name` del engine usa
`DefaultHasher`, cuyo resultado la biblioteca estándar no garantiza entre versiones de Rust. Si el compilador cambia, las
miniaturas de vídeo en caché podrían regenerarse una vez: es inocuo, pero conviene saberlo.

## Firma

Firmado: Claude-B · 2026-12-20 · base 73671a9 · parches 0001 a 0004 · completo salvo la compilación de `syon-engine`, `syon-ui` y `syon`
