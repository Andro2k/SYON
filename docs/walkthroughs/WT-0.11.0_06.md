# WT-0.11.0_06: controles de la pantalla de Voz

## Contexto

Las opciones de lectura se repetían igual con los tres motores y separaban la voz elegida de la lista de voces. Base: `a556199` de `ui/design-system`. Agente: Claude-B.

## Cambios por capa

- `syon-ui` (`views/voice.rs`): pestañas **Voz** y **Lectura del chat**. La voz elegida, la prueba, la velocidad, el volumen y los pasos comparten tarjeta. Los errores quedan sobre las pestañas.
- `syon-ui` (`views/voice_options.rs`): dos tarjetas, «Qué mensajes se leen» y «Límites», lado a lado si caben. El volumen pasa a `voice.rs`.
- `syon-ui` (`views/controls.rs`): el valor marcado usa el color principal. Afecta también a los límites de Música.
- `assets/i18n/{es,en}/voice.ftl`: textos de las pestañas y de la tarjeta de límites.

## Parches

1. `docs(estado)`: abrir el frente.
2. `refactor(ui)`: separar en pestañas la voz y la lectura del chat.
3. `docs(walkthroughs)`: cerrar este walkthrough.

## Archivos afectados

Los de arriba, `docs/estado.md`, `docs/frentes-hechos.md` y este archivo.

## Verificación

- `rustfmt --check` (rustfmt de Rust 1.97, no el 1.100.1 del repositorio).
- No ejecutados: `cargo clippy`, `cargo test`, `cargo xtask docs-check` y `arch-check`, `deny` y `machete`.

## Riesgos conocidos

`syon-ui` no se compiló ni se vio en pantalla.

## Firma

Firmado: Claude-B · 2026-12-23 · base a556199 · parches 0001 a 0003 · parcial: falta compilar y probar `syon-ui` (lo hace el autor)
