# WT-0.9.0_61: una sola base SQLite y nueva jerarquía de `~/.SYON`

## Contexto

[Issue #16](https://github.com/Andro2k/SYON/issues/16) (P99), decisiones en
[ADR-0048](../adr/0048-una-base-sqlite-y-jerarquia-de-syon.md).

## Cambios por capa

- `syon-storage-sqlite`: un esquema (`schema.rs`), tablas con prefijo, índice del historial y `migrate_legacy`.
- `syon-storage-credentials`: sección `[overlay]` en `credentials.toml`.
- `syon-engine`: `database_file` y `logs_dir`, `layout.rs` (migración), rutas de la voz.
- `syon-assets-http`: `cache/emotes` y `cache/gifs`.
- `syon-ui`: temas en memoria en `appearance.rs`.
- `syon-storage-toml`: `[overlay.widgets.emote_explosion]`, con lectura del sitio anterior.

## Diferencias con el issue

- La migración se decide por cada base antigua, no por la ausencia de `syon.sqlite3`.
- Los GIF (posteriores al issue) van a `cache/gifs` y los clips temporales a `cache/tts/clips`.
- Los temas copiados que el usuario editó se conservan. Un tema incrustado que borró vuelve a aparecer.

## Verificación

- `cargo fmt --all` en cada parche.
- `cargo test -p syon-storage-sqlite`: se corrió una vez, sobre una base anterior al rebase, con 56 pruebas
  correctas y 1 fallo que se corrigió después sin volver a ejecutarla.
- Sin ejecutar, a cargo del autor: compilación, clippy, pruebas, `xtask verify`, `xtask docs-check` y la prueba
  manual de la migración y de la recarga de temas.
