# ADR-0024: Biblioteca de SQLite para las recompensas

- Estado: Propuesta (2026-11-30); a la espera de que el autor elija la biblioteca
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
| Paquetes nuevos en `Cargo.lock` | 7 en una compilación nativa (`rusqlite`, `libsqlite3-sys`, `hashlink`, `foldhash`, `fallible-iterator`, `fallible-streaming-iterator`, `vcpkg`), más 2 solo para WebAssembly que figuran en el archivo (`sqlite-wasm-rs`, `rsqlite-vfs`) | 3 (`sqlite`, `sqlite3-sys`, `sqlite3-src`) |
| `cargo deny check licenses` con el `deny.toml` actual | **Falla**: `foldhash` (licencia Zlib), que llega por `hashlink` y `hashbrown` | Pasa |
| Transacciones | API propia (`Transaction`, `commit` y `rollback` al soltar) | Con sentencias `BEGIN`, `COMMIT` y `ROLLBACK` a mano |
| Tipos y errores | Conversión de tipos y un error por código de SQLite | API más básica, sin trait de conversión |

Las dos compilan SQLite con un compilador de C (`bundled`), que ya usa el resto del árbol (`cc` ya está en el
`Cargo.lock`). Sin `bundled` dependerían de una `libsqlite3` del sistema, que Windows no trae.

## Decisión propuesta

Usar **`rusqlite` 0.42.0 con la función `bundled`**, fijada con `=0.42.0` hasta contrastarla, en un único
crate, `syon-storage-sqlite`. La biblioteca solo la usa ese adaptador; `syon-app`, `syon-engine` y el
binario no dependen de ella.

Esto exige **añadir `Zlib` a la lista de licencias permitidas de `deny.toml`**. Zlib es permisiva y aprobada
por la OSI, y solo entraría por `foldhash`. Es una decisión de política del autor, por eso este ADR queda en
«Propuesta» hasta que la acepte.

Se elige `rusqlite` por su uso (unas 200 veces más descargas recientes que `sqlite`, lo que suele traducirse en
más revisión y arreglos) y por una API de transacciones que evita escribir `BEGIN` y `COMMIT` a mano. El coste
es una licencia más en `deny.toml` y siete paquetes nuevos frente a tres.

## Alternativas consideradas

- **`sqlite` 0.37.3:** no toca `deny.toml` y añade 3 paquetes en vez de 7. Se descarta como primera opción
  por su comunidad mucho menor y porque dejaría las transacciones y la conversión de tipos a mano; sigue
  siendo una opción válida si el autor prefiere no añadir `Zlib`.
- **`sqlx`:** asíncrona y con comprobación de consultas en compilación, pero arrastra un gestor de
  conexiones y muchas dependencias para una tabla pequeña.
- **SQLite como proceso externo (`sqlite3` en la línea de comandos):** evita compilar C, pero obliga a
  instalar y localizar un programa más y a pasar datos por texto.
- **Una `libsqlite3` del sistema (sin `bundled`):** no existe en Windows sin instalarla.

## Consecuencias

- Si el autor acepta `rusqlite`: `deny.toml` permite `Zlib`; `docs/deps.md` gana la fila de `rusqlite` en el
  mismo parche que la añade; el parche 3 del [diseño 008](../designs/008-recompensas.md) crea
  `syon-storage-sqlite` con `rewards.sqlite3`, transacciones y las asociaciones inválidas descartadas una a
  una.
- Si el autor prefiere `sqlite`: no cambia `deny.toml`, y este ADR se corrige antes de implementar.
- Compilar el adaptador necesita un compilador de C en cada plataforma, y la compilación de SQLite suma
  tiempo a una compilación limpia.
- La versión de SQLite queda fijada por la biblioteca, no por el sistema, y se actualiza con ella.
- Los avisos de seguridad de SQLite llegan por `cargo deny` (RustSec) a través de `libsqlite3-sys`.
