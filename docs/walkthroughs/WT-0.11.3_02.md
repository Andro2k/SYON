# WT-0.11.3_02 · Tema glass del overlay de chat

## Contexto

El autor pidió mejorar el overlay de chat con un efecto glass. En OBS, `backdrop-filter` solo ve lo que hay en la
propia página, así que el efecto se simula con un tinte translúcido, un brillo superior y un borde claro. Es el primer
paso; quedan los emojis de YouTube, las insignias por plataforma y 7TV.

## Cambios por capa

- `syon-overlay-http`: `common.js` admite `?theme=glass` y `chat.css` lo dibuja. Es el tema del chat cuando la dirección
  no trae `theme=`; los demás temas, los widgets y la música no cambian.
- La prueba de direcciones fijas fallaba desde `05df8cd`; ahora admite las dos insignias globales de Twitch.

## Parches

1. `docs(estado): reservar el tema glass del overlay de chat`
2. `fix(overlay): admitir en la prueba las insignias globales de Twitch`
3. `feat(overlay): añadir el tema glass al chat`
4. `docs(walkthrough): cerrar el tema glass del chat`
5. `feat(overlay): usar el tema glass por defecto en el chat`

## Archivos

`crates/syon-overlay-http/src/pages.rs`, `pages/chat.css`, `pages/chat.js`, `pages/common.js`, `docs/estado.md`, `docs/frentes-hechos.md` y este walkthrough.

## Verificación

- `cargo test -p syon-overlay-http --locked`: 61 aprobadas.
- `cargo clippy -p syon-overlay-http --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `cargo xtask docs-check` y `cargo xtask arch-check`: sin fallos.
- Captura de la página de demostración en Chromium, con las imágenes bloqueadas.
- `cargo xtask verify`: no ejecutado, lo ejecuta el autor. Sin probar en OBS.

## Riesgos conocidos

Quien tenga el chat sin `theme=` pasará a verlo en glass. El selector de la aplicación no ofrece el tema. En los widgets, `?theme=glass` se ve como el
tema oscuro.

Línea propuesta para las notas de la 0.11.3: «El overlay de chat usa ahora el tema glass; con `?theme=dark` vuelve el anterior».

## Firma

Firmado: Claude-C · 2026-12-31 · base 334f3d9 · parches 0001 a 0005 · concluido
