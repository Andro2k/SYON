# WT-0.9.0_20: partición del mensaje y URL de los emotes en `syon-app`

## Contexto

El autor pidió dibujar los emotes nativos de Kick y Twitch en el chat de `syon-ui` (P82). Esta es la primera parte, la lógica pura: partir
el mensaje por los desplazamientos de sus emotes y armar la URL de cada imagen. La descarga a disco y el dibujo en el chat quedan para
los parches siguientes; las insignias no entran en el encargo.

## Cambios por capa

- **`syon-app`**: módulo nuevo `chat_content` con `ChatSegment` (`Text` y `Emote`), `split_message` y `emote_image_url`.
  - `split_message` usa los desplazamientos en bytes UTF-8 de `ChatEmote`. Un rango inválido (fuera del texto, vacío, en mitad de un
    carácter o solapado con el anterior) se ignora y su trozo queda como texto, así que un desplazamiento malo no pierde ni corta el mensaje.
    Sirve igual para Kick, donde el rango cubre la marca `[emote:id:nombre]` entera, y para Twitch, donde cubre solo el nombre.
  - `emote_image_url` es la función que era privada del overlay (`emote_url`), con la misma validación del identificador.
- **`syon-overlay-http`**: `json.rs` llama a `syon_app::emote_image_url` y borra su copia. El JSON no cambia.
- No se toca `syon-domain` ni `syon-ui`.

## Verificación

- `cargo test -p syon-app -p syon-domain` (145 y 14 pruebas, 11 de ellas nuevas) y `cargo test -p syon-overlay-http` (52 pruebas, entre ellas la que fija
  la URL de Twitch en el JSON del chat).
- `cargo clippy -D warnings --all-targets` sobre `syon-app` y `syon-overlay-http`, `cargo fmt --all --check`, `cargo xtask arch-check`
  (17 crates) y `cargo xtask docs-check`.
- No ejecutado: `cargo deny`, `machete`, el resto del workspace (por ejemplo `syon-engine`, cuya prueba `engine_overlay_enabled` también mira una URL de Twitch)
  y `syon-ui`. Esto no añade dependencias ni aristas entre crates: `syon-overlay-http` ya dependía de `syon-app`.
