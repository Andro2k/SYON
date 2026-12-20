
# WT-0.10.1_33: retirar los temas Tokyo

## Contexto

El autor pidió el 2026-12-20 quitar los temas Tokyo (Night, Storm y Moon) porque se parecen a los de Catppuccin. Base: `3e730ea`
de `ui/design-system`.

## Cambios por capa

- **`syon-ui` (`appearance.rs`):** `DEFAULT_THEMES` pasa de seis a cinco conjuntos y deja de incrustar `tokyonight.json`.
- **`assets/themes/`:** se borra `tokyonight.json` y el `README.md` pasa a decir cinco conjuntos, sin la fila de Tokyo.
- **`assets/i18n/es/settings.ftl`:** «Temas incluidos» (Créditos) nombra los cinco conjuntos reales, que el texto anterior no
  recogía del todo: Catppuccin, Gruvbox, macOS Classic y Mellifluous, de gpui-kit, y Rosa Pastel, de SYON.
- **`docs/adr/0044-…`:** nota de actualización al final; el texto aceptado no se reescribe.

Quien tuviera elegido un tema Tokyo en `[ui] theme` no pierde nada: `apply_theme` ya sigue al del sistema cuando el nombre no
existe y lo anota en el registro. Las copias sin editar que dejaron versiones antiguas en la carpeta `themes` se borraron al
arrancar con la marca `.instalados`; una copia editada seguiría siendo un tema del usuario.

## Archivos afectados

`crates/syon-ui/src/appearance.rs`, `assets/themes/tokyonight.json` (borrado), `assets/themes/README.md`,
`assets/i18n/es/settings.ftl`, `docs/adr/0044-preferencias-de-la-interfaz-y-carpeta-de-temas.md` y este walkthrough.

## Verificación

Revisión del diff y búsqueda de `tokyo` en `crates/`, `assets/` y `docs/` (solo quedan los walkthroughs e ADR históricos). No se
ejecutaron `cargo check`, `clippy`, `cargo test -p syon-ui` ni `cargo xtask docs-check`: el entorno de la IA no tiene Rust. Falta
que el autor compile y compruebe en Windows que la galería de Apariencia muestra 12 temas más «Sistema» (Catppuccin 4,
Gruvbox 2, macOS Classic 2, Mellifluous 2 y Rosa Pastel 2).

## Pendiente

La fila para `docs/estado.md` la integra quien coordina (propuesta en el mensaje de entrega).

## Firma

Firmado: Claude-C · 2026-12-20 · base 3e730ea · parches 0001 y 0002 · completo
