# Estado del proyecto

Última actualización: 2026-12-02. Se actualiza en el mismo parche que completa un paso del
plan (regla 7 de [AGENTS.md](../AGENTS.md)), para que cualquier persona o IA pueda retomar
el trabajo sin depender de una conversación.

## Dónde estamos

- **F0 y F1 cerradas** ([WT-0.1.0_02](walkthroughs/WT-0.1.0_02.md) y
  [WT-0.2.0_01](walkthroughs/WT-0.2.0_01.md)): `syon-domain`, `syon-app`, el bus de eventos, las rutas, el
  registro en `syon-engine`, `syon-storage-toml` y `cargo xtask arch-check`. El
  [diseño 001](designs/001-nucleo-dominio-eventos.md) está implementado y la CI pasa en verde en Linux y en
  Windows. `Engine::start` lee los ajustes y aparta un archivo inválido como `settings.toml.invalid`
  ([ADR-0010](adr/0010-arranque-del-engine.md)). Todo cuelga de `~/.SYON/{config,data,cache}` en Linux y
  Windows ([ADR-0020](adr/0020-carpeta-personal-punto-syon.md), que reemplaza al ADR-0009); no hay migración
  automática desde `%APPDATA%\SYON`, `~/.config/syon` ni `~/.local/share/syon`.
- **F2 (plataformas) cerrada** con los diseños [002](designs/002-plataformas-kick-twitch.md) y
  [003](designs/003-arranque-de-plataformas-y-binario.md)
  ([WT-0.3.0_01](walkthroughs/WT-0.3.0_01.md)): el runtime asíncrono
  ([ADR-0011](adr/0011-runtime-asincrono-del-engine.md)), `syon-storage-credentials`
  ([ADR-0012](adr/0012-almacen-de-credenciales.md)), `syon-platform-kick`
  ([ADR-0013](adr/0013-json-tolerante-en-adaptadores.md), [ADR-0014](adr/0014-oauth-de-kick.md) y
  [ADR-0015](adr/0015-conexion-al-feed-de-kick.md)), `syon-platform-twitch`
  ([ADR-0016](adr/0016-oauth-y-api-de-twitch.md) y [ADR-0017](adr/0017-conexion-a-eventsub-de-twitch.md)) y
  el binario `syon` con `run` y `login`, con las credenciales de la aplicación incrustadas
  ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)). Contrastada en vivo el 2026-11-28:
  sesión, conexión, chat, envío y canjes de recompensas, con Twitch en 8 de 8 suscripciones y coste 0. El autor la
  dio por cerrada el 2026-11-29: los seguidores de Twitch y de Kick (el total) y el inicio de sesión desde cero en las dos
  plataformas ya se vieron en vivo; las suscripciones, regalos y raids siguen sin verse y quedan como verificación en P7.
- **F3 (chat, comandos y antispam) implementada y contrastada en vivo** el 2026-11-28 en Kick y Twitch: chat
  unificado y envío ([diseño 004](designs/004-chat-unificado-y-envio.md)), comandos, filtros y antispam
  ([diseño 005](designs/005-comandos-filtros-antispam.md), [WT-0.4.0_01](walkthroughs/WT-0.4.0_01.md) y
  [WT-0.4.1_01](walkthroughs/WT-0.4.1_01.md)) e identidad propia de Kick con el id de la cuenta de la sesión
  ([diseño 007](designs/007-identidad-propia-de-kick.md), [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md)). Las
  correcciones que dejaron las revisiones están en [WT-0.4.2_01](walkthroughs/WT-0.4.2_01.md),
  [WT-0.4.2_02](walkthroughs/WT-0.4.2_02.md), [WT-0.4.2_05](walkthroughs/WT-0.4.2_05.md) y
  [WT-0.4.2_08](walkthroughs/WT-0.4.2_08.md).
- **Revisión cruzada (P2) hecha** en dos partes ([WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) y
  [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md)); lo que dejó abierto está en los pendientes P13 a P20.
- **F4 (TTS) implementada:** solo Kokoro local ([ADR-0021](adr/0021-motores-de-tts-como-procesos-externos.md)),
  reproducción con `rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)) y
  [diseño 006](designs/006-tts.md) aceptados e implementados. Están hechos los puertos, los ajustes `[tts]`,
  `syon-tts-kokoro` y `syon-tts-rodio`, y el engine ya tiene la cola, el trabajador y la lectura del chat
  ([WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md)); `syon tts <texto>` espera el resultado de una frase y sale
  con código distinto de cero si falla, y `run` arranca la voz cuando está habilitada (P29,
  [WT-0.5.0_09](walkthroughs/WT-0.5.0_09.md)). Falta oír Kokoro en Windows y Linux y confirmar el español.
- **F5 (recompensas) implementada salvo las miniaturas:** [diseño 008](designs/008-recompensas.md) aceptado
  por el autor el 2026-11-30, con SQLite como almacén ([ADR-0023](adr/0023-almacen-sqlite-para-recompensas.md))
  y `rusqlite` como biblioteca ([ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md), P33). Están hechos el
  modelo y los puertos, `syon-storage-sqlite` con `rewards.sqlite3`, el `RewardService` del engine, que
  `Engine::start` arranca con un `LogOverlay` hasta que exista el overlay de F6, y `syon rewards
  list|add|remove` (P28, [WT-0.5.0_07](walkthroughs/WT-0.5.0_07.md) y [WT-0.5.0_11](walkthroughs/WT-0.5.0_11.md)).
  `syon run` dice por la consola si cada canje tenía asociación (P39, [WT-0.6.0_08](walkthroughs/WT-0.6.0_08.md)). Faltan el contraste en vivo (P40) y las
  miniaturas, de F9 (P38). El diseño inicial se propuso el 2026-11-29 ([WT-0.4.2_23](walkthroughs/WT-0.4.2_23.md)).
  Kick avisa al arrancar sin las credenciales de la aplicación (P25, [WT-0.4.2_22](walkthroughs/WT-0.4.2_22.md)).
- **F6 (overlays): [diseño 009](designs/009-servidor-de-overlays.md) aceptado** por el autor el 2026-11-30
  ([WT-0.6.0_01](walkthroughs/WT-0.6.0_01.md), actualización en [WT-0.6.0_02](walkthroughs/WT-0.6.0_02.md)):
  once widgets, Axum y estado duradero en SQLite compartido con F5. La implementación está en P37; la persistencia
  depende también de P33/P28.
- **F7 (música): [diseño 011](designs/011-musica-y-playlists.md) propuesto** el 2026-12-02, a la espera de que el
  autor decida D1 a D9 (P45): yt-dlp como proceso externo, decodificación y reproducción, ducking con la voz, PO token,
  permisos de los comandos y límites. El plan de parches es de P46; el TTS se cambia, así que P41 y P42 dejan de ser lo
  prioritario.

## Frentes de trabajo

Quien empieza un frente lo anota aquí **en su primer parche** y solo edita su propia fila; así varias
personas o IAs pueden trabajar a la vez sin pisarse. Al terminar, la fila pasa a «Hecho» con su walkthrough, sin anotar si el autor ya
aplicó los parches: eso consta en el historial de git y la fila se queda desfasada. La columna «Responsable» lleva la etiqueta de la IA (`Claude-D`, regla 8 de [AGENTS.md](../AGENTS.md)) o el
nombre de la persona que tomó el frente, así que esta tabla también es el registro de quién hizo qué. Las filas
anteriores al 2026-11-29 llevan solo el nombre de la IA (Claude, Gemini o Codex): no se pueden atribuir a una
instancia y no se reescriben. Un frente que se deja a medias pasa a «Pausado (etiqueta)» con lo hecho y lo que falta.

| Frente | Estado | Crates y archivos que toca | Responsable |
|--------|--------|----------------------------|-------------|
| Sincronización del estado de diseños y fases | Hecho ([WT-0.5.0_04](walkthroughs/WT-0.5.0_04.md)) | `AGENTS.md`, `docs/designs/README.md`, `docs/designs/002-plataformas-kick-twitch.md`, `docs/designs/003-arranque-de-plataformas-y-binario.md`, `docs/designs/004-chat-unificado-y-envio.md`, `docs/estado.md`, `docs/walkthroughs/WT-0.5.0_04.md` | Codex-V |
| Correcciones de referencias y estado documental | Hecho ([WT-0.5.0_05](walkthroughs/WT-0.5.0_05.md)) | `docs/00-vision.md`, `docs/designs/008-recompensas.md`, `docs/requirements/paridad.md`, `docs/estado.md`, `docs/walkthroughs/WT-0.5.0_05.md` | Codex-V |
| Aceptar diseño 008 y registrar SQLite para recompensas | Hecho ([WT-0.5.0_06](walkthroughs/WT-0.5.0_06.md)) | `docs/designs/008-recompensas.md`, `docs/designs/README.md`, `docs/adr/0023-almacen-sqlite-para-recompensas.md`, `docs/adr/README.md`, `docs/requirements/paridad.md`, `docs/estado.md`, `docs/walkthroughs/WT-0.5.0_06.md` | Codex-V |
| Instrucciones de desarrollo desde consola | Hecho ([WT-0.5.0_02](walkthroughs/WT-0.5.0_02.md); firma actualizada en [WT-0.5.0_03](walkthroughs/WT-0.5.0_03.md)) | `README.md`, `docs/estado.md`, `docs/walkthroughs/WT-0.5.0_02.md`, `docs/walkthroughs/WT-0.5.0_03.md` | Codex-V |
| Chat unificado y envío ([diseño 004](designs/004-chat-unificado-y-envio.md)) | Hecho: 5 parches de código y envío a Kick y Twitch confirmado en vivo el 2026-11-28 | `syon-app`, `syon-platform-twitch`, `syon-platform-kick`, `syon-engine`, `syon` | Gemini |
| Comandos, filtros y antispam (F3, parte 2) | Implementado en 5 parches de código; límites corregidos para aplicarse por destino. Confirmado en vivo el 2026-11-28: `!p` responde en Kick y en Twitch una vez por mensaje; sin ver en vivo los roles por insignia | `syon-domain`, `syon-app`, `syon-platform-kick`, `syon-platform-twitch`, `syon-storage-toml`, `syon-engine` | Codex |
| Contraste en vivo de Kick y Twitch (F2) | En parte, el 2026-11-28: sesión renovada en ambas, conexión de las dos (Twitch 8 de 8 suscripciones, coste 0, total de la aplicación 0 de 10), chat y envío en ambas. Después, también el 2026-11-28, se vieron canjes de recompensas en ambas. El 2026-11-29 se vio el seguidor de Twitch y, con el `channel_id` correcto, el feed del canal de Kick entrega eventos (`GoalProgressUpdateEvent`), pero el seguidor de Kick llega como el progreso de una meta de seguidores y SYON lo traduce al total (`kick seguidores: 238`, visto en vivo el 2026-11-29, P23). Ese día también se hizo el inicio de sesión desde cero con navegador en Kick (callback `8080`) y en Twitch (`8081`), con la sesión guardada en las dos, y la consola mostró como «evento desconocido» `ChatroomClearEvent`, `PollUpdateEvent` y `PollDeleteEvent` de Kick (P24). Falta ver suscripciones, regalos y raids | Nada de código; con la aplicación real | Autor |
| Job de Windows de la CI con `syon` y los crates de plataformas | Hecho: el autor confirmó el 2026-11-28 que la CI de Windows (`windows-latest`, con el workspace entero) pasa en verde | Nada | Autor |
| TTS (F4) | Solo Kokoro por decisión del autor (2026-11-27). ADR-0021 y [diseño 006](designs/006-tts.md) aceptados el 2026-11-28, que reutiliza los `blocked_phrases` del 005; en curso el plan de la sección 10: hechos el parche 1 (aceptación), el 2 (puertos `TtsEngine` y `AudioPlayer` y modelo de `[tts]` en `syon-app`), el 3 (`[tts]` en `syon-storage-toml`) y el 4 (`syon-tts-kokoro`, con un programa falso) y el 5 (`syon-tts-rodio` con `rodio =0.23.0`, [ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md); la CI de Ubuntu instala `libasound2-dev`); el 6 (cola, trabajador y `TtsHandle` en `syon-engine`, lectura del chat y su arranque en `Engine::start`, [WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md)); siguen el 7 (`syon tts`) y el 8 (cierre), en P29 | `syon-app`, `syon-storage-toml`, nuevos `syon-tts-kokoro` y el crate de reproducción, `syon-engine`, `syon`, `Cargo.toml`/`Cargo.lock`, `docs/deps.md`, `docs/requirements/paridad.md` y mi fila de este archivo | Claude-B (retoma de Claude) |
| Migración automática de TTS a Sherpa-ONNX integrado: sincronizar la documentación de P41 | Hecho ([WT-0.6.0_09](walkthroughs/WT-0.6.0_09.md)): fila de `sherpa-onnx` en `docs/deps.md`, lista de crates de `AGENTS.md` y READMEs de `syon-tts-kokoro` y `syon-tts-rodio` al día. El resto de P41 sigue pausado | `docs/deps.md`, `AGENTS.md`, `crates/syon-tts-kokoro/README.md`, `crates/syon-tts-rodio/README.md`, `docs/estado.md` (solo mis filas y P41) y `docs/walkthroughs/WT-0.6.0_09.md` | Claude-D (retoma de <IA>-sin-etiqueta) |
| Revisión de F3 (correcciones tras revisar los frentes de chat, comandos y antispam; comandos de Kick del 2026-11-28) | Hecho: aplicado por el autor (`e07776f`–`bf1de87` y `2f31770`–`26a5569`) y confirmado en vivo el 2026-11-28 ([WT-0.4.2_01](walkthroughs/WT-0.4.2_01.md) y [WT-0.4.2_02](walkthroughs/WT-0.4.2_02.md)) | `syon-platform-kick/src/events.rs`, `syon-engine/src/commands.rs` y mi fila de este archivo | Claude |
| Traspaso entre IAs: tabla «Pendientes por tomar» y prompt de traspaso genérico | Hecho ([WT-0.4.2_03](walkthroughs/WT-0.4.2_03.md)); falta probarlo en otra IA | `docs/estado.md`, la regla 8 de `AGENTS.md` y `docs/walkthroughs/WT-0.4.2_03.md` | Claude |
| Identidad propia de Kick ([diseño 007](designs/007-identidad-propia-de-kick.md), pendiente P1) | Hecho ([WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md)): diseño 007 aceptado el 2026-11-28 y código en 4 parches, aplicado por el autor y confirmado en vivo el 2026-11-28 (P10) | `syon-platform-kick` (`api.rs`, `connector.rs`, `lib.rs` y `identity.rs` nuevo), `syon-engine/src/engine.rs`, `docs/designs/` (005 y 007), el README del crate de Kick y mi fila de este archivo | Claude |
| Corrección del adaptador de voz de Kokoro tras su revisión (opciones colables por el texto leído) | Hecho: aplicado por el autor (`5b70ba4`, `9c71d45` y `2d9e755`) ([WT-0.4.2_05](walkthroughs/WT-0.4.2_05.md)) | `syon-tts-kokoro/src/engine.rs` (solo `spoken_text` y sus pruebas), `docs/walkthroughs/WT-0.4.2_05.md` y mi fila de este archivo | Claude |
| Cierre de las pruebas en vivo del 2026-11-28 y aceptación del ADR-0022 | Hecho: aplicado por el autor ([WT-0.4.2_06](walkthroughs/WT-0.4.2_06.md)) | `docs/estado.md`, `docs/adr/` (0022 y su índice), `docs/designs/` (006 y 007), `docs/walkthroughs/WT-0.4.2_04.md` y `WT-0.4.2_06.md` | Claude |
| Redacción de secretos con comillas y separadores (P15) | Hecho: aplicado por el autor ([WT-0.4.2_08](walkthroughs/WT-0.4.2_08.md)) | `syon-engine/src/redact.rs`, `docs/walkthroughs/WT-0.4.2_08.md` y mi fila de este archivo | Claude |
| Revisión cruzada de los conectores de Kick y Twitch ([P2](#pendientes-por-tomar)): plazo al abrir el WebSocket de Kick y espera de reconexión que solo se reinicia tras una conexión estable | Hecho: aplicado por el autor ([WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md)) | `syon-app/src/backoff.rs`, `syon-platform-kick/src/connector.rs`, `syon-platform-twitch/src/connector.rs`, `docs/adr/` (0015 y 0017), los README de Kick y Twitch y mi fila de este archivo | Claude |
| Revisión cruzada de P2, segunda parte ([P2](#pendientes-por-tomar)): traducción de eventos de Kick y Twitch, F1 (`syon-domain`, bus y ajustes) y revisión de los parches de P1 y P15 | Hecho ([WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md)) y la suite completa del workspace | `syon-storage-toml/src/store.rs`, `syon-platform-kick/src/{events,connector}.rs` y su README, `syon-platform-twitch/src/events.rs`, `docs/adr/0015-*.md`, `docs/walkthroughs/WT-0.4.2_09.md` y mi fila de este archivo | Claude |
| Puesta al día de la documentación (estado, README, roadmap, paridad y ADR-0022) | Hecho ([WT-0.4.2_10](walkthroughs/WT-0.4.2_10.md)) | `docs/estado.md` (sin tocar las filas del TTS ni P4), `README.md`, `docs/roadmap.md`, `docs/requirements/paridad.md`, `docs/adr/` (0022 y su índice) y `docs/walkthroughs/WT-0.4.2_10.md` | Claude |
| Pendientes cortos P17 y P20 (parte): `slug` de Kick codificado en la URL del feed y reintentos de la identidad de Kick que cortan ante un 403 o un 401 tras renovar | Hecho ([WT-0.4.2_11](walkthroughs/WT-0.4.2_11.md)) | `syon-platform-kick/src/{connector,identity}.rs`, `docs/designs/007-*.md`, `docs/walkthroughs/WT-0.4.2_11.md` y mi fila de este archivo | Claude |
| Menores restantes de P20: `block_on` del engine dentro de un runtime, aviso del bus fuera del cerrojo e id de mensaje de Kick único | Hecho ([WT-0.4.2_12](walkthroughs/WT-0.4.2_12.md)) | `syon-engine/src/{engine,event_bus,subscriber}.rs` y sus pruebas, `syon-platform-kick/src/events.rs` y su README, `docs/walkthroughs/WT-0.4.2_12.md` y mi fila de este archivo | Claude |
| Seguidores de Kick y contraste en vivo del 2026-11-29 (P7, P8) | Hecho ([WT-0.4.2_13](walkthroughs/WT-0.4.2_13.md)) | `syon-platform-kick/src/events.rs` (solo el registro de la forma de los eventos desconocidos), `README.md`, `docs/estado.md` y `docs/walkthroughs/WT-0.4.2_13.md` | Claude |
| Seguidor de Kick (P23) y filas desfasadas del estado | Hecho ([WT-0.4.2_15](walkthroughs/WT-0.4.2_15.md)); confirmado en vivo el 2026-11-29 | `syon-platform-kick/src/events.rs` y `README.md`, `docs/designs/002-plataformas-kick-twitch.md` (sección 8), `docs/estado.md` (filas «falta que el autor aplique los parches» y la regla de la tabla de frentes) y `docs/walkthroughs/WT-0.4.2_15.md` | Claude |
| Confirmación en vivo del seguidor de Kick (P23, P7) y aviso de Kick sin credenciales (P25) | Hecho ([WT-0.4.2_15](walkthroughs/WT-0.4.2_15.md)) | `docs/estado.md`, `docs/designs/002-plataformas-kick-twitch.md` (sección 8) y `docs/walkthroughs/WT-0.4.2_15.md` | Claude |
| Pendientes cortos P13 y P14: reconexión de Kick si falla la suscripción al chat y plazo de las suscripciones de Twitch | Hecho ([WT-0.4.2_14](walkthroughs/WT-0.4.2_14.md)) | `syon-platform-kick/src/connector.rs`, `docs/adr/` (0015 y 0017), el README de Kick, `docs/estado.md` y `docs/walkthroughs/WT-0.4.2_14.md` | Claude |
| Comprobación de los ids de Kick de los ajustes (P22) | Hecho ([WT-0.4.2_16](walkthroughs/WT-0.4.2_16.md)) | `syon-platform-kick/src/connector.rs`, `docs/adr/0015-conexion-al-feed-de-kick.md`, el README de Kick, `syon-app/src/settings.rs` y `docs/walkthroughs/WT-0.4.2_16.md` | Claude |
| Puesta al día de estado, README y paridad tras P13, P14, P22 y P23 (revisión del 2026-11-29) | Hecho ([WT-0.4.2_17](walkthroughs/WT-0.4.2_17.md)) | `docs/estado.md` (fecha, P16, el texto desfasado de P23 y cómo instalar `cargo-deny` y `cargo-machete`), `README.md`, `docs/requirements/paridad.md` y `docs/walkthroughs/WT-0.4.2_17.md` | Claude |
| Decoración de los README: logos en el principal y diagramas Mermaid de las conexiones en los de los crates, el prototipo y los índices de ADR y diseños | Hecho ([WT-0.4.2_18](walkthroughs/WT-0.4.2_18.md)) | `README.md`, los README de `crates/*`, `prototypes/kick-console/README.md`, `docs/adr/README.md`, `docs/designs/README.md`, `docs/estado.md` (solo mi fila) y `docs/walkthroughs/WT-0.4.2_18.md` | Claude-C |
| Registro de lo contrastado en vivo el 2026-11-29: inicio de sesión desde cero, ADR-0019 aceptado y P19 confirmado (P7, P9, P19) | Hecho ([WT-0.4.2_19](walkthroughs/WT-0.4.2_19.md)) | `docs/estado.md`, `docs/requirements/paridad.md`, `docs/adr/` (0019 y su índice) y `docs/walkthroughs/WT-0.4.2_19.md` | Claude |
| Pulido del adaptador de Kokoro (P12): disco sin bloquear el runtime, `stderr` acotado, WAV parcial borrado y `CREATE_NO_WINDOW` | Hecho ([WT-0.4.2_20](walkthroughs/WT-0.4.2_20.md)) | `crates/syon-tts-kokoro/` (`src/engine.rs`, `Cargo.toml` y `README.md`), `docs/deps.md`, `docs/designs/006-tts.md` (solo el parche 6 del plan), `docs/estado.md` (mi fila y la de P12) y `docs/walkthroughs/WT-0.4.2_20.md` | Claude-C |
| Identidad y relevos entre IAs: etiqueta por instancia, estados con etiqueta, reserva del walkthrough y firma al concluir | Hecho ([WT-0.4.2_21](walkthroughs/WT-0.4.2_21.md)) | `AGENTS.md` (reglas 3, 6 y 8 a 11), `docs/estado.md` (mi fila, la introducción de las dos tablas, P12, P26 y el prompt de traspaso), `docs/designs/006-tts.md` (solo la nota de P26) y `docs/walkthroughs/WT-0.4.2_21.md` | Claude-C |
| Aviso de Kick sin credenciales de la aplicación (P25) y diseño de F5, recompensas (P5) | Hecho ([WT-0.4.2_22](walkthroughs/WT-0.4.2_22.md) y [WT-0.4.2_23](walkthroughs/WT-0.4.2_23.md)): P25 con código y el diseño 008 propuesto, que el autor aceptó el 2026-11-30 (P27) | `syon-engine/src/{platforms,engine,lib}.rs` y sus pruebas (`tests/engine_platforms.rs` y `engine_chat.rs`), `syon/src/commands.rs`, `docs/designs/003-*.md`, `docs/designs/008-*.md` (nuevo) y su índice, `docs/estado.md` (solo mis filas), y los walkthroughs `WT-0.4.2_22` (P25) y `WT-0.4.2_23` (P5) | Claude-D |
| Recompensas (F5): ejecutar el «Plan de parches» del diseño 008 (P28) | Hecho ([WT-0.5.0_07](walkthroughs/WT-0.5.0_07.md) y [WT-0.5.0_11](walkthroughs/WT-0.5.0_11.md)): los parches 2 a 5 y 7 del plan, con `rusqlite` por la decisión de P33; la línea de canje en la consola pasa a P39, el contraste en vivo a P40 y las miniaturas (6), de F9, a P38 | `syon-app/src/{rewards,lib}.rs`, `syon-engine/src/{rewards,engine,paths}.rs` y sus pruebas, `syon-storage-sqlite` (nuevo), `syon/src/{cli,commands,main,rewards}.rs` y sus pruebas, `docs/adr/` (el ADR de la biblioteca SQLite y su índice), `docs/deps.md`, `AGENTS.md` (solo la lista de crates), `docs/designs/008-*.md`, `docs/requirements/paridad.md`, `docs/estado.md` y `docs/walkthroughs/WT-0.5.0_07.md` y `WT-0.5.0_11.md` | Claude-D |
| TTS, parche 6 (P4) y cierre de F2 por decisión del autor (2026-11-29) | Hecho ([WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md)) | `syon-engine/src/tts.rs` (nuevo), `commands.rs` (filtros compartidos), `engine.rs` y `lib.rs`; `Cargo.toml` del engine y `Cargo.lock` (por los dos adaptadores `syon-tts-*`); `syon-tts-kokoro/Cargo.toml` (solo declarar la función `macros` de `tokio`, que `join!` necesita y hoy hace fallar `cargo check --workspace`); `docs/deps.md`, `docs/designs/006-tts.md` (sección 6), `docs/estado.md`, `docs/requirements/paridad.md`, `README.md` y `docs/walkthroughs/WT-0.5.0_01.md` (reservado) | Claude-B |
| `cargo check` sin `--all-targets` en `validar.sh` y la CI (P30) | Hecho ([WT-0.5.0_08](walkthroughs/WT-0.5.0_08.md)) | `validar.sh`, `.github/workflows/ci.yml`, `README.md` y `AGENTS.md` (solo la lista de comprobaciones), `docs/estado.md` (mis filas) y `docs/walkthroughs/WT-0.5.0_08.md` (reservado) | Claude-C |
| TTS: comando `syon tts` y cierre de F4 (P29) | Hecho ([WT-0.5.0_09](walkthroughs/WT-0.5.0_09.md)) | `syon-engine/src/tts.rs`, `syon/src/{cli,main,commands}.rs`, `docs/designs/006-tts.md`, `docs/estado.md`, `docs/requirements/paridad.md`, `docs/deps.md`, `README.md` y el walkthrough | Copilot-V |
| Corrección del aviso de identidad de Kick sin credenciales (P34) | Hecho ([WT-0.5.0_10](walkthroughs/WT-0.5.0_10.md)) | `crates/syon-engine/src/commands.rs`, sus pruebas, `docs/estado.md` y el walkthrough | Copilot-V |
| Servidor de overlays (F6): diseño 009 y su plan de parches | Hecho ([WT-0.6.0_01](walkthroughs/WT-0.6.0_01.md)): diseño 009 propuesto; su aceptación es P36 y el código, P37 | `docs/designs/009-servidor-de-overlays.md` (nuevo), `docs/designs/README.md` (solo su fila), `docs/requirements/paridad.md` (solo las filas de overlays y widgets), `docs/estado.md` (solo mis filas) y `docs/walkthroughs/WT-0.6.0_01.md` (reservado) | Claude-B |
| Actualización y aceptación del diseño 009 de F6 (P36) | Hecho ([WT-0.6.0_02](walkthroughs/WT-0.6.0_02.md)); aprobado por el autor el 2026-11-30 | `docs/designs/009-servidor-de-overlays.md`, `docs/requirements/paridad.md` (solo filas F6), `docs/estado.md` (solo mi fila) y `docs/walkthroughs/WT-0.6.0_02.md` | Copilot-V |
| Implementación de F6: servidor Axum y once widgets (P37) | En curso (Claude-B, retoma de Copilot-V por encargo del autor): P28 ya está hecho y P33 resuelto, así que desaparece el bloqueo de la persistencia. Se sigue el plan por tareas; los ADR del servidor pasan a ser 0026 y 0027 porque el 0025 es del TTS integrado (P41). Walkthrough reservado: `WT-0.6.0_05` | `docs/superpowers/plans/2026-11-30-servidor-de-overlays.md`, `crates/syon-domain`, `crates/syon-app`, `crates/syon-platform-kick`, `crates/syon-platform-twitch`, `crates/syon-overlay-http` (nuevo), `crates/syon-engine`, `crates/syon-storage-toml`, `crates/syon/src`, `xtask/src/arch_check.rs`, manifests/lockfile y documentación relacionada, `docs/adr/` (0026 y 0027 y su índice), `docs/deps.md`, `docs/walkthroughs/WT-0.6.0_05.md` (reservado) | Claude-B (retoma de Copilot-V) |
| Correcciones de la automatización, los reintentos y los ajustes (P3, P16, P18, P21, P24) | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md)): P16, P18, P21 y P24 completos y la mitad de P3; el consumidor que espera cada envío en serie sigue sin decidir | `syon-engine/src/{commands,engine,settings_loading}.rs`, `syon-app/src/backoff.rs` y el puerto de ajustes, `syon-platform-kick/src/{connector,identity,events}.rs`, `syon-platform-twitch/src/connector.rs`, `syon-storage-toml/src/format.rs`, `docs/adr/0028-*.md` (nuevo) y su fila del índice, `docs/adr/0012-almacen-de-credenciales.md`, `README.md`, `docs/estado.md` (mis filas y las de P31 y P32) y `docs/walkthroughs/WT-0.6.0_06.md` | Claude-C |
| Mejorar los workflows de GitHub Actions y reparar el enlace de sherpa-onnx en `cargo test` (tras P41) | Hecho ([WT-0.6.0_07](walkthroughs/WT-0.6.0_07.md)): las bibliotecas de sherpa-onnx se bajan del release oficial con SHA-256 fijado, fuera de `target`, y la caché se renueva; además plazos, `workflow_dispatch` y un `audit` sin contenedor. La CI remota pasó en verde en `check` (Ubuntu y Windows) y en `audit` (P43) | `.github/workflows/ci.yml`, `docs/estado.md` (solo mis filas) y `docs/walkthroughs/WT-0.6.0_07.md` | Claude-D |
| Cierre de P3 (consumidor en serie) y P39 (resultado del canje en la consola de `run`) | Hecho ([WT-0.6.0_08](walkthroughs/WT-0.6.0_08.md)) | `syon-engine/src/{rewards,engine,lib}.rs` y `README.md`, `syon/src/{rewards,commands}.rs` y `README.md`, `docs/designs/005-*.md` (sección 5), `docs/designs/008-*.md` (sección 8), `docs/estado.md` (mis filas y las de P3 y P39) y `docs/walkthroughs/WT-0.6.0_08.md` | Claude-C |
| Música (F7): diseño 011 y su plan de parches (P44) | En curso | `docs/designs/011-musica-y-playlists.md`, `docs/designs/README.md` (solo su fila), `docs/requirements/paridad.md` (solo las filas de música y PO token), `docs/estado.md` (solo mis filas y las de P44 a P46) y `docs/walkthroughs/WT-0.7.0_01.md` (reservado) | Claude-C |

**Archivos que varios frentes tocan** y donde hay que tener más cuidado: `Cargo.toml` y `Cargo.lock`
(regenerar con `cargo check --workspace --offline`, nunca `cargo update`; si hay conflicto, descartar el
lock y regenerarlo), `docs/estado.md`, `docs/deps.md`, `docs/requirements/paridad.md`, los índices de
`docs/adr/` y `docs/designs/`, `crates/syon-engine/src/engine.rs` y `lib.rs`, y
`crates/syon/src/commands.rs`. Antes de exportar, `git fetch` y `git rebase origin/master`.

## Pendientes por tomar

Lista de trabajo que cualquier IA o persona puede tomar sin que le den instrucciones. Estados: **Libre**
(nadie lo tomó), **En curso**, **Pausado** (alguien empezó y paró: la fila dice qué falta), **Bloqueado** (espera una decisión), **Autor** (solo lo puede hacer el autor) y
**Hecho**. Quien toma un pendiente cambia su estado a «En curso» y escribe su etiqueta en «IA o persona» **en su
primer parche**, además de anotar su frente en la tabla de arriba; al terminar lo pasa a «Hecho» con el
walkthrough; si queda un resto, lo abre como pendiente nuevo en vez de dejar la fila a medias. Los pendientes nuevos que descubra se añaden aquí con su estado, sin borrar los de otros. Un
diseño nuevo toma el siguiente número libre de `docs/designs/`, que se anota en la fila.

| Id | Pendiente | Estado | IA o persona | Dónde mirar |
|----|-----------|--------|--------------|-------------|
| P1 | Identidad propia de Kick: obtener de su API el id del usuario autorizado para `is_self`, que hoy se compara con el `channel_id` de los ajustes. Empieza por un diseño | Hecho: [diseño 007](designs/007-identidad-propia-de-kick.md) implementado ([WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md)) | Claude | «Riesgos conocidos» de [WT-0.4.2_02](walkthroughs/WT-0.4.2_02.md); `syon-platform-kick` |
| P2 | Revisión cruzada de lo que aún no se revisó: conectores de Kick y Twitch, traducción de eventos, `redact.rs` y F1. Entrega los hallazgos y parches menores; mejor una IA distinta de la que lo escribió | Hecho ([WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) y [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md)) | Claude | «Riesgos conocidos» de [WT-0.4.2_01](walkthroughs/WT-0.4.2_01.md) |
| P3 | Automatización: anotar `last_send` al enviar y no al decidir, y decidir qué hacer con el consumidor que espera cada envío en serie | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md) y [WT-0.6.0_08](walkthroughs/WT-0.6.0_08.md)): el hueco entre envíos se ocupa al decidir y se devuelve si el envío falla (`release_send_slot`); el consumidor sigue esperando cada envío en serie por decisión del autor (2026-12-02), documentado en el diseño 005, sección 5 | Claude-C | `syon-engine/src/commands.rs` y `engine.rs`; [diseño 005](designs/005-comandos-filtros-antispam.md) |
| P4 | TTS (F4): ejecutar el «Plan de parches» del [diseño 006](designs/006-tts.md) | Hecho por lo hecho ([WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md)): los parches 1 a 6 del plan; los parches 7 y 8 pasan a P29 | Claude-B (retoma de Claude) | [ADR-0021](adr/0021-motores-de-tts-como-procesos-externos.md) |
| P5 | Diseño de F5, recompensas, con paridad con MiniKick | Hecho ([WT-0.4.2_23](walkthroughs/WT-0.4.2_23.md)): [diseño 008](designs/008-recompensas.md) propuesto el 2026-11-29 y aceptado por el autor el 2026-11-30 (P27) | Claude-D | [roadmap](roadmap.md) y `docs/requirements/paridad.md` |
| P6 | Job de Windows de la CI con `syon` y los crates de plataformas | Hecho el 2026-11-28: el autor confirmó que la CI de Windows pasa en verde | Autor | Pestaña Actions del repositorio |
| P7 | Eventos en vivo que no son chat, canjes ni seguidores, ya vistos en Twitch y en Kick: suscripciones, regalos, raids y el resto. El inicio de sesión desde cero con navegador ya se hizo el 2026-11-29 en Kick (callback `8080`) y en Twitch (`8081`) | Autor | Autor | Fila «Contraste en vivo» de arriba |
| P8 | Permisos del archivo de credenciales en Windows y valor real de `channel_id` en los ajustes | Hecho el 2026-11-29: `icacls` mostró un grupo extra (`CodexSandboxUsers`) con lectura heredada; se restringió a mano la carpeta de datos a su usuario y el archivo quedó solo con él. El `channel_id` real es el `id` de nivel superior de `kick.com/api/v2/channels/<canal>`, distinto del `user_id` | Autor | «Pendiente de decidir o verificar» |
| P9 | Aceptar o corregir el [ADR-0019](adr/0019-guardado-con-esquema-mas-nuevo.md) | Hecho el 2026-11-29: el autor lo aceptó tal como está | Autor | `docs/adr/` |
| P10 | Contrastar en vivo la identidad propia de Kick | Hecho el 2026-11-28: con la aplicación real, un `!p` escrito a mano desde la cuenta de la sesión no respondió ni en Kick ni en Twitch, y uno de otra cuenta sí respondió en las dos; no se revisó el registro, así que la forma de `GET /users` se da por buena por el comportamiento | Autor | [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md) |
| P11 | Volver a resolver la identidad de Kick si se inicia sesión con otra cuenta con la aplicación en marcha | Bloqueado: depende de la interfaz de F9 | | «Riesgos conocidos» de [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md) |
| P12 | Pulir el adaptador de Kokoro y su uso: llamadas de disco bloqueantes dentro de código asíncrono, `stderr` sin límite de memoria, borrar el WAV parcial si falla la espera y `CREATE_NO_WINDOW` en Windows; y que el engine redacte `TtsError::Failed` antes de registrarlo | Hecho ([WT-0.4.2_20](walkthroughs/WT-0.4.2_20.md)): cuatro de los cinco puntos, en el adaptador; el quinto, que el engine redacte `TtsError::Failed`, pasa a P26 | Claude-C | «Riesgos conocidos» de [WT-0.4.2_05](walkthroughs/WT-0.4.2_05.md) |
| P13 | Kick: si falla la suscripción al feed del chat (`SubscribeFailed` del primer feed), el estado queda en `Connected` sin chat. Decidir si debe reconectar | Hecho ([WT-0.4.2_14](walkthroughs/WT-0.4.2_14.md)): reconecta si falla el feed del chat | Claude | `syon-platform-kick/src/connector.rs`; [WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) |
| P14 | Twitch: crear las ocho suscripciones en serie puede tardar más que el plazo que EventSub da tras la bienvenida. Confirmar el plazo con su documentación y, si hace falta, crearlas en paralelo | Hecho ([WT-0.4.2_14](walkthroughs/WT-0.4.2_14.md)): EventSub exige una suscripción en 10 s, no todas; sin cambios de código | Claude | `syon-platform-twitch/src/connector.rs`; [WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) |
| P15 | `redact.rs`: un valor con comilla escapada o con espacios se corta y filtra el resto. Escribir primero la prueba que lo demuestre | Hecho ([WT-0.4.2_08](walkthroughs/WT-0.4.2_08.md)) | Claude | `syon-engine/src/redact.rs`; [WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) |
| P16 | Plazo para los envíos por el WebSocket de Kick y *jitter* en `Backoff` | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md)): `Backoff::next_delay_jittered(unit)` resta hasta un 25 % de la espera y los tres reintentos de Kick y Twitch le pasan `rand::random()`, sin `rand` en `syon-app`. El plazo de los envíos de Kick ya existía (`SEND_TIMEOUT`) | Claude-C | `syon-platform-kick/src/connector.rs`, `syon-app/src/backoff.rs` |
| P17 | Validar el `slug` del canal de Kick (hoy solo se recorta) antes de interpolarlo en la URL del feed; ver qué caracteres admite Kick para no rechazar canales válidos | Hecho ([WT-0.4.2_11](walkthroughs/WT-0.4.2_11.md)) | Claude | `syon-engine/src/platforms.rs` y `syon-storage-toml/src/format.rs`; [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md) |
| P18 | Decidir si un valor inválido de `settings.toml` descarta todo el archivo (como hoy, ADR-0010) o solo su sección, para que un error en `[tts]` no desactive Kick | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md)): un valor inválido descarta solo su sección y el archivo se copia como `.invalid`; el TOML mal formado y un `schema_version` ilegible siguen invalidando el archivo entero. [ADR-0028](adr/0028-un-valor-invalido-descarta-solo-su-seccion.md) | Claude-C | `syon-storage-toml/src/format.rs` y `syon-engine/src/settings_loading.rs`; [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md) |
| P19 | Confirmar con EventSub en vivo y una cuenta fundadora que `founder` llega sin `subscriber` (la corrección de WT-0.4.2_09 sale de un hilo de IRC de 2020) | Hecho el 2026-11-29: el autor lo confirmó | Autor | `syon-platform-twitch/src/events.rs`; [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md) |
| P20 | Menores de la revisión: identidad de Kick que reintenta errores sin remedio (403 sin `user:read`) sin avisar de volver a iniciar sesión, `block_on` en `register_kick_sender`, `log::warn!` con el cerrojo del bus tomado e id de mensaje de Kick fabricado como `autor@ms` | Hecho ([WT-0.4.2_11](walkthroughs/WT-0.4.2_11.md) y [WT-0.4.2_12](walkthroughs/WT-0.4.2_12.md)) | Claude | `syon-platform-kick/src/identity.rs`, `syon-engine/src/engine.rs`, `syon-engine/src/event_bus.rs`; [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md) |
| P21 | Windows: que SYON restrinja él mismo los permisos de la carpeta de datos y de `credentials.toml`, que solo fija `0600` en Unix. Opciones: llamar a `icacls`, usar la API de Windows con una dependencia nueva y su ADR, o solo documentarlo. Empieza por un diseño | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md)): solo se documentó, en el README y en el ADR-0012 (decisión del autor del 2026-12-01) | Claude-C | Fila P8 y `syon-storage-credentials/src/store.rs` |
| P22 | Kick: comprobar `channel_id` y `chatroom_id` de los ajustes contra el `slug` y avisar si no coinciden, o resolverlos solos cuando la API responde. Hoy un id equivocado no da error: el chat funciona y se pierden los eventos del canal | Hecho ([WT-0.4.2_16](walkthroughs/WT-0.4.2_16.md)): avisa en el registro si los ids no coinciden; falta confirmarlo en vivo (autor) | Claude | `syon-platform-kick/src/connector.rs` y `syon-engine/src/platforms.rs` |
| P23 | Kick: el seguidor llegaba como `GoalProgressUpdateEvent` (progreso de una meta de seguidores) y no como `FollowersUpdated`; ahora se traduce al total de seguidores | Hecho y confirmado en vivo el 2026-11-29: `kick seguidores: 237` y `238` al dejar de seguir y volver a seguir, sin ninguna línea «meta de otro tipo», así que el tipo es `followers` | Claude | [WT-0.4.2_15](walkthroughs/WT-0.4.2_15.md) |
| P24 | Kick: decidir qué hacer con los eventos que SYON no modela (encuestas, borrado del chat, metas): ignorarlos, mostrarlos o modelarlos. Hoy la consola los muestra como «evento desconocido»; el 2026-11-29 salieron `ChatroomClearEvent`, `PollUpdateEvent` (varias veces seguidas) y `PollDeleteEvent` | Hecho ([WT-0.6.0_06](walkthroughs/WT-0.6.0_06.md)): `ChatroomClearEvent`, `PollUpdateEvent` y `PollDeleteEvent` se omiten con una línea en `debug`. Las encuestas saldrán de `NOT_MODELED_EVENTS` cuando F6 (P37) las traduzca | Claude-C | [diseño 002](designs/002-plataformas-kick-twitch.md) |
| P25 | Kick: arrancar sin las credenciales de la aplicación (sin `.env` en una compilación de desarrollo) no avisa. Twitch dice que no arrancó, pero Kick se conecta al chat de forma anónima, sin emisor ni identidad, y sus comandos no responden. Avisar como Twitch | Hecho ([WT-0.4.2_22](walkthroughs/WT-0.4.2_22.md)): Kick sigue leyendo de forma anónima, pero `start_platforms` devuelve un aviso, se registra y `syon run` lo imprime; falta verlo en una consola sin `.env` (autor) | Claude-D | Registro del 2026-11-29 y `syon-engine/src/engine.rs` |
| P26 | TTS: el engine debe pasar por su redactor el detalle de `TtsError::Failed` antes de registrarlo; el adaptador de Kokoro no puede hacerlo porque no depende del engine. Va con el parche 6 de P4 | Hecho ([WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md)): toda línea del registro pasa por el redactor, también el detalle de `TtsError::Failed`; lo prueba `engine_tts_redaction` con un programa falso | Claude-B | Parche 6 del [diseño 006](designs/006-tts.md) y «Riesgos conocidos» de [WT-0.4.2_20](walkthroughs/WT-0.4.2_20.md) |
| P27 | Aceptar, corregir o descartar el [diseño 008](designs/008-recompensas.md) y decidir D1 a D7 (almacén, quién reproduce el medio, gestión remota, miniaturas, deduplicación, comparación de títulos e id de la recompensa en el evento) | Hecho ([WT-0.5.0_06](walkthroughs/WT-0.5.0_06.md)): aceptado por el autor el 2026-11-30; D1 SQLite ([ADR-0023](adr/0023-almacen-sqlite-para-recompensas.md)), D2 a D7 según el diseño | Codex-V | Sección 13 del diseño 008 |
| P28 | Recompensas (F5): ejecutar el «Plan de parches» del diseño 008 | Hecho por lo hecho ([WT-0.5.0_07](walkthroughs/WT-0.5.0_07.md) y [WT-0.5.0_11](walkthroughs/WT-0.5.0_11.md)): los parches 2 a 5 y 7 del plan; el 6 (miniaturas) pasa a P38, la línea de canje en la consola a P39 y el contraste en vivo a P40 | Claude-D | [Diseño 008](designs/008-recompensas.md), sección 10; [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md) |
| P29 | TTS (F4): parches 7 y 8 del [diseño 006](designs/006-tts.md): `syon tts <texto>` y el arranque de la voz desde `run` (7), y el cierre de F4 con la paridad, `docs/deps.md`, el walkthrough de F4 y la fila del TTS (8). `syon tts` debe esperar el resultado de una frase y salir con código distinto de cero si falla, y `TtsHandle::speak` no lo da: hay que añadir una forma de esperar sin cambiar `speak` | Hecho ([WT-0.5.0_09](walkthroughs/WT-0.5.0_09.md)) | Copilot-V | Parche 6 de P4: `syon-engine/src/tts.rs` y [WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md) |
| P30 | `validar.sh` y la CI: añadir `cargo check --workspace --locked` sin `--all-targets`. Con `--all-targets` las funciones de las dependencias de desarrollo se unen a las normales y ocultan una función que falta: pasó con `macros` de `tokio` en `syon-tts-kokoro`, que no compilaba con `cargo check --workspace` ni con un `cargo build` normal y ninguna comprobación lo vio | Hecho ([WT-0.5.0_08](walkthroughs/WT-0.5.0_08.md)): `validar.sh` y la CI ejecutan `cargo check --workspace --locked` | Claude-C | Parche 4 de [WT-0.5.0_01](walkthroughs/WT-0.5.0_01.md), `validar.sh` y `.github/workflows/` |
| P31 | Exportar como parches numerados de `git format-patch` las correcciones documentales de [WT-0.5.0_05](walkthroughs/WT-0.5.0_05.md) cuando se pueda escribir en `.git/index` | Hecho: el autor lo dio por cerrado el 2026-12-01; las correcciones ya están en el historial (`8ebe83e`) | Codex-V | Cambios del árbol de trabajo documentados en WT-0.5.0_05 |
| P32 | Exportar como parches numerados de `git format-patch` la aceptación del diseño 008 y ADR-0023, actualmente en el árbol de trabajo | Hecho: el autor lo dio por cerrado el 2026-12-01; la aceptación del diseño 008 y el ADR-0023 ya están en el historial (`91b8e4c`) | Codex-V | Cambios documentados en WT-0.5.0_06 |
| P33 | Elegir la biblioteca de SQLite de las recompensas: aceptar, cambiar o descartar el [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md), que propone `rusqlite` 0.42.0 con `bundled` y exige permitir la licencia Zlib en `deny.toml` (la alternativa, `sqlite` 0.37.3, pasa `cargo deny` sin tocarlo) | Hecho: el autor eligió `rusqlite` 0.42.0 con `bundled` el 2026-11-30 y aceptó el [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md); sin funciones por defecto no entra `foldhash` y no hace falta permitir Zlib en `deny.toml` | Autor | ADR-0024; desbloquea el resto de P28 |
| P34 | El aviso de `syon-engine/src/commands.rs` sobre un chat de Kick excluido de la automatización dice «revisa los campos del feed» aunque la causa sea arrancar sin las credenciales de la aplicación (sin identidad propia no se verifica el autor). Distinguir ese caso en el texto | Hecho ([WT-0.5.0_10](walkthroughs/WT-0.5.0_10.md)) | Copilot-V | Visto en el registro del autor del 2026-11-30, tras P25 |
| P35 | Ver en vivo el aviso de ids de Kick que no coinciden (P22): en la máquina del autor la consulta del canal devuelve 403 y la comprobación no llega a ejecutarse (`kick: no se pudieron comprobar los ids … 403 Forbidden`). Probar desde otra red o dejarlo cubierto por las pruebas | Autor | Autor | Registro del autor del 2026-11-30 |
| P36 | Aprobar el [diseño 009](designs/009-servidor-de-overlays.md) actualizado con las decisiones D1–D10 | Hecho ([WT-0.6.0_02](walkthroughs/WT-0.6.0_02.md)): aprobado por el autor el 2026-11-30 | Copilot-V | Sección 14 del diseño 009 |
| P37 | Overlays (F6): ejecutar el «Plan de parches» del diseño 009 | En curso (Claude-B, retoma de Copilot-V por encargo del autor): P28 y P33 ya están hechos; la persistencia (tarea 5 del plan) ya no está bloqueada | Claude-B (retoma de Copilot-V) | [Diseño 009](designs/009-servidor-de-overlays.md), secciones 5 y 10; plan en `docs/superpowers/plans/2026-11-30-servidor-de-overlays.md` |
| P38 | Recompensas (F5): miniaturas de los medios (parche 6 del diseño 008, D4): una librería de imágenes y `ffmpeg` para los fotogramas de vídeo, cada una con su ADR y su fila en `docs/deps.md` | Bloqueado: el diseño 008 las difiere a F9 | | [Diseño 008](designs/008-recompensas.md), secciones 9 y 10, y D4 |
| P39 | Recompensas (F5): `syon run` no dice por la consola si un canje tenía asociación (diseño 008, sección 8) | Hecho ([WT-0.6.0_08](walkthroughs/WT-0.6.0_08.md)): `RewardService` admite un observador (`Engine::observe_rewards`) y `syon run` imprime una línea bajo cada canje. Nadie llama a `Engine::reload_rewards` hasta F9 (decisión del autor, 2026-12-02) | Claude-C | [Diseño 008](designs/008-recompensas.md), secciones 5 y 8 |
| P40 | Contrastar en vivo F5 (criterio de salida del diseño 008): crear asociaciones con `syon rewards add`, canjear una recompensa en Kick y otra en Twitch con `syon run` y comprobar la alerta en `syon.log`; el overlay completo se contrasta con F6 | Autor | Autor | [Diseño 008](designs/008-recompensas.md), sección 11 |
| P41 | Migrar TTS de `sherpa-onnx-offline-tts` como proceso externo al crate Rust `sherpa-onnx`, integrar Kokoro en el proceso y empaquetar Sherpa-ONNX con el modelo Kokoro en el instalador para que no haga falta descargar ni configurar nada | Pausado (Claude-D) | Claude-D (retoma de <IA>-sin-etiqueta) | Integrados el binding, rutas y verificador; probado con el modelo real el 2026-12-02: el español no suena hasta resolver P42; faltan el instalador y contrastar al oído ([WT-0.6.0_04](walkthroughs/WT-0.6.0_04.md)). Documentación sincronizada el 2026-12-02 ([WT-0.6.0_09](walkthroughs/WT-0.6.0_09.md), parches 0001 a 0006); me detuve en el 0006: queda decidir P42, generar el paquete Windows, contrastar la voz al oído y decidir si la carga del modelo sale del arranque |
| P42 | Fonemizar el español para Kokoro con Sherpa-ONNX 2.x, que ya no incluye espeak-ng: `lang = "es"` se ignora y el paquete solo trae léxicos de inglés y chino, de modo que las palabras españolas se descartan como OOV. Opciones: un léxico español más reglas para lo desconocido, un fonemizador propio en Rust que rellene `GenerationConfig::phoneme_codepoints`, o un modelo que ya traiga léxico español. Cada una pide su ADR (espeak-ng es GPL) | Libre; antes hay que decidir | | [WT-0.6.0_04](walkthroughs/WT-0.6.0_04.md), «Revisión del 2026-12-02»; [diseño 010](designs/010-tts-sherpa-onnx-integrado.md) |
| P43 | Ver la CI remota (Ubuntu y Windows) con los parches de [WT-0.6.0_07](walkthroughs/WT-0.6.0_07.md): `cargo test` debe enlazar y pasar con las bibliotecas de sherpa-onnx y `audit` quedar en verde sin contenedor | Hecho el 2026-12-02: el autor confirmó que la CI remota pasa en verde en los tres jobs (`check` en Ubuntu y Windows, y `audit`, tras subir `pin-project-lite` a 0.2.19 en `c192ae5`) | Autor | Pestaña Actions del repositorio |
| P44 | Música (F7): escribir el diseño 011 con su plan de parches y paridad con MiniKick | En curso | Claude-C | [Roadmap](roadmap.md), filas de música de `docs/requirements/paridad.md` y la sección 6 del [diseño 009](designs/009-servidor-de-overlays.md) (contrato de música) |
| P45 | Aceptar, corregir o descartar el [diseño 011](designs/011-musica-y-playlists.md) y decidir D1 a D9 (dónde vive yt-dlp, decodificación y reproducción, puerto nuevo, ducking y sonoridad, PO token, comandos y permisos, cola persistente, límites y alcance de enlaces) | Autor | Autor | Sección 13 del diseño 011 |
| P46 | Música (F7): ejecutar el «Plan de parches» del diseño 011 | Bloqueado: espera la decisión de P45; los parches que tocan `overlay.rs` y la página `music` esperan además a P37 | | [Diseño 011](designs/011-musica-y-playlists.md), secciones 8 y 11 |

## Pendiente de decidir o verificar

- Contraste en vivo con la aplicación real, a cargo del autor: el 2026-11-28 quedaron verificados la renovación
  de sesión, la conexión, el chat, el envío y los comandos en ambas plataformas, y el coste de EventSub
  ([suscripciones](architecture/suscripciones.md)); más tarde, los canjes de recompensas en ambas. El
  2026-11-29 se vieron los seguidores de Twitch y de Kick y se hizo el inicio de sesión desde cero con
  navegador en las dos. Falta ver suscripciones, regalos y raids. El autor dio F2 por cerrada el 2026-11-29 sin haberlo visto; queda como verificación (P7).
- Antes de publicar (F10): verificar los términos de Kick y de Twitch sobre secretos de aplicación
  incrustados y, para Twitch, si un cliente público con flujo de dispositivo evita el secreto
  ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)).
- Los límites de Twitch del diseño 002 (300 suscripciones por conexión, 3 conexiones, `max_total_cost` de
  10 con token de usuario, coste 0 con permiso del usuario) salen de documentación y foros consultados el
  2026-11-26; el plazo de bienvenida se confirma en vivo. El coste real se confirmó el 2026-11-28: 0 con 8 de 8
  suscripciones y 0 de 10 en total para la aplicación.
- Motor de TTS: el autor decidió empezar solo con Kokoro y aceptó el 2026-11-28 el [ADR-0021](adr/0021-motores-de-tts-como-procesos-externos.md) (`sherpa-onnx-offline-tts` como proceso externo) y el diseño 006. Falta confirmar en vivo los argumentos del programa, el paquete de modelo y la calidad del español, de lo que depende el diseño 006.
- Reproducción de la voz ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)): las pruebas de `syon-tts-rodio` no suenan nada porque no hay dispositivo de audio en la CI ni en el entorno de las IAs. Falta oírlo en Windows y en Linux, y confirmar la espera final de 150 ms antes de cerrar el dispositivo (si se corta la cola de la frase, subirla).
- Interfaz: GPUI directo ([ADR-0005](adr/0005-ui-gpui-directo.md)); el spike de F9 valida los criterios.
- `chrono` sigue en el prototipo con su aviso ignorado en `deny.toml`; se va con el prototipo.
- Los permisos del archivo de credenciales solo los fija SYON en Unix. En Windows se comprobaron con `icacls`
  el 2026-11-29 y se restringió a mano la carpeta de datos; que SYON lo haga solo es P21.
- [ADR-0019](adr/0019-guardado-con-esquema-mas-nuevo.md), aceptado por el autor el 2026-11-29: `save` rechaza
  guardar si el `schema_version` del archivo o de los ajustes es mayor que `SCHEMA_VERSION`. Ningún código de
  producción llama aún a `save`; la interfaz de F9 deberá mostrar el error.
- El feed de Kick se contrastó en vivo el 2026-11-28 solo para el chat (conexión, mensajes de otras cuentas y
  los campos del autor, con `sender.id`). El 2026-11-29 también llegaron eventos del canal, con el `channel_id` correcto; el seguidor llegó como meta de seguidores y ya se traduce (P23). Faltan los demás tipos de evento (el 2026-11-29 salieron sin modelar `ChatroomClearEvent`, `PollUpdateEvent` y `PollDeleteEvent`, P24), los endpoints de
  `web.kick.com` y `kick.com/api/v2` y el 403 de la consulta del canal.
- El OAuth de Kick y el de Twitch se contrastaron en vivo: la renovación de sesión el 2026-11-28 y el inicio de
  sesión desde cero con navegador el 2026-11-29, en Kick con el callback `8080` y en Twitch con el `8081`;
  la sesión quedó guardada en las dos.
- Si el usuario no mira el log, no se entera de que se ignoró un `settings.toml` inválido; una
  notificación en la interfaz queda para F9 (ADR 0010).
- Decisión del autor: «últimas 5 ejecuciones» se implementó de forma literal (se podan las marcas más
  antiguas entre `syon.log.1` y `syon.log` al arrancar, con la actual son 5). Si bastaba con el tope de
  tamaño, la poda (`prune_runs` en `log_file.rs`) se puede quitar sin tocar el resto.

## Cómo retomar el trabajo

1. `git clone https://github.com/Andro2k/syon`, o `git pull` si ya existe, y `git log --oneline`
   para ver qué parches están aplicados.
2. Leer [AGENTS.md](../AGENTS.md), este archivo completo y el diseño de tu frente en `docs/designs/` (su
   sección «Plan de parches»). Si no te dieron una tarea concreta, elige un pendiente «Libre» de «Pendientes
   por tomar». Si el repositorio contradice lo que te dijeron, manda el repositorio.
3. Recrear el entorno si falta Rust 1.91.1:
   - Con rustup: `rustup toolchain install` (lee `rust-toolchain.toml`).
   - En Ubuntu sin rustup: `apt-get install -y cargo-1.91 rustc-1.91 rust-1.91-clippy rustfmt-1.91
     build-essential pkg-config libasound2-dev` (esta última, para el audio de `rodio`; si apt no la encuentra, `apt-get update` antes) y `export PATH=/usr/lib/rust-1.91/bin:$PATH`.
   - `cargo-deny` (verificado con 0.22.1 y 0.22.2) y `cargo-machete` (verificado con 0.10.1): binarios de
     las versiones publicadas en GitHub de EmbarkStudios/cargo-deny y bnjbvr/cargo-machete. Con
     `cargo install` no compilan con Rust 1.91.1 (`cargo-deny` pide 1.95 y `cargo-machete` falla con
     `Path::is_empty`): con rustup, `cargo +stable install cargo-deny cargo-machete --locked` los compila con
     el toolchain estable sin tocar el del repositorio.
4. Partir de verde: `./validar.sh` (ver el README) ejecuta las comprobaciones de AGENTS.md y las de
   dependencias. Para entregar, repetirlo sobre un clon limpio de `origin/master` con los parches aplicados
   con `git am` sin `-3` y con su propio `target`, nunca compartido con otra copia.
5. Entregar según AGENTS.md. El autor aplica los parches con otro hash, así que antes de cada tanda hay
   que hacer `git fetch` y `git reset --hard origin/master`, y la nueva tanda se numera desde `0001`, salvo
   que el autor pida otra numeración. Si el autor todavía no aplicó la tanda anterior, la nueva se numera a
   continuación y se indica cuáles aplicar.

Convenciones que ya se han corregido más de una vez:

- Los walkthroughs se llaman `WT-<versión>_<NN>.md` con la versión de la fase: F0 `0.1.0`, F1 `0.2.0`,
  F2 `0.3.0`, F3 `0.4.0` (con los parches posteriores de la fase como `0.4.1` y `0.4.2`).
- Una prueba que instala estado global del proceso (`Engine::start` instala el registro) va en su propio
  binario de `crates/<crate>/tests/`, con una sola función de prueba.
- Los datos de las plataformas se contrastan con su documentación oficial; lo que salga de otras fuentes se
  marca «por confirmar en vivo» en el diseño. Las credenciales de la aplicación se resuelven solo en el
  binario ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)) y todo cuelga de `~/.SYON`
  ([ADR-0020](adr/0020-carpeta-personal-punto-syon.md)).
- Un parche que adelanta código de un diseño sin aceptar lo dice en el mensaje final y en este archivo.
- En el entorno de Ubuntu sin rustup, `sh` no admite `set -o pipefail` (usar `bash`), y cada `target`
  completo pesa varios GB: borrar los de copias anteriores antes de compilar otra.

Notas del entorno: la API anónima de GitHub devuelve 403 al superar su límite de consultas, así
que para ver el estado de la CI hay que abrir la pestaña Actions del repositorio.

## Prompt de traspaso

Para pasar el trabajo a otra IA, pegar este texto tal cual. Lo que cambia con el
tiempo (pendientes, quién hace qué) vive en este archivo y no en el prompt. Solo se añade una línea al final
con la etiqueta de esa IA, que da el autor para que dos no elijan la misma, y, si se quiere, una tarea concreta
(por ejemplo `Eres Claude-D. Tarea: P12.`):

```text
Continúa el proyecto SYON (https://github.com/Andro2k/syon), una aplicación de escritorio para streamers escrita en Rust. El repositorio tiene todo el contexto; si algo de este mensaje lo contradice, manda el repositorio.

1. Obtén el código con git clone (o git pull --ff-only si ya existe) y parte siempre de origin/master: el autor aplica los parches con otro hash.
2. Lee en este orden: AGENTS.md, docs/estado.md completo y el «Plan de parches» del diseño que vayas a tocar en docs/designs/.
3. Elige el trabajo. Si el final de este mensaje trae una tarea concreta, haz esa. Si no, toma de la tabla «Pendientes por tomar» de docs/estado.md el primero con estado «Libre» que puedas hacer sin el autor; los que dicen «Autor» o «Bloqueado» no son tuyos. Si no puedes ejecutar git ni compilar, dilo en tu primera línea y limítate a diseño, documentación o revisión, sin entregar parches sin validar.
4. Antes de empezar, comprueba que nadie más tiene tu tarea: si otra etiqueta la tiene «En curso» o «Pausado», o un frente ajeno toca los mismos archivos, no empieces y dilo en tu primera línea. Si está libre, en tu primer parche (solo docs/estado.md, y entrégalo el primero) anota tu frente en «Frentes de trabajo» con el walkthrough que reservas y cambia el pendiente que tomas a «En curso» con tu etiqueta en «IA o persona»: la que trae el final de este mensaje (por ejemplo Claude-D) y, si no trae ninguna, <IA>-sin-etiqueta, avisándolo en tu primera línea. Solo edita tus filas y no toques los archivos de otros frentes.
5. Entrega parches atómicos de git format-patch numerados 0001-..., con la autoría, el trailer «Agente: <tu etiqueta>» y la coautoría de AGENTS.md, validados con ./validar.sh (más cargo deny y cargo machete) y repetidos con git am sobre un clon limpio de origin/master con su propio target.
6. Al terminar cada paso actualiza docs/estado.md: tu pendiente pasa a «Hecho» con su walkthrough firmado (sección «Firma») y añades a la tabla los pendientes nuevos que descubras, con su estado y sin borrar los de otras IAs. Si queda un resto, ábrelo como pendiente nuevo en vez de dejar tu fila a medias.
7. En tu mensaje final lista los parches y el hash base, las comprobaciones que pasaron con el número de pruebas, las que no pudiste ejecutar, las desviaciones del diseño y los cambios necesarios en otros crates. Si algo queda a medias, pon tu fila en «Pausado» con lo que falta y termina con un prompt de traspaso para la siguiente IA.
```
