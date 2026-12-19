# WT-0.10.1_13: `cargo xtask verify --notify` avisa al terminar

## Contexto

`cargo xtask verify` tarda varios minutos y el autor quería enterarse de cuándo termina sin mirar la terminal. Se pidió una
notificación que funcione también desde la tarea de Zed. Se apoya en los parches de notificaciones (WT-0.10.1_12) para no
chocar en `docs/estado.md`. Base: `c1c8f41` (`ui/design-system`).

## Cambios por capa

- **`xtask` (`notify.rs`, nuevo):** `finished(success, elapsed)` manda la notificación del sistema con la herramienta de cada
  uno: PowerShell (aviso de Windows) en Windows, `osascript` en macOS y `notify-send` en Linux. El título y el texto van en
  variables de entorno (`SYON_NOTIFY_TITLE`, `SYON_NOTIFY_MESSAGE`) para no escapar nada. Solo usa la biblioteca estándar:
  no añade dependencias. Si no se puede enviar, escribe el motivo en la terminal y hace sonar la campanilla.
- **`xtask` (`verify.rs`, `main.rs`):** `verify::run` ahora mide el tiempo y, con `--notify`, avisa al terminar, bien o mal. Los
  pasos de siempre pasaron a `run_steps`, que devuelve si todo pasó. El código de salida no depende del aviso. `--jobs` sigue
  igual.
- **`.zed/tasks.json`:** tarea nueva «xtask verify (con aviso al terminar)»; la anterior no cambia.
- **`AGENTS.md`:** una frase que documenta la opción.

## Corrección incluida

El autor pasó `cargo test` de `syon-ui` sobre las notificaciones (WT-0.10.1_12): 168 pruebas pasaron y 2 fallaron en `router.rs`
(`cada_destino_aparece_una_sola_vez_en_la_barra_lateral` y `los_titulos_son_distintos_y_no_estan_vacios`, `left: 11, right: 10`),
porque contaban diez pantallas y con Notificaciones son once. Se corrige en un parche aparte (`fix(ui)`): las dos pasan a esperar
once. De paso queda comprobado que `syon-ui` compila con `IconName::Bell`, `theme.success` y `theme.warning`.

## Decisiones

- Es una opción (`--notify`) y no el comportamiento por defecto: la CI y las IA no deben lanzar procesos de aviso.
- Se usa el identificador de aplicación de PowerShell para que Windows muestre el aviso sin registrar SYON; con el modo
  «No molestar» activo, Windows lo guarda sin mostrarlo.

## Archivos afectados

`xtask/src/{notify.rs,verify.rs,main.rs}`, `.zed/tasks.json`, `AGENTS.md` y `docs/`.

## Verificación

- `cargo fmt --all --check`: pasa.
- `cargo clippy -p xtask`, `cargo test -p xtask` (dos pruebas nuevas de los textos), `docs-check`, `arch-check`, `deny`, `machete`
  y el aviso real en Windows: no ejecutados: los ejecuta el autor (P130).

## Riesgos conocidos

- El script de PowerShell no se probó en Windows: es lo primero que puede fallar. Si falla, `verify` lo dice en la terminal y
  sigue su camino.

## Firma

Firmado: Claude-C · 2026-12-18 · base c1c8f41 · parches 0003 y 0004 sobre los de notificaciones · parcial: falta compilar y probar en Windows (P130)
