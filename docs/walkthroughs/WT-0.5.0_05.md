# WT-0.5.0_05: corregir referencias documentales desactualizadas

## Contexto

La revisión de `docs/` encontró una decisión de TTS pendiente que ya se había tomado, una referencia
obsoleta al pendiente de recompensas y una descripción incompleta de lo que falta para TTS.

## Cambios

- `docs/00-vision.md`: indica que Kokoro ya fue elegido y que otros motores quedan diferidos.
- `docs/designs/008-recompensas.md`: aclara que P5 originó el diseño y está hecho; la aceptación sigue
  pendiente en P27.
- `docs/requirements/paridad.md`: incluye tanto el comando `syon tts` como activar la lectura desde `run`
  entre lo pendiente de P29.
- `docs/estado.md`: actualiza la fecha y cierra este frente.

## Parches

- No se pudieron crear commits ni exportar parches `git format-patch`: el entorno denegó la escritura de
  `.git/index` (`Permission denied`). Los cambios quedan aplicados en el árbol de trabajo para revisión;
  la exportación queda anotada en P31 de `docs/estado.md`.

## Archivos afectados

- `docs/00-vision.md`
- `docs/designs/008-recompensas.md`
- `docs/requirements/paridad.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_05.md`

## Verificación

- `cargo xtask docs-check`: correcto (`docs-check: sin problemas`).
- `git diff --check`: correcto.
- No se ejecutaron pruebas: el cambio solo modifica documentación.

## Riesgos conocidos

- La exportación de los cambios como parches numerados queda pendiente de P31.

## Firma

Firmado: Codex-V · 2026-11-30 · base 1eb38cd · sin parches · parcial: exportación pendiente en P31 por permisos de `.git/index`
