# WT-0.5.0_02: probar SYON desde la consola

## Contexto

El README principal no daba un recorrido para que una persona desarrolladora compilara y probara el
binario de consola. Se documentó el flujo existente de Kick y Twitch sin describir como disponible el
comando TTS, que sigue pendiente.

## Cambios

- `README.md`: requisitos de Rust y de ALSA en Linux, compilación y ayuda del binario, variables de
  entorno para credenciales de desarrollo, rutas de `settings.toml`, ejemplos mínimos de Kick y Twitch,
  login OAuth, recepción de eventos y envío de mensajes desde la entrada estándar.
- `docs/estado.md`: reserva y cierre de este frente.

## Parches

- `0001-docs(walkthrough): reservar instrucciones de desarrollo`.
- `0002-docs(readme): explicar cómo probar desde la consola`.

## Archivos afectados

- `README.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_02.md`

## Verificación

- `cargo run -p syon -- --help`: correcto; compiló el binario y mostró los comandos actuales.
- `cargo xtask docs-check`: correcto (`docs-check: sin problemas`).
- No se ejecutó la suite de pruebas ni se inició sesión con Kick o Twitch.

## Riesgos conocidos

- El flujo OAuth en vivo depende de credenciales válidas y de la configuración de aplicaciones en cada
  plataforma; no se comprobó en este cambio.
- En Linux, compilar requiere `pkg-config` y `libasound2-dev` por la salida de audio, aunque la prueba
  documentada se limite a la consola.

## Firma

Firmado: Codex-sin-etiqueta · 2026-11-30 · base 17cadd2 · parches 0001 a 0002 · concluido
