# WT-0.9.0_42: panel de inicio y tema Rosa Pastel (P96)

## Contexto

El autor pidió un tema rosado pastel, claro y oscuro, y el dashboard, tomando MiniKick como referencia. Base: `d6b1e04`
(`master`).

## Cambios por capa

- **Temas**: `assets/themes/rosa-pastel.json`. Los temas nuevos se copian también a una carpeta `themes` ya existente,
  anotando los copiados en `themes/.instalados` para no reponer los borrados.
- **`syon-ui`**: `SessionStats` cuenta mensajes, participantes y comandos pedidos; `DashboardView` es la pantalla inicial.

## Archivos afectados

`assets/themes/{rosa-pastel.json,README.md}`, `assets/i18n/es/{dashboard,nav}.ftl`,
`crates/syon-ui/src/{appearance,models,router,shell}.rs`, `crates/syon-ui/src/views/{dashboard,mod}.rs`.

## Verificación

- `cargo fmt --all --check` y contraste del texto de ambos temas (mínimo 4,7:1).
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas, `xtask docs-check`, `xtask arch-check`,
  `deny`, `machete` y revisión en pantalla.

## Limitaciones

Los contadores son de la sesión y no se guardan. Seguidores, categoría y fecha de creación de MiniKick no están porque
SYON no consulta esos datos.
