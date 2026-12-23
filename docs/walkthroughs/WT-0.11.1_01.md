# WT-0.11.1_01: preparar la versión 0.11.1

## Contexto

El autor pidió publicar la 0.11.1. No hay ninguna release de la aplicación publicada y la web descarga la última publicada. Base: `d9f8e6c` de `ui/design-system`. Agente: Claude-B.

## Cambios por capa

- Workspace: versión 0.11.1 en `Cargo.toml` y en los crates propios de `Cargo.lock` (editado a mano, sin mover dependencias).
- Documentación: notas en `docs/releases/v0.11.1.md`.

## Parches

1. `docs(estado)`: abrir el frente.
2. `chore(release)`: preparar la versión 0.11.1.
3. `docs(walkthroughs)`: cerrar este walkthrough.

## Archivos afectados

Los de arriba, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `Cargo.toml` y `Cargo.lock` se leen como TOML y coinciden en la versión.
- No ejecutados: `fmt`, `clippy`, `test`, `xtask`, `deny` y `machete`. Los ejecuta la CI del PR.

## Riesgos conocidos

`syon-ui` sigue sin compilarse desde WT-0.11.0_06: la CI del PR debe pasar antes de mezclar.

## Firma

Firmado: Claude-B · 2026-12-23 · base d9f8e6c · parches 0001 a 0003 · parcial: CI del PR y publicar el borrador
