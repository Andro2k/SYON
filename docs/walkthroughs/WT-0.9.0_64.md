# WT-0.9.0_64 — Chat: panel de moderación, antispam, overlay y filas reorganizadas

## Contexto

El autor pidió usuarios silenciados, palabras prohibidas, antispam y el overlay de chat, y ordenar
los mensajes con su avatar y sus insignias. El engine ya filtraba; la interfaz de las reglas se había
quitado al rediseñar Comandos. Base: `9d65913`.

## Cambios

- `views/chat_panel.rs` (nuevo): panel lateral con Moderación, Antispam, Overlay y Vista. Sustituye
  al panel emergente de filtros. Las reglas se guardan con `EngineBridge::save_chat_rules`.
- `views/chat.rs`: filas alineadas a la izquierda, avatar arriba del grupo, insignias, nombre y hora;
  botón para silenciar al pasar el ratón.
- `assets.rs` y `chat.ftl`: iconos y textos.

## Límites

- Silenciar y prohibir palabras no oculta mensajes ni sanciona en Kick o Twitch.
- El TTS tiene su propia lista de ignorados.
- Las frases obligatorias siguen solo en `settings.toml`; se conservan al guardar.

## Verificación

Solo `cargo fmt --all --check`. Sin compilar ni probar: a cargo del autor.
