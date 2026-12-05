# WT-0.6.0_11

## Contexto

El autor notó que la voz no lee lo que escribe la cuenta con la que SYON inició sesión, en ninguna de las dos
plataformas. No era un fallo: `chat_speech` descartaba todo mensaje con `is_self != Some(false)` (lo propio y lo de
origen desconocido) y no había ningún ajuste para cambiarlo. La regla existía porque SYON responde en el chat desde
esa misma cuenta (comandos, shoutouts, mensajes de la consola) y esas respuestas vuelven por el bus como mensajes
propios: leerlas en voz alta sería leerse a sí mismo.

## Cambios

- `syon-app`, `syon-storage-toml`: ajuste `[tts] read_own_messages` (por defecto `false`, como hasta ahora).
- `syon-engine/chat.rs`: `SenderRegistry` recuerda cada mensaje que SYON envía por cualquier camino
  (`ChatHandle::send_async`): lo anota antes de enviarlo, guarda el identificador de la plataforma al terminar y lo
  olvida si el envío falló o pasan 30 s. `consume_own_echo` reconoce su eco por el identificador y, mientras este
  está pendiente, por el texto, sin tragarse la copia que escriba un espectador.
- `syon-engine/tts.rs`: con `read_own_messages`, un mensaje de la cuenta autenticada (`Some(true)`) se lee, salvo que sea
  el eco de algo que SYON envió (`speech_for`). Un mensaje de origen desconocido (`None`) sigue sin leerse, y el resto
  de filtros (rol, plataformas, usuarios ignorados, frases bloqueadas y prefijo de comandos) valen también para lo propio.

## Cómo activarlo

En `settings.toml`, sección `[tts]`: `read_own_messages = true`, y reiniciar `syon run`.

## Archivos afectados

`crates/syon-app/src/settings.rs`, `crates/syon-storage-toml/src/{format,store}.rs`,
`crates/syon-engine/src/{chat,tts,engine}.rs`, `docs/designs/006-tts.md`, `docs/estado.md` y este walkthrough.

## Verificación

Sobre un clon limpio de `origin/master` (`f75f432`) con los dos parches aplicados con `git am` (sin `-3`) y un
`target` propio, en Linux (Ubuntu 24.04, Rust 1.91.1):

- `cargo fmt --all --check`: pasó.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: pasó.
- `cargo test --workspace --locked`: **888 pruebas, 0 fallos**. Las nuevas son 10: 6 del registro de ecos (por
  identificador, por texto antes de terminar el envío, sin tragarse lo de otra persona ni lo de otra plataforma, envío
  fallido y caducidad, tope de ecos y lo que deja `ChatHandle`) y 4 de la voz (lo propio con y sin el ajuste, el eco de
  SYON, el registro intacto sin el ajuste y el consumidor de punta a punta).
- `cargo xtask docs-check` y `cargo xtask arch-check`: pasaron (15 crates).
- `cargo deny check` (0.22.2) y `cargo machete`: en verde. `git diff --check`: limpio.

No se pudo ejecutar el contraste en vivo con Kick y Twitch (P57), ni nada en Windows.

## Riesgos conocidos

- **Lo que se escribe en la consola con `@kick`/`@twitch` tampoco se lee**: sale por SYON y vuelve como eco. Se
  consideró correcto porque quien lo escribe ya sabe lo que dijo.
- **Un eco que la plataforma altere** (por ejemplo, recortando espacios internos) y llegue antes de que termine el envío
  no coincide por texto y se leería; con el identificador ya conocido siempre coincide. Es el fallo más suave posible:
  se lee una frase de más.
- **Lo escrito en el chat por la propia cuenta desde otra aplicación** (el móvil, el sitio web) sí se lee: es justo lo que
  se pide.
- Sin contraste en vivo (P57).

## Firma

Firmado: Claude-B · 2026-12-05 · base f75f432 · concluido, a falta del contraste en vivo (P57)
