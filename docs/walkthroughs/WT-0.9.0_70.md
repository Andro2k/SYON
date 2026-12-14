# WT-0.9.0_70: revisión de la documentación

## Contexto

El autor verificó en vivo el 2026-12-13 la música, las recompensas, los webhooks y las miniaturas, y pidió
corregir la documentación repetida o errónea.

## Cambios

- Números repetidos: voces descargables pasa a ADR-0049, `!gif` a diseño 018 y las conexiones de `pendientes-hechos.md` a P100.
- Enlace roto en el README de `syon-tts-supertonic`.
- P38, P40, P66, P68 y P83 pasan a `pendientes-hechos.md`; el diseño 008 queda como Implementado.
- `README.md`, `AGENTS.md`, `docs/estado.md` y el README de `syon-ui` dejan de describir fases ya superadas.

## Archivos

Documentación y comentarios de `crates/` que enlazaban los archivos renombrados.

## Verificación

Comprobación de enlaces relativos y números repetidos, y `git am` sobre un clon limpio. `cargo xtask docs-check` no se
ejecutó (sin toolchain de Rust); no se compiló ni se ejecutaron pruebas.

Firmado: Claude-C · 2026-12-13 · base 8259f7c · parches 0001 y 0002 · concluido
