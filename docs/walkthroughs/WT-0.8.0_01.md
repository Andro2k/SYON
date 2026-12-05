# WT-0.8.0_01: diseño 014 de webhooks salientes (F8) y cierre de F6

## Contexto

El autor dio por funcionando y cerrados el 2026-12-04 el contraste de las recompensas en OBS (P51) y el avatar del
shoutout (P52), con lo que F6 queda cerrada, y pidió seguir con F8. Las reglas de `AGENTS.md` piden un diseño antes
del código, así que este cambio solo escribe el diseño 014 y deja el plan para cuando el autor lo acepte (P53).

La paridad sale del código de MiniKick en `e4d7502` (`backend/services/webhooks/`, `backend/workers/webhook_delivery_worker.py`,
`backend/config/webhook_endpoint_store.py` y `concepts_brief.md`). No se copia código.

## Cambios

- **Estado:** F6 pasa a cerrada, P51 y P52 a «Hecho» (P52 sin cambios de código: el widget sigue sin avatar), la
  fase F8 se anota y se abren P53 (decisiones del autor) y P54 (el plan, bloqueado por P53).
- **Paridad:** las filas de overlays y widgets dejan de depender de P51 y P52; la fila de webhooks apunta al diseño.
- **Diseño:** [diseño 014](../designs/014-webhooks-salientes.md), `Propuesta`: destinos con firma HMAC-SHA256, formato
  genérico y de Discord, cola con dos carriles, reintentos con retroceso aleatorio y pausa por destino, un adaptador
  nuevo `syon-webhook-reqwest`, `webhooks.toml` para los secretos y `syon webhooks` en el binario.
- **Sin código:** no cambia ningún crate, ni dependencias, ni `Cargo.lock`.

## Parches

1. `docs(estado): cerrar F6 y reservar el frente de F8`
2. `docs(paridad): dejar F6 contrastada en OBS`
3. `docs(design): proponer el diseño 014 de webhooks salientes`

## Archivos afectados

- `docs/estado.md`
- `docs/requirements/paridad.md`
- `docs/designs/014-webhooks-salientes.md` (nuevo) y `docs/designs/README.md`
- `docs/walkthroughs/WT-0.8.0_01.md`

## Verificación

Sobre un clon limpio de `origin/master` (`e4e8cf3`), con los tres parches aplicados con `git am` sin `-3` y un
`target` propio:

- `cargo fmt --all --check`: sin diferencias.
- `cargo xtask docs-check`: sin problemas.
- `cargo xtask arch-check`: sin problemas (15 crates).

**No ejecutadas:** `cargo clippy`, `cargo test --workspace --locked`, `cargo deny` y `cargo machete`. El cambio es solo
de documentación (no toca ningún `.rs`, `Cargo.toml` ni `Cargo.lock`), y compilar el workspace entero necesita las
bibliotecas de sherpa-onnx y las herramientas de dependencias, que este entorno no tiene instaladas.

## Riesgos conocidos

- Dos hechos del dominio condicionan el diseño y el autor debe confirmarlos en D3: SYON no modela `cheer`, `raid`,
  `goal` ni `command`, y el seguidor de Kick llega como el total de la meta, no como un aviso por persona.
- El diseño añade una dependencia (`hmac`) que no existe hasta que el autor la acepte con su ADR.
- P52 se cerró sin cambios: si el autor quiere el avatar, hay que abrir un pendiente nuevo.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-04 · base e4e8cf3 · parches 0001 a 0003 · concluido
