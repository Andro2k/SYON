# ADR-0027: Dependencias del servidor de overlays: Axum, Hyper, Hyper-util y Subtle

- Estado: Aceptada por el autor el 2026-11-30, al aprobar el [diseño 009](../designs/009-servidor-de-overlays.md) (D4)
- Fecha: 2026-12-01

## Contexto

El [ADR-0026](0026-servidor-de-overlays.md) fija el comportamiento del servidor. La regla de dependencias de
[AGENTS.md](../../AGENTS.md) exige, para cada dependencia directa nueva, un ADR, una fila en `docs/deps.md` y
`cargo deny` en verde. El servidor necesita rutas tipadas, WebSocket y entrega de medios, y además límites del
parser HTTP/1 (cabecera total de 8 KiB y 5 s de lectura) que `axum::serve` no expone. También necesita comparar
el token en tiempo constante.

Las versiones existen en crates.io y se comprobaron el 2026-12-01 en su índice; se eligen exactas porque el
servidor depende de comportamientos concretos de HTTP/1 y de la actualización a WebSocket. `hyper` se fija en
1.9.0, de la misma familia que la que arrastra Axum 0.8.9.

## Decisión

Añadir cuatro dependencias directas, fijadas con `=x.y.z` y sin funciones por defecto, que solo usa el crate
`syon-overlay-http`:

| Crate | Versión | Funciones | Para qué |
|-------|---------|-----------|----------|
| `axum` | `=0.8.9` | `http1`, `query`, `json`, `tokio`, `ws` | `Router` con rutas de páginas, medios y WebSocket; extracción de `?topic=` y `?token=` |
| `hyper` | `=1.9.0` | `http1`, `server` | Conexión HTTP/1 con el búfer máximo de 8 KiB |
| `hyper-util` | `=0.1.21` | `http1`, `server`, `service`, `tokio` | Adaptar la E/S de Tokio, el servicio de Axum (`TowerToHyperService`) y el temporizador de lectura de cabeceras |
| `subtle` | `=2.6.1` | `std` | `ConstantTimeEq` para comparar el token |

El `Router` de Axum se sirve con el constructor de conexión HTTP/1 de Hyper-util, no con `axum::serve`, para
poder fijar `max_buf_size(8192)` y el plazo de lectura de cabeceras de 5 s con `TokioTimer`.

## Alternativas consideradas

- **`axum::serve`:** más corto, pero no permite los límites del parser HTTP/1 que exige el diseño.
- **Solo Hyper, sin Axum:** habría que escribir el enrutado, la extracción de parámetros y el handshake de
  WebSocket a mano.
- **Otros servidores (`actix-web`, `warp`, `tiny_http`):** cada uno trae su propio runtime o árbol de
  dependencias, y el engine ya es dueño de un runtime de Tokio ([ADR-0011](0011-runtime-asincrono-del-engine.md)).
- **Comparar el token con `==`:** no es de tiempo constante. Se descarta; con `subtle` no hay que implementar la
  comparación.

## Consecuencias

- El `Cargo.lock` crece con el árbol de Axum y Hyper; `cargo deny` debe seguir en verde y se repite al
  introducir las dependencias en el crate (tarea 6 del plan).
- Subir de versión cualquiera de las cuatro exige repetir las pruebas de red del servidor (límite de cabecera,
  plazo de lectura, límite de conexiones y WebSocket).
- Los crates de HTTP de otras partes del árbol (`reqwest` y su cliente) siguen separados: ningún adaptador
  distinto de `syon-overlay-http` conoce estas cuatro.
