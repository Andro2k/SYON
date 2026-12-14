# WT-0.10.0_01: diseño de la distribución (F10)

## Contexto

F10 pide instalar y actualizar SYON en Windows. El autor eligió Inno Setup con actualizador propio y que la persona
no descargue nada aparte. Base: `ffbae3b` de `ui/design-system`.

## Cambios por capa

Solo documentación; no hay cambios de código ni dependencias.

- [Diseño 020](../designs/020-distribucion.md) (entró como 019): instalador, modelo de voz, release, firma, actualizador, decisiones
  D1 a D8 y plan de parches. Propuesto.
- [ADR-0050](../adr/0050-instalador-inno-setup-y-actualizador-propio.md): propuesto.
- [Estado](../estado.md): F10 pasa a «En diseño» y se abrió un pendiente para aceptar D1 a D8, ya cerrado.

## Parches

1. `docs(estado): reservar el diseño de distribución (F10)`
2. `docs(design): proponer el diseño 019 (hoy 020) de distribución y el ADR-0050`
3. `docs(walkthrough): cerrar el diseño de distribución`

## Archivos afectados

`docs/designs/020-distribucion.md`, `docs/designs/README.md`,
`docs/adr/0050-instalador-inno-setup-y-actualizador-propio.md`, `docs/adr/README.md`, `docs/estado.md` y este archivo.

## Verificación

Sobre un clon limpio de `ffbae3b` con los tres parches aplicados con `git am`:

- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`.
- No ejecutados, por no haber cambios de código ni de dependencias: `clippy`, `test`, `deny` y `machete`.

## Riesgos conocidos

El comportamiento de Inno Setup ante una descarga fallida y la firma del desinstalador no están probados (diseño
020, sección 7).

## Firma

Firmado: Claude-B · 2026-12-14 · base ffbae3b · parches 0001 a 0003 · concluido
