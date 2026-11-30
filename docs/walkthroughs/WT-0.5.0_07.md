# WT-0.5.0_07: recompensas de F5, modelo, servicio y propuesta de SQLite (P28, parcial)

## Contexto

Primer tramo de P28, el plan de parches del [diseño 008](../designs/008-recompensas.md). Al sincronizar vi que
el autor había aceptado el diseño él mismo y había cambiado D1 a SQLite ([ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md)),
no a TOML como proponía el diseño original. Mandó el repositorio: descarté mis dos parches de aceptación
(daban D1 por TOML) y rehíce el de `docs/estado.md`. Base: `origin/master` en `91b8e4c`.

## Cambios por capa

- **`syon-app` (`rewards.rs`):** `RewardKey` (plataforma y título recortado y sin mayúsculas), `MediaKind`
  por extensión, `RewardMapping` validado, `RewardAlert`, `RewardBook` (busca, sustituye y quita; con una
  clave repetida gana la primera) y los puertos `RewardStore`, `AlertOverlay` y `ThumbnailGenerator`, con el
  nombre estable de la miniatura en la caché. 40 pruebas en el crate, 11 nuevas.
- **`syon-engine` (`rewards.rs`):** `RewardService` suscribe el consumidor `rewards` al bus; con un canje busca
  la asociación, comprueba el archivo en `spawn_blocking` y llama a `AlertOverlay::show`. `reload` sustituye
  las asociaciones sin parar el servicio. `LogOverlay` registra la alerta hasta que exista F6. Ocho pruebas
  nuevas; el usuario y el texto del canje no llegan a la alerta.
- **Documentación:** [ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md), en estado «Propuesta».

## Desviaciones del diseño

- `RewardStore::load` devuelve `RewardsLoad` (las asociaciones válidas y un aviso por cada descartada), no un
  `Vec`: el diseño pide que una inválida no impida cargar las demás y con un `Vec` no habría dónde avisar.
- El diseño decía «el resto, vídeo» y a la vez «una extensión desconocida se rechaza»; son incompatibles.
  `MediaKind` admite una lista explícita de vídeo (mp4, webm, mov, mkv, avi, m4v) y rechaza lo demás.
- Los valores fuera de rango (volumen, escala, duración cero) **se rechazan** al crear la asociación en vez de
  acotarse, y una duración solo se admite para una imagen. Es más estricto que el comentario del diseño.
- `RewardService` y `LogOverlay` son públicos y **no están cableados en `Engine::start`**: el cableado necesita
  el almacén, que espera a la biblioteca de SQLite.

## ADR-0024 y por qué se pausa aquí

El ADR-0023 deja la biblioteca para otro ADR, y la regla de dependencias pide ADR, fila en `deps.md` y
`cargo deny` en verde antes de añadirla. Probé `rusqlite` 0.42.0 y `sqlite` 0.37.3, las dos con `bundled`, en
una copia desechable. Compilan y traen SQLite 3.54.1, pero `rusqlite` hace fallar `cargo deny check licenses`
por `foldhash` (Zlib), y permitir esa licencia es una decisión de política del autor. No añadí ninguna
dependencia. El adaptador, `syon rewards` y el cableado dependen de esa elección (P33).

## Parches

- `0001-docs-estado-tomar-P28-el-plan-de-parches-de-las-reco.patch`
- `0002-feat-app-modelo-y-puertos-de-las-recompensas-del-dis.patch`
- `0003-feat-engine-servicio-de-recompensas-que-manda-las-al.patch`
- `0004-docs-adr-proponer-la-biblioteca-de-SQLite-para-las-r.patch`
- `0005`, este cierre.

## Archivos afectados

`crates/syon-app/src/{rewards,lib}.rs`, `crates/syon-engine/src/{rewards,lib}.rs`,
`docs/adr/{0024-biblioteca-sqlite-para-recompensas.md,README.md}` y `docs/estado.md`.

## Verificación ejecutada

- Linux, Rust 1.91.1, en un clon limpio de `origin/master` (`91b8e4c`) con los parches 0001 a 0004 aplicados con
  `git am` sin `-3` y su propio `target`: `./validar.sh` con fmt, clippy `-D warnings`, `test --workspace
  --locked` con **502 pruebas aprobadas, 0 fallidas**, `docs-check`, `arch-check`, `cargo deny` (workspace y
  prototipo) y `cargo machete`, todos en verde. El parche 0005 solo toca documentación y se repitió `docs-check`.
- Dos pruebas de mutación del servicio: con `reload` sin efecto, y con la plataforma ignorada al buscar, las
  pruebas fallan; con el código original pasan.
- Las cifras del ADR (versiones, fechas, paquetes nuevos del `Cargo.lock`, licencias) se midieron en la copia
  desechable el 2026-11-30; las descargas salen de la API de crates.io ese día.

## Límites

- No se probó ningún canje en vivo: sin overlay (F6) ni almacén no hay nada que ver en una consola.
- La CI de Windows no se ejecutó. La compilación de `bundled` de SQLite en Windows no se probó.
- Nada de lo de P28 que depende de SQLite está hecho: adaptador, `syon rewards`, cableado en `Engine::start`.

## Firma

Firmado: Claude-D · 2026-11-30 · base 91b8e4c · parches 0001 a 0005 · parcial: faltan el adaptador `syon-storage-sqlite` (parche 3 del plan), `syon rewards` con el cableado en `Engine::start` (5) y el cierre de F5 (7), que esperan la elección de la biblioteca (P33); las miniaturas (6) son de F9
