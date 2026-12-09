# WT-0.9.0_18: recursos en `assets/` y revisión de la interfaz

## Contexto

El autor pidió revisar la interfaz, decir si hacía falta i18n con YAML y reunir fuentes, iconos, textos y temas en una
carpeta `assets/` en la raíz (P79).

## Cambios por capa

- **Recursos** ([ADR-0041](../adr/0041-recursos-de-la-aplicacion-en-assets.md)): textos en `assets/i18n/es/`; icono en
  `assets/icons/syon.ico` y su original en `assets/icons/syon-1024.png`; `fonts/` y `themes/` solo con README.
- **`syon-ui`**: `build.rs` lee `../../assets/i18n`.
- **`syon`**: `syon.rc` y `build.rs` apuntan a `../../assets/icons/syon.ico`.
- **Documentación**: ADR-0041, notas en ADR-0038 y 0040, `docs/deps.md`, `AGENTS.md`, README de `syon-ui` y estado.

## i18n con YAML

No hace falta. Los textos ya pasan por Fluent ([ADR-0040](../adr/0040-textos-de-la-interfaz-con-fluent.md)), que sustituyó
a los `.yml` de `rust-i18n` porque no tenían plurales. Para otro idioma faltan: su carpeta, la variante en `Language`, un
selector y mover los `t!` que hoy se llaman en constructores (el marcador del campo del chat).

## Revisión de la interfaz

Hecha leyendo el código, sin abrir la ventana. Queda como P80.

1. El chat sin mensajes se ve vacío; solo dice «0 mensajes».
2. En Conexiones, un inicio de sesión o un arranque fallidos se pintan como texto normal o atenuado.
3. El título grande repite el último tramo de la miga de pan.
4. La barra lateral usa un icono genérico (`GalleryVerticalEnd`) en lugar del logo.
5. En Comandos, las reglas generales (ocho campos) se abren encima de la lista y la empujan.
6. El interruptor de cada comando no tiene etiqueta accesible.
7. El nombre de la plataforma está definido en `chat.rs`, `commands.rs` y `connections.rs`.
8. El README de `syon-ui` aún no cuenta la pantalla de comandos.

Por mirar en pantalla: si el diálogo de comando cabe en la altura mínima (600 px), y el contraste del color de autor que
manda la plataforma en tema claro y oscuro.

## Verificación

- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`: correctos.
- El `build.rs` de `syon-ui`, compilado suelto con `rustc`: incrusta los 7 `.ftl` desde la ruta nueva.
- `syon.rc` con `windres` de MinGW: compila con el icono en la ruta nueva.
- No ejecutado, lo ejecuta el autor: compilar, `clippy` y probar `syon-ui` y `syon`, `cargo xtask verify`, `deny` y
  `machete` (las dependencias no cambian).

## Riesgos conocidos

El icono no se ha probado en una compilación real de Windows, con MSVC ni con UCRT64.

## Firma

Firmado: Claude-B · 2026-12-08 · base 3828138 · parches 0001 a 0003 · concluido
