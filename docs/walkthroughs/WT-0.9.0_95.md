# WT-0.9.0_95 · TTS sin comando y Ajustes sin «Servicios»

Agente: Claude-C

## Contexto
Con «Usar comando !tts» apagado, la voz no leía nada: el consumidor exigía además `[tts] read_chat`,
apagado por defecto y sin control en la interfaz.

## Cambios por capa
- `syon-engine`: `[tts] enabled` decide si se lee el chat y `use_command` qué se lee. La voz de prueba
  también se suscribe, para que activarla después no la deje sin lector.
- `syon-app`: `read_chat` queda sin efecto; se conserva por los `settings.toml` existentes.
- `syon-ui` y `assets/i18n`: Ajustes > General ya no tiene el grupo «Servicios»; Música y Voz se activan
  en sus pantallas.

Sin cambios: sin comando no se leen los mensajes propios (`read_own_messages`) ni los que empiezan por `!`.

## Verificación
Solo `cargo fmt --check`. Sin compilar ni probar: queda a cargo del autor.
