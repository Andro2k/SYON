# WT-0.6.0_12

## Contexto

Al probar `read_own_messages` el autor vio dos cosas en la TUI de `syon run`: la voz leía los emotes (el nombre
de un emote de Twitch o la marca `[emote:id:nombre]` de Kick) y, al terminar cada frase, `rodio` escribía
`Dropping DeviceSink, audio playing through this sink will stop…` en la salida de errores, que se colaba sobre
la línea de entrada de la TUI.

## Cambios

- `syon-engine/tts.rs`: antes de limpiar el texto se quitan los emotes que trae el mensaje (`ChatMessage::emotes`,
  desplazamientos en bytes del texto original), cada uno sustituido por un espacio. Un desplazamiento inválido (fuera
  del texto, partiendo un carácter o solapado) se ignora en lugar de fallar. Un mensaje de solo emotes no se lee,
  como el de solo emojis. Una palabra que coincide con un emote pero no viene marcada como emote sí se lee.
- `syon-tts-rodio` y `syon-music-rodio`: `log_on_drop(false)` en el dispositivo de audio; se suelta a propósito al
  terminar de sonar la frase o la pista, y el aviso solo ensuciaba la consola.

## Verificación

Sobre un clon limpio de `origin/master` (`a250786`) con los tres parches aplicados con `git am` (sin `-3`) y un
`target` propio, en Linux (Ubuntu 24.04, Rust 1.91.1):

- `cargo fmt --all --check` y `cargo clippy --workspace --all-targets --locked -- -D warnings`: pasaron.
- `cargo test --workspace --locked`: **890 pruebas, 0 fallos** (2 nuevas, de la voz: los emotes de Twitch y las marcas
  de Kick no se leen y los desplazamientos inválidos se ignoran).
- `cargo xtask docs-check`, `cargo xtask arch-check` (15 crates), `cargo deny check`, `cargo machete` y
  `git diff --check`: en verde.

El silencio del aviso de `rodio` no tiene prueba automática: escribe en la salida de errores del proceso al soltar el
dispositivo, que solo se ve con audio real. No se pudo comprobar en Windows ni en vivo.

## Riesgos conocidos

- Los emotes que una plataforma no marque en `ChatMessage::emotes` (por ejemplo, de terceros como 7TV o BTTV en
  Twitch, que Twitch no incluye en sus metadatos) se siguen leyendo como una palabra. No se resuelve aquí.
- Sin contraste en vivo.

## Firma

Firmado: Claude-B · 2026-12-05 · base a250786 · concluido
