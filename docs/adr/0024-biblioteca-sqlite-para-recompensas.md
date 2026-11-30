# ADR-0024: Biblioteca de SQLite para las recompensas

- Estado: Aceptada por el autor el 2026-11-30: `rusqlite` con `bundled` y sin funciones por defecto; con ellas haría falta permitir Zlib, y sin ellas no
- Fecha: 2026-11-30

## Contexto

El [ADR-0023](0023-almacen-sqlite-para-recompensas.md) fija que las asociaciones de recompensas se guardan en
`rewards.sqlite3` con un adaptador `syon-storage-sqlite` y transacciones, y deja la biblioteca Rust para este
ADR. La regla de dependencias de [AGENTS.md](../../AGENTS.md) exige para toda dependencia directa nueva un ADR,
una fila en `docs/deps.md` y `cargo deny` en verde. Los datos son pocos (decenas de filas) y se leen al
arrancar y al editar, así que el rendimiento no decide.

Se probó cada opción en una copia desechable del repositorio (2026-11-30, Rust 1.91, Linux): compilar un
`open_in_memory` con `select sqlite_version()` y ejecutar `cargo deny check` con el `deny.toml` actual.

| | `rusqlite 0.42.0` con `bundled` | `sqlite 0.37.3` con `bundled` |
|---|---|---|
| Publicada | 2026-11-11 (19 días) | 2026-09-23 (más de dos meses) |
| Versión de SQLite que incluye | 3.54.1 | 3.54.1 |
| Descargas recientes en crates.io | unos 71,7 millones | unos 357 mil |
| Paquetes nuevos en `Cargo.lock` | Con las funciones por defecto, 7 en una compilación nativa (`rusqlite`, `libsqlite3-sys`, `hashlink`, `foldhash`, `fallible-iterator`, `fallible-streaming-iterator`, `vcpkg`), más 2 solo para WebAssembly que figuran en el archivo (`sqlite-wasm-rs`, `rsqlite-vfs`); con `default-features = false`, 5 (sin `hashlink` ni `foldhash`) | 3 (`sqlite`, `sqlite3-sys`, `sqlite3-src`) |
| `cargo deny check licenses` con el `deny.toml` actual | **Falla con las funciones por defecto**: `foldhash` (licencia Zlib), que llega por `hashlink` y `hashbrown`. **Pasa con `default-features = false`** | Pasa |
| Transacciones | API propia (`Transaction`, `commit` y `rollback` al soltar) | Con sentencias `BEGIN`, `COMMIT` y `ROLLBACK` a mano |
| Tipos y errores | Conversión de tipos y un error por código de SQLite | API más básica, sin trait de conversión |

`hashlink` solo lo trae la función `cache` de `rusqlite` (una caché de sentencias preparadas), que está entre las
funciones por defecto y que este adaptador no necesita. La prueba desechable usó las funciones por defecto; al
implementar el parche 3 se repitió con `default-features = false` (2026-11-30, `cargo deny check` completo
sobre el árbol real) y la fila de arriba recoge las dos medidas.

Las dos compilan SQLite con un compilador de C (`bundled`), que ya usa el resto del árbol (`cc` ya está en el
`Cargo.lock`). Sin `bundled` dependerían de una `libsqlite3` del sistema, que Windows no trae.

## Decisión

Usar **`rusqlite` 0.42.0 con la función `bundled` y sin funciones por defecto**
(`default-features = false`, como el resto de dependencias del workspace), fijada con `=0.42.0` hasta
contrastarla, en un único crate, `syon-storage-sqlite`. La biblioteca solo la usa ese adaptador; `syon-app`, `syon-engine` y el
binario no dependen de ella.

Así **no entra `foldhash` y `deny.toml` no cambia**: no hace falta permitir la licencia Zlib, ni en la lista
general ni con una excepción. El autor había aceptado, si hiciera falta, permitirla solo para `foldhash` con
una excepción (`licenses.exceptions`) y no en `licenses.allow`; al no hacer falta, no se añade ninguna.

Se elige `rusqlite` por su uso (unas 200 veces más descargas recientes que `sqlite`, lo que suele traducirse en
más revisión y arreglos) y por una API de transacciones que evita escribir `BEGIN` y `COMMIT` a mano. El coste
es compilar C y cinco paquetes nuevos frente a tres.

## Alternativas consideradas

- **`sqlite` 0.37.3:** no toca `deny.toml` y añade 3 paquetes en vez de 5. Se descarta por su comunidad mucho
  menor y porque dejaría las transacciones y la conversión de tipos a mano.
- **`sqlx`:** asíncrona y con comprobación de consultas en compilación, pero arrastra un gestor de
  conexiones y muchas dependencias para una tabla pequeña.
- **SQLite como proceso externo (`sqlite3` en la línea de comandos):** evita compilar C, pero obliga a
  instalar y localizar un programa más y a pasar datos por texto.
- **Una `libsqlite3` del sistema (sin `bundled`):** no existe en Windows sin instalarla.

## Consecuencias

- `deny.toml` no cambia; `docs/deps.md` gana la fila de `rusqlite` en el mismo parche que la añade; el parche 3 del [diseño 008](../designs/008-recompensas.md) crea
  `syon-storage-sqlite` con `rewards.sqlite3`, transacciones y las asociaciones inválidas descartadas una a
  una.
- Activar una función por defecto de `rusqlite` que traiga `hashlink` (la función `cache`) haría fallar
  `cargo deny` por `foldhash` (Zlib): sería una decisión nueva, no una función que se active sin más.
- Compilar el adaptador necesita un compilador de C en cada plataforma, y la compilación de SQLite suma
  tiempo a una compilación limpia.
- La versión de SQLite queda fijada por la biblioteca, no por el sistema, y se actualiza con ella.
- Los avisos de seguridad de SQLite llegan por `cargo deny` (RustSec) a través de `libsqlite3-sys`.
