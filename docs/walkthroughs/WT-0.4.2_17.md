# WT-0.4.2_17: puesta al día del 2026-11-29

## Contexto

Revisión de los pendientes y de lo ya construido contra el código, tras cerrar P13, P14, P22 y P23. Base:
`origin/master` en `f68c211`. Solo toca documentación; el código no cambia.

## Qué se comprobó

- **Código frente a documentación:** el workspace tiene diez crates y `syon-engine` no tiene todavía el
  trabajador del TTS, lo que coincide con P4 (hechos los parches 1 a 5 de 8). Los frentes y pendientes de
  `docs/estado.md` coinciden con los walkthroughs `WT-0.4.2_01` a `_16`.
- **Validación completa de `origin/master`** (Linux, Rust 1.91.1, `libasound2-dev` instalada): `./validar.sh` con
  `clippy`, `test`, `docs-check`, `arch-check`, `fmt`, `deny`, `deny-prototipo` y `machete` en verde y
  **456 pruebas aprobadas, 0 fallidas**. Es la primera vez que corre aquí el crate de audio (`syon-tts-rodio`),
  antes excluido por falta de la librería del sistema.

## Cambios

- **`docs/estado.md`:** fecha de la última actualización (2026-11-29). El seguidor de Kick (P23) figuraba como
  pendiente de implementar en dos sitios y ya está implementado; solo falta verlo en vivo. P16 pasa de «En
  curso» a «Bloqueado»: el plazo de escritura está hecho y lo que falta (el *jitter*) espera la decisión de si
  entra `rand`. En «Cómo retomar», cómo instalar `cargo-deny` y `cargo-machete`: con `cargo install` no
  compilan con Rust 1.91.1 (`cargo-deny` 0.22.2 pide 1.95 y `cargo-machete` 0.10.1 falla con
  `Path::is_empty`), y `cargo +stable install ... --locked` los compila sin tocar el toolchain del
  repositorio; también que apt necesita `apt-get update` antes de encontrar `libasound2-dev`.
- **`README.md`:** tras P22 decía que los ids de los ajustes evitan la consulta a Kick. Ahora se hace una vez y
  se avisa en el registro si no coinciden.
- **`docs/requirements/paridad.md`:** la fila de Kick menciona el seguidor implementado y pendiente de verlo.

## Parches

- `0001-docs-estado-anotar-el-frente-de-la-puesta-al-d-a-del.patch`
- `0002-docs-poner-al-d-a-estado-README-y-paridad-tras-P13-P.patch`
- `0003-docs-walkthrough-cerrar-la-puesta-al-d-a-del-2026-11.patch`

## Verificación ejecutada

- `xtask docs-check` en cada commit del conjunto y `fmt --check`. Al ser solo documentación, el resto
  coincide con la validación completa de `f68c211` de arriba.

## Estado de los pendientes tras esta revisión

- **Autor:** P7 (inicio de sesión desde cero y eventos en vivo), P9 (ADR-0019), P19 (`founder` sin
  `subscriber`), y confirmar en vivo P22 y P23.
- **Decisiones del autor:** P3, P18, P21 y P24, y la de `rand` que desbloquea P16.
- **Libres:** P5 (diseño de F5, recompensas) y P12 (Kokoro, coordinado con P4).
- **En curso:** P4 (TTS), siguiente el parche 6 en `syon-engine`.
- **Bloqueado:** P11, que depende de la interfaz de F9, y P16 (*jitter*).
- **Cerrados:** P1, P2, P6, P8, P10, P13, P14, P15, P17, P20, P22 y P23.
