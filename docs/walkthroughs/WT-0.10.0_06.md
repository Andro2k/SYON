# WT-0.10.0_06: aviso legal, diseño 028 y cierre de P7, P35 y P55

## Contexto

El autor pidió ayuda con las condiciones de las plataformas antes de publicar. Base: `f0910bc` de `ui/design-system`.
Esto no es asesoría legal.

## Cambios

Solo documentación:

- `docs/aviso-legal.md` y su enlace en `README.md`.
- [Diseño 028](../designs/028-twitch-como-cliente-publico.md), propuesto, con su fila y el pendiente P116.
- P7, P35 y P55 pasan a `docs/pendientes-hechos.md`.

## Parches

`0001` reserva, `0002` cierre de pendientes, `0003` aviso, `0004` diseño y `0005` este walkthrough.

## Verificación

Reglas de `docs-check` (`xtask/src/docs_check.rs`) sobre un clon limpio con los parches: 0 problemas, compiladas con
Rust 1.85 porque el entorno no tiene la 1.100. No ejecutados: `cargo xtask docs-check` como orden, `arch-check` (no
hay cambios de código) y `cargo xtask verify`, que lo ejecuta el autor.

## Riesgos conocidos

- El aviso no autoriza nada: la música con cliente propio sigue en conflicto con las condiciones de YouTube.
- No se pudo leer el Kick Developer Agreement; lo revisa el autor.

## Firma

Firmado: Claude-C · 2026-12-17 · base f0910bc · parches 0001 a 0005 · concluido
