# WT-0.9.0_57: la clave de GIPHY pasa al entorno

## Contexto

El autor pidió definir las credenciales de GIPHY en el `.env` que carga antes de ejecutar.

## Cambios por capa

- `syon`: lee `SYON_GIPHY_API_KEY`, `SYON_GIPHY_RATING` y `SYON_GIPHY_MIN_ROLE` y llama a `Engine::start_gifs`.
- `syon-engine`: recibe la configuración en lugar de leerla de disco.
- `syon-storage-credentials`: se retira la lectura de `giphy.toml`. Un `giphy.toml` existente se puede borrar.

## Verificación

`cargo fmt --all` aplicado. **No ejecutado, lo ejecuta el autor:** compilación, clippy, pruebas, `docs-check`,
`arch-check`, `deny` y `machete`.
