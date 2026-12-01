# WT-0.6.0_03: plan de implementación de overlays (F6)

## Contexto

P37 retoma la implementación de F6 después de aceptar el diseño 009. El autor eligió Axum Router servido mediante
Hyper/Hyper-util para conservar los límites de 8 KiB para cabeceras y 5 s para lectura. La persistencia sigue
condicionada a P33 (biblioteca SQLite) y P28 (adaptador compartido).

## Cambios

- Se actualizó el diseño 009 para documentar el transporte HTTP elegido y se sincronizaron su estado con el índice,
  las filas F6 de paridad y el cierre de P36 en WT-0.6.0_02.
- Se creó [el plan de implementación F6](../superpowers/plans/2026-11-30-servidor-de-overlays.md), que divide
  modelos, traducción de eventos, settings/token, persistencia, servidor, páginas, wiring del engine y CLI en tareas
  verificables. El plan mantiene explícitos los bloqueos P33/P28 y las pruebas en vivo con OBS.
- El plan recibió aprobación del autor. No se modificó código de producto ni se añadieron dependencias.

## Archivos afectados

`docs/designs/009-servidor-de-overlays.md`, `docs/designs/README.md`, `docs/requirements/paridad.md`,
`docs/estado.md`, `docs/walkthroughs/WT-0.6.0_02.md`, `docs/walkthroughs/WT-0.6.0_03.md` y
`docs/superpowers/plans/2026-11-30-servidor-de-overlays.md`.

## Verificación ejecutada

- `git pull --ff-only`: al día antes de continuar.
- `cargo xtask docs-check`: pasó (`docs-check: sin problemas`).
- `git diff --check`: pasó sin errores.
- No aplican `fmt`, `check`, `clippy`, pruebas, `arch-check`, `cargo deny` ni `cargo machete`: no hay cambios de
  código ni dependencias.
- No se exportaron archivos `.patch`, según la preferencia del autor.

## Pendiente

P37 queda pausado: P28 está pausado bajo Claude-D y comparte archivos de manifiestos, `syon-app/src/lib.rs`,
`syon-engine/src/lib.rs` y documentación de dependencias/estado. Hace falta que el autor resuelva ese solapamiento
antes de iniciar código. P33/P28 siguen siendo además requisitos para la persistencia; F6 no se cierra sin su
integración y el contraste de las catorce fuentes de navegador en OBS.

## Firma

Firmado: Copilot-V · 2026-11-30 · base 6083c71 · sin parches exportados · parcial: P28 en pausa y solapado; falta resolución del autor antes del código
