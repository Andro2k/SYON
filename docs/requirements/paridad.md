# Paridad con MiniKick

Borrador construido a partir del estado conocido de MiniKick; debe validarse
contra su código antes de cerrar F0. Estados: `Pendiente` · `En curso` · `Hecho`.

| Capacidad | En MiniKick | Fase SYON | Estado |
|-----------|-------------|-----------|--------|
| Kick: chat y eventos por WebSocket, OAuth, API pública | Sí | F2 | Hecho (cerrada por el autor el 2026-11-29; eventos, OAuth y feed migrados a `syon-platform-kick` y conectados al engine y al binario `syon`; contrastados en vivo el 2026-11-28: sesión, conexión, chat, envío y canjes; el seguidor de Kick (P23) y el inicio de sesión desde cero, vistos en vivo el 2026-11-29; faltan los demás eventos) |
| Twitch: chat y eventos | Sí | F2 | Hecho (cerrada por el autor el 2026-11-29; OAuth, cliente de Helix, traducción de eventos y conector de EventSub en `syon-platform-twitch`, conectados al engine y al binario `syon`; contrastados en vivo el 2026-11-28: sesión, conexión, chat, envío y canjes; inicio de sesión desde cero en vivo el 2026-11-29; faltan los demás eventos) |
| Chat unificado con 1, 2 o todas las plataformas | Sí | F3 | En curso (envío implementado en puerto, adaptadores, engine y consola; contrastado en vivo el 2026-11-28; falta el filtro de la interfaz en F9) |
| Comandos, roles (incluidos moderador), filtros de usuario/texto y antispam | Sí | F3 | Hecho (diseño 005 implementado y contrastado en vivo el 2026-11-28 en Kick y Twitch; los roles por insignia no se han visto en vivo) |
| TTS con varios motores (edge-tts, Piper y uno local) | Sí | F4 | Implementado (el autor decidió el 2026-11-27 empezar solo con Kokoro local, [ADR-0021](../adr/0021-motores-de-tts-como-procesos-externos.md) y diseño 006 aceptados el 2026-11-28; hechos los puertos, los ajustes `[tts]`, el adaptador de Kokoro, el reproductor `rodio` ([ADR-0022](../adr/0022-reproduccion-de-audio-con-rodio.md)), el trabajador del engine con su cola y la lectura del chat, `syon tts <texto>` y el arranque desde `run`; falta solo el contraste real de voz y español; edge-tts y Piper quedan diferidos) |
| Recompensas, con miniaturas | Sí | F5 | Pendiente ([diseño 008](../designs/008-recompensas.md) aceptado el 2026-11-30; SQLite por [ADR-0023](../adr/0023-almacen-sqlite-para-recompensas.md) y `rusqlite` por [ADR-0024](../adr/0024-biblioteca-sqlite-para-recompensas.md); las asociaciones, el servicio del engine y `syon rewards` están hechos ([WT-0.5.0_11](../walkthroughs/WT-0.5.0_11.md)); faltan el overlay (F6), la línea de canje en la consola (P39), el contraste en vivo (P40) y las miniaturas (F9, P38); la gestión remota de recompensas queda fuera de F5) |
| Overlays de recompensas, música y chat; sin alertas de seguidores, suscripciones, regalos ni raids, por decisión del autor del 2026-11-30 | Sí | F6 | Pendiente ([diseño 009](../designs/009-servidor-de-overlays.md) aceptado el 2026-11-30; la música la alimenta F7) |
| Once widgets de MiniKick: shoutout, combo de emotes, encuestas, contador de muertes, marcador, mensaje fijado, top de chatters, reloj, temporizador, cronómetro y explosión de emotes; todos ocultables | Sí | F6 | Pendiente (alcance confirmado; diseño 009 aceptado; persistencia depende de P33/P28; encuesta y mensaje fijado llegan de Kick) |
| Música: `!sr` con enlaces de YouTube, cola, historial, playlists, vista previa y caché local | Sí | F7 | Pendiente ([diseño 011](../designs/011-musica-y-playlists.md) propuesto el 2026-12-02 y revisado el 2026-12-03; la vista previa es de la interfaz, F9; la caché local de audio no se hace, por decisión del autor: el audio va solo en memoria) |
| PO token para YouTube | Sí | F7 | Pendiente (diseño 011, D5: sin PO token; se usan los clientes que YouTube sirve sin él, como Sonora, y depende del contraste en vivo) |
| Webhooks salientes | En diseño (v1.6.9) | F8 | Pendiente |
| Ajustes persistentes en TOML con interfaz de proveedor | Sí | F1 | Hecho (`SettingsStore` en `syon-app`, `syon-storage-toml` y `Engine::start`; incluye `[logging]`, `[kick]`, `[twitch]` y `[chat]`) |
| Interfaz de escritorio (temas, iconos, i18n) | Sí | F9 | Pendiente |
| Instalador y actualizador | Sí | F10 | Pendiente |
| Registro de diagnóstico en archivo | Sí | F1 | Hecho (`syon.log` de 16 MB con rotación, marca por arranque, redacción de secretos y registro de pánicos, [ADR-0006](../adr/0006-registro-de-diagnostico.md)) |
