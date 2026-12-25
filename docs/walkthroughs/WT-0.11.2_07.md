# WT-0.11.2_07: cerrar la versión 0.11.2

## Contexto

El autor pide que la copia de `settings.toml` previa a importar se llame `settings.toml.bak` y preparar el release.
Base: `4846eb1` de `ui/0.11.2`. Agente: Claude-C.

## Cambios por capa

- `syon-engine` y `syon`: nombre de la copia y ayuda del comando; diseño 030 al día.
- Documentación: notas en `docs/releases/v0.11.2.md`. La versión ya era 0.11.2.

## Parches

1. `fix(import)`: nombre de la copia.
2. `chore(release)`: notas y este cierre.

## Archivos afectados

`crates/syon-engine/src/import.rs`, `crates/syon/src/cli.rs`, `docs/designs/030-importar-configuracion-de-minikick.md`,
`docs/releases/v0.11.2.md`, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `fmt`, `clippy --all-targets -D warnings` de `syon-engine` y `syon`, `docs-check` y `arch-check`.
- No ejecutados: pruebas del workspace, `deny` y `machete`. Los ejecuta la CI del PR.

## Riesgos conocidos

Las fotos de perfil de algunas cuentas pueden seguir sin verse: falta la causa (WT-0.11.2_02). Los controles
multimedia y la elección de salida no se han probado en Windows. Una copia `settings.toml.antes-de-importar`
anterior se queda donde está.

## Firma

Firmado: Claude-C · 2026-12-24 · base 4846eb1 · parches 0001 y 0002 · parcial: CI del PR y publicar el borrador
