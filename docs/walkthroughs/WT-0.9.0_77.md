# WT-0.9.0_77: pantalla de Registro

## Contexto

Parches 1 y 2 del [diseño 019](../designs/019-registro-y-reportes.md): ver `syon.log` dentro de la
aplicación. Reportes queda para los parches siguientes.

## Cambios por capa

- `syon-engine`: `log_reader.rs` separa el registro por ejecuciones y lo filtra.
- `syon-ui`: pantalla `views/logs.rs`, destino «Registro» en el pie de la barra lateral y textos en
  `assets/i18n/es/logs.ftl`.
- Documentación: diseño 019, su índice y `docs/estado.md`.

## Verificación

- Las 3 pruebas de `log_reader` y `clippy-driver -D warnings`, compilando el módulo aislado con Rust 1.97.
- `rustfmt --edition 2024` en los crates tocados.
- No ejecutado: `clippy` y `test` de `syon-engine` y `syon-ui` con la toolchain 1.100.1, y
  `cargo xtask verify`; los ejecuta el autor. **La pantalla no se ha compilado.**

## Riesgos conocidos

- Cada cambio del archivo relee hasta dos archivos de 16 MB en segundo plano.
- Las filas muestran la primera línea; la entrada completa se ve al elegirla.

## Firma

Firmado: Claude-D · 2026-12-14 · base 62d642c · parches 0001 a 0004 · parcial: falta compilar y probar la interfaz
