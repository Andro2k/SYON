# WT-0.6.0_02: aceptación del diseño de overlays (F6)

## Contexto

El autor pidió avanzar con F6 y aclaró que los once widgets de MiniKick deben tener paridad funcional, que el
servidor use Axum y que los comandos de widgets puedan controlarse desde el chat por moderadores y streamer.
Al revisar el comportamiento de MiniKick (`e4d7502`) se confirmó que encuestas y mensajes fijados llegan de Kick.
El estado de esas funciones no está modelado todavía en SYON. El autor aprobó el diseño actualizado el 2026-11-30.
Después eligió Axum Router servido mediante Hyper/Hyper-util para conservar los límites HTTP del diseño. Base local:
`origin/master` en `6083c71`.

## Cambios

- **[Diseño 009](../designs/009-servidor-de-overlays.md):** amplía el alcance de tres a once widgets, documenta sus
  páginas y comportamientos, adopta Axum Router sobre Hyper/Hyper-util para configurar el parser HTTP, mantiene
  WebSocket, define el puerto
  `WidgetStateStore` y añade el almacenamiento SQLite para contadores y chatters diarios.
- Se documenta que la persistencia SQLite depende de P33 (elección de biblioteca) y P28 (adaptador F5). Las páginas
  pueden avanzar antes, pero la persistencia no se considera terminada hasta tener el adaptador y sus pruebas.
- **D1–D9:** alertas de eventos fuera y recompensas dentro; once widgets; WebSocket; Axum; emotes/color en
  `ChatMessage`; apariencia por URL y ajustes con insignias de texto; token separado; contrato de música en F6;
  comandos para moderadores y streamer, incluidos sus mensajes propios.
- **D10, decisión del autor:** reutilizar el adaptador SQLite compartido con F5 y almacenar el estado en
  `widgets.sqlite3`.
- [Paridad](../requirements/paridad.md): actualiza las dos filas de F6 para reflejar el alcance y las dependencias.
- [Estado](../estado.md): P36 queda hecho; P37 está en curso y su plan espera revisión antes del código.
- No se crearon ADR ni se añadieron dependencias: se registrarán al implementar el servidor.

## Archivos afectados

`docs/designs/009-servidor-de-overlays.md`, `docs/designs/README.md`, `docs/requirements/paridad.md`,
`docs/estado.md` y `docs/walkthroughs/WT-0.6.0_02.md`.

## Verificación ejecutada

- `git diff --check`: pasó sin errores.
- `cargo xtask docs-check`: pasó (`docs-check: sin problemas`).
- No hay cambios de código ni dependencias; `fmt`, `check`, `clippy`, pruebas, `arch-check`, `cargo deny` y
  `cargo machete` no aplican a esta actualización documental.
- No se exportaron archivos `.patch`: el autor pidió trabajar directamente en el checkout.

## Firma

Firmado: Copilot-V · 2026-11-30 · base 6083c71 · sin parches exportados · concluido
