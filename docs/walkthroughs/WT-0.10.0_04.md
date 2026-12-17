# WT-0.10.0_04: barra inferior de estado

## Contexto

Segunda parte de lo que era P74, ahora P113. El autor confirmó con una captura el chat vacío y las flechas del
historial, y que `verify`, `deny` y `machete` pasaron sobre los parches anteriores. Base: `dacc579`.

## Cambios por capa

- **`syon-ui`:** barra inferior con la pista que suena (o en pausa) a la izquierda y el contador del chat y las
  plataformas a la derecha; se quitan de la barra superior.
- **`assets/i18n`:** `status-music-idle` y `status-music-paused`.

## Parches

0001 barra inferior; 0002 este cierre.

## Archivos afectados

`crates/syon-ui/src/shell.rs`, `crates/syon-ui/src/status.rs`, `assets/i18n/es/nav.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check` y `cargo xtask docs-check`: correctos.
- Compilación, pruebas y `verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

Sin compilar ni ver en pantalla. La reserva y el cambio van sin parche de reserva previo: se entregan juntos.

## Firma

Firmado: Claude-B · 2026-12-17 · base dacc579 · parches 0001 y 0002 · concluido
