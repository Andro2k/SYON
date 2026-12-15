# Estado del proyecto

Última actualización: 2026-12-14. Se actualiza en el mismo parche que completa un paso del
plan (regla 7 de [AGENTS.md](../AGENTS.md)), para que cualquier persona o IA pueda retomar
el trabajo sin depender de una conversación.

## Dónde estamos

Estados: **Cerrada** (el autor la dio por cerrada), **Implementada** (el código está hecho; falta lo que dice la
última columna), **En diseño** y **Pendiente**. El detalle de cada pendiente (`P#`) está en
[«Pendientes por tomar»](#pendientes-por-tomar) y el de cada cambio, en su walkthrough.

| Fase | Estado | Qué está hecho | Qué falta |
| --- | --- | --- | --- |
| F0 · Base del repo | Cerrada | Workspace de Cargo, CI en Linux y Windows, `rustfmt`, `clippy`, `deny.toml`, `docs-check` ([WT-0.1.0_02](walkthroughs/WT-0.1.0_02.md)) | Nada |
| F1 · Núcleo | Cerrada | `syon-domain`, `syon-app`, bus de eventos, rutas y registro del engine, `syon-storage-toml`, `arch-check`; `Engine::start` aparta un `settings.toml` inválido ([ADR-0010](adr/0010-arranque-del-engine.md)); todo cuelga de `~/.SYON` ([ADR-0020](adr/0020-carpeta-personal-punto-syon.md)) ([diseño 001](designs/001-nucleo-dominio-eventos.md), [WT-0.2.0_01](walkthroughs/WT-0.2.0_01.md)) | Nada |
| F2 · Plataformas | Cerrada | `syon-platform-kick`, `syon-platform-twitch`, OAuth (`syon login`), `syon run`, `syon-storage-credentials` ([diseño 002](designs/002-plataformas-kick-twitch.md), [diseño 003](designs/003-arranque-de-plataformas-y-binario.md), [WT-0.3.0_01](walkthroughs/WT-0.3.0_01.md)); contrastada en vivo el 2026-11-28 y 29: sesión, chat, envío, canjes, seguidores e inicio de sesión desde cero | Ver en vivo suscripciones, regalos y raids (P7) y el aviso de ids de Kick que no coinciden (P35) |
| F3 · Chat y comandos | Implementada | Chat unificado y envío ([diseño 004](designs/004-chat-unificado-y-envio.md)), comandos, filtros y antispam ([diseño 005](designs/005-comandos-filtros-antispam.md), [WT-0.4.0_01](walkthroughs/WT-0.4.0_01.md), [WT-0.4.1_01](walkthroughs/WT-0.4.1_01.md)) e identidad propia de Kick ([diseño 007](designs/007-identidad-propia-de-kick.md), [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md)); contrastada en vivo el 2026-11-28; revisión cruzada hecha (P2, [WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) y [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md)) | Confirmar en vivo los roles por insignia; el filtro del chat por plataforma y renovar la identidad de Kick al cambiar de cuenta (P11) dependen de la interfaz (F9) |
| F4 · TTS | Cerrada | `syon-tts-supertonic` (Supertonic-3 local dentro del proceso, español nativo; sustituyó a Kokoro, [ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md) y [diseño 012](designs/012-tts-supertonic-3.md)), `syon-tts-rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)), cola y trabajador, `syon tts`, `read_own_messages`, emotes sin leer y ajustes de límite, hilos y frases ([WT-0.6.0_13](walkthroughs/WT-0.6.0_13.md)); voz 5 por defecto, elegida por el autor; el autor la dio por cerrada el 2026-12-06 tras comprobarla | Nada para el cierre: el autor comprobó el 2026-12-06 que la voz se oye y funciona, `read_own_messages` incluido (P57). Siguen abiertos en «Pendientes por tomar» el paquete de Windows (P41) y la licencia OpenRAIL-M (P50) |
| F5 · Recompensas | Implementada | `syon-storage-sqlite` (`rewards.sqlite3`, [ADR-0023](adr/0023-almacen-sqlite-para-recompensas.md) y [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md)), `RewardService`, `syon rewards list\|add\|edit\|remove\|available`, `/rewards available` y `#N` en la TUI ([ADR-0034](adr/0034-listado-de-recompensas-de-las-plataformas.md)), aviso del canje en `syon run` ([diseño 008](designs/008-recompensas.md)) | Contraste de la gestión de recompensas (P55) y de crear y editar desde el formulario (P92); canjes y miniaturas verificados el 2026-12-13 |
| F6 · Overlays | Cerrada | `syon-overlay-http` (Axum, 14 páginas, WebSocket, `widgets.sqlite3`, `syon overlay`) ([diseño 009](designs/009-servidor-de-overlays.md), [WT-0.6.0_05](walkthroughs/WT-0.6.0_05.md)); contrastada en OBS el 2026-12-04 (P51) | Nada; el avatar del shoutout queda fuera por decisión del autor (P52) |
| F7 · Música | Implementada | `syon-music-youtube` (cliente propio de YouTube, sin `yt-dlp`, con el reproductor incrustado y un motor de JavaScript como Sonora, [ADR-0037](adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md)), `syon-music-rodio`, `MusicService` con cola, comandos del chat, playlists, ducking, `syon music` y la página `music` del overlay ([diseño 011](designs/011-musica-y-playlists.md), [ADR-0029](adr/0029-cliente-propio-de-youtube-para-la-musica.md), [ADR-0031](adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md), [WT-0.7.0_09](walkthroughs/WT-0.7.0_09.md)); el cliente prueba otros perfiles de YouTube y dice el motivo real ([WT-0.7.0_10](walkthroughs/WT-0.7.0_10.md) y [WT-0.7.0_11](walkthroughs/WT-0.7.0_11.md)) | El autor comprobó el 2026-12-13 que suena sin trabarse; P97 solo si vuelve a fallar YouTube |
| F8 · Webhooks salientes | Cerrada | [Diseño 014](designs/014-webhooks-salientes.md) aceptado por el autor el 2026-12-05 con D1 a D7 tal como se recomendaban (P53, [WT-0.8.0_01](walkthroughs/WT-0.8.0_01.md)); plan ejecutado en P54 ([WT-0.8.0_03](walkthroughs/WT-0.8.0_03.md)): `syon-webhook-reqwest`, `webhooks.toml` en `syon-storage-credentials`, el consumidor `webhooks` del engine con cola, carriles y reintentos, `syon webhooks` y `/webhooks` ([ADR-0035](adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)) | Nada: el autor confirmó el 2026-12-13 que funcionan y registran todos los eventos |
| F9 · Interfaz | En curso | [Diseño 016](designs/016-interfaz-gpui-kit.md) y [ADR-0036](adr/0036-gpui-kit-para-la-interfaz.md) aceptados por el autor el 2026-12-06 con D1 a D9 según la recomendación (P61); la elección es GPUI directo ([ADR-0005](adr/0005-ui-gpui-directo.md)) a través de GPUI Kit, con el spike como puerta | Cierre de P65, puerta del spike (P72), P71, P74, P80 y P92 |
| F10 · Distribución | En curso | [Diseño 020](designs/020-distribucion.md) y [ADR-0050](adr/0050-instalador-inno-setup-y-actualizador-propio.md), aceptados | Probar el instalador (P108) y hacer el actualizador (P106); antes de publicar, P50 y revisar los términos de YouTube, Kick y Twitch ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)) |
| Transversal | Hecho | TUI de `syon run` ([diseño 013](designs/013-cli-tui-interactiva.md), [ADR-0032](adr/0032-tui-interactiva-con-ratatui-y-crossterm.md)), `cargo xtask verify` ([diseño 015](designs/015-verificacion-y-limpieza-del-prototipo.md), [WT-0.8.0_02](walkthroughs/WT-0.8.0_02.md)), registro `syon.log` ([ADR-0006](adr/0006-registro-de-diagnostico.md)) y licencia GPL-3.0-or-later ([ADR-0033](adr/0033-licencia-gpl-3-0-or-later.md)) | Nada |

## Frentes de trabajo

Quien empieza un frente lo anota aquí **en su primer parche** y solo edita su propia fila; así varias
personas o IAs pueden trabajar a la vez sin pisarse. Al terminar, la fila pasa a «Hecho» con su walkthrough, sin anotar si el autor ya
aplicó los parches: eso consta en el historial de git y la fila se queda desfasada. La columna «Responsable» lleva la etiqueta de la IA (`Claude-D`, regla 8 de [AGENTS.md](../AGENTS.md)) o el
nombre de la persona que tomó el frente, así que esta tabla también es el registro de quién hizo qué. Las filas
anteriores al 2026-11-29 llevan solo el nombre de la IA (Claude, Gemini o Codex): no se pueden atribuir a una
instancia y no se reescriben. Un frente que se deja a medias pasa a «Pausado (etiqueta)» con lo hecho y lo que falta.

Esta tabla lleva los frentes abiertos y los 10 últimos cerrados, para ver qué archivos tocó cada quien hace poco. Al
anotar una fila «Hecho» nueva, las más antiguas pasan enteras, con su orden, a
[frentes-hechos.md](frentes-hechos.md) en el mismo parche (regla 11 de [AGENTS.md](../AGENTS.md)).


| Frente | Estado | Crates y archivos que toca | Responsable |
|--------|--------|----------------------------|-------------|
| Overlays: widgets de tiempo ([diseño 024](designs/024-widgets-de-tiempo.md)), a petición del autor | Pausado (Claude-D) ([WT-0.9.0_89](walkthroughs/WT-0.9.0_89.md)): temporizador, cronómetro y reloj hechos; faltan los otros ocho widgets | `syon-overlay-http` (`pages/base.css`, `pages/widgets/{timer,stopwatch,clock}.html`, `pages.rs`), diseño 024, WT-0.9.0_89 | Claude-D |
| Overlays: rediseño de música ([diseño 023](designs/023-overlay-de-musica.md)), a petición del autor | Hecho ([WT-0.9.0_86](walkthroughs/WT-0.9.0_86.md)): falta que el autor verifique el selector de tamaño | `syon-overlay-http` (`pages/music.*`, `pages.rs`), diseño 023, WT-0.9.0_85 | Claude-D |
| Documentación: ordenar `docs/` (frentes cerrados a `frentes-hechos.md`, walkthroughs 81 y 82 separados), a petición del autor | Hecho ([WT-0.9.0_87](walkthroughs/WT-0.9.0_87.md)) | `AGENTS.md`, `docs/estado.md`, `docs/frentes-hechos.md`, `docs/designs/020-distribucion.md`, `docs/designs/README.md`, `docs/walkthroughs/` | Claude-B |
| Overlays: rediseño del chat ([diseño 021](designs/021-overlay-de-chat.md)), a petición del autor | Hecho ([WT-0.9.0_84](walkthroughs/WT-0.9.0_84.md)): el autor confirma hasta los borrados; falta que verifique los avisos | `syon-app`, `syon-storage-toml`, `syon-overlay-http`, `syon-engine`, `syon-ui`, `assets/i18n` | Claude-D |
| Distribución (F10): versión única, instalador de Windows y workflows de release, a petición del autor | Hecho ([WT-0.10.0_02](walkthroughs/WT-0.10.0_02.md)); falta probarlo en Windows | `Cargo.toml` de la raíz y de los crates (solo la versión), `Cargo.lock`, `xtask/`, `packaging/`, `.github/workflows/release.yml` y `modelo-voz.yml`, `README.md` y la documentación de F10 | Claude-B |
| Distribución (F10): diseño 020 y ADR-0050 (instalador con Inno Setup y actualizador propio), a petición del autor | Hecho ([WT-0.10.0_01](walkthroughs/WT-0.10.0_01.md)): solo documentos; aceptado por el autor | `docs/designs/020-distribucion.md`, `docs/adr/0050-instalador-inno-setup-y-actualizador-propio.md`, sus índices, `docs/estado.md` (solo mis filas y la de F10) y `docs/walkthroughs/WT-0.10.0_01.md` | Claude-B |
| Distribución (F10): buscar actualizaciones desde Ajustes, a petición del autor | Hecho ([WT-0.10.0_03](walkthroughs/WT-0.10.0_03.md)); falta compilar y probar | `syon-app` (`update.rs`), `syon-update-github`, `syon-engine` (`updates.rs`), `syon-ui` (Ajustes), `xtask` (`arch_check.rs`) | Claude-B |
| Distribución (F10): diseño 019 y ADR-0050 (instalador con Inno Setup y actualizador propio), a petición del autor | Hecho ([WT-0.10.0_01](walkthroughs/WT-0.10.0_01.md)): solo documentos; el autor decide D1 a D8 (P102) | `docs/designs/019-distribucion.md`, `docs/adr/0050-instalador-inno-setup-y-actualizador-propio.md`, sus índices, `docs/estado.md` (solo mis filas y la de F10) y `docs/walkthroughs/WT-0.10.0_01.md` | Claude-B |
| Interfaz (F9): pantalla de Registro (diseño 019, parches 1 y 2), a petición del autor | Hecho ([WT-0.9.0_77](walkthroughs/WT-0.9.0_77.md)); falta compilar y probar la interfaz | `syon-engine` (`log_reader.rs`), `syon-ui` (vista, barra lateral, textos), `docs/designs/019` | Claude-D |
| Nombres de comando únicos entre los propios y los integrados (resto del [issue #17](https://github.com/Andro2k/SYON/issues/17); P99) | Hecho ([WT-0.9.0_71](walkthroughs/WT-0.9.0_71.md)), sin probar: a cargo del autor | `syon-app`, `syon-storage-toml`, `syon-engine` (solo el aviso al arrancar) | Claude-D |
| Música (F7): diseño 017 y ADR-0047 (propuestas) del webview de Windows para la sesión de YouTube Music y el PO token, pasos 3 y 4 de P97, a petición del autor «por si acaso» y solo en papel | Hecho ([WT-0.7.0_16](walkthroughs/WT-0.7.0_16.md)): solo documentos, sin código; el autor decide si acepta el diseño | `docs/designs/017-sesion-y-po-token-de-youtube.md` y su fila en `docs/designs/README.md`, `docs/adr/0047-webview-para-la-sesion-y-el-po-token-de-youtube.md` y su fila en `docs/adr/README.md`, `docs/estado.md` (solo mis filas y la de P97) y `docs/walkthroughs/WT-0.7.0_16.md` (reservado); no toca código | Claude-B |
| Almacenamiento: una sola base SQLite, configuración, secretos, registro y caché reorganizados en `~/.SYON`, con migración automática ([issue #16](https://github.com/Andro2k/SYON/issues/16), P99) | Hecho ([WT-0.9.0_61](walkthroughs/WT-0.9.0_61.md)), sin compilar el conjunto ni probar: a cargo del autor | `syon-engine`, `syon-storage-sqlite`, `syon-storage-credentials`, `syon-storage-toml` (solo `format/overlay.rs`), `syon-assets-http` (solo la carpeta), `syon` (rutas), `syon-ui` (solo `appearance.rs`), ADR-0048 y `WT-0.9.0_61` | Claude-D |
| Interfaz (F9), parche 7 del diseño 016, parte del engine de P11 (P71): volver a resolver la identidad de Kick cuando se inicia sesión con otra cuenta con la aplicación en marcha, y pasar con ella el emisor de chat y el catálogo de recompensas a la sesión nueva | En curso | `crates/syon-engine/src/` (`kick_session.rs` nuevo, `engine.rs`, `chat.rs`, `lib.rs`) y sus pruebas, `crates/syon-platform-kick/src/identity.rs` (la celda `OwnUserId` y `resolve_own_user_id`) y su README si hace falta, `docs/designs/007-identidad-propia-de-kick.md` (solo una nota), `docs/estado.md` (solo mis filas, P11 y P71), `docs/pendientes-hechos.md` (solo la fila de P71) y `docs/walkthroughs/WT-0.9.0_07.md` (reservado); no toca `crates/syon-ui/` ni el binario | Claude-D |
| Comandos, filtros y antispam (F3, parte 2) | Implementado en 5 parches de código; límites corregidos para aplicarse por destino. Confirmado en vivo el 2026-11-28: `!p` responde en Kick y en Twitch una vez por mensaje; sin ver en vivo los roles por insignia | `syon-domain`, `syon-app`, `syon-platform-kick`, `syon-platform-twitch`, `syon-storage-toml`, `syon-engine` | Codex |
| Contraste en vivo de Kick y Twitch (F2) | En parte, el 2026-11-28: sesión renovada en ambas, conexión de las dos (Twitch 8 de 8 suscripciones, coste 0, total de la aplicación 0 de 10), chat y envío en ambas. Después, también el 2026-11-28, se vieron canjes de recompensas en ambas. El 2026-11-29 se vio el seguidor de Twitch y, con el `channel_id` correcto, el feed del canal de Kick entrega eventos (`GoalProgressUpdateEvent`), pero el seguidor de Kick llega como el progreso de una meta de seguidores y SYON lo traduce al total (`kick seguidores: 238`, visto en vivo el 2026-11-29, P23). Ese día también se hizo el inicio de sesión desde cero con navegador en Kick (callback `8080`) y en Twitch (`8081`), con la sesión guardada en las dos, y la consola mostró como «evento desconocido» `ChatroomClearEvent`, `PollUpdateEvent` y `PollDeleteEvent` de Kick (P24). Falta ver suscripciones, regalos y raids | Nada de código; con la aplicación real | Autor |

## Pendientes por tomar

Lista de trabajo abierto que cualquier IA o persona puede tomar sin que le den instrucciones. **Aquí solo hay
pendientes abiertos**; los hechos están en [pendientes-hechos.md](pendientes-hechos.md). Estados: **Libre** (nadie lo
tomó), **En curso**, **Pausado** (alguien empezó y paró: la fila dice qué falta), **Bloqueado** (espera una decisión o
a otro pendiente) y **Autor** (solo lo puede hacer el autor). Quien toma un pendiente cambia su estado a «En curso» y
escribe su etiqueta en «IA o persona» **en su primer parche**, además de anotar su frente en la tabla de arriba; al
terminar mueve la fila entera a `docs/pendientes-hechos.md` con el estado «Hecho» y su walkthrough; si queda un resto,
lo abre aquí como pendiente nuevo en vez de dejar la fila a medias. Los pendientes nuevos que descubra se añaden aquí
con su estado, sin borrar los de otros. Un
diseño nuevo toma el siguiente número libre de `docs/designs/`, que se anota en la fila.

| Id | Pendiente | Estado | IA o persona | Dónde mirar |
|----|-----------|--------|--------------|-------------|
| P106 | Distribución (F10): actualizador (diseño 020, sección 5) con la firma minisign de `SHA256SUMS` | Libre | — | `syon-app`, `syon-update-github`, `syon-engine`, `syon-ui`, `xtask` |
| P107 | Distribución (F10): avisos de licencias de terceros dentro del instalador (ADR-0031) | Libre | — | `xtask`, `packaging/` |
| P108 | Distribución (F10): ejecutar el instalador en un Windows limpio (con y sin red, voz y desinstalación) | Autor | Autor | [Diseño 020](designs/020-distribucion.md), sección 7 |
| P7 | Eventos en vivo que no son chat, canjes ni seguidores, ya vistos en Twitch y en Kick: suscripciones, regalos, raids y el resto. El inicio de sesión desde cero con navegador ya se hizo el 2026-11-29 en Kick (callback `8080`) y en Twitch (`8081`) | Autor | Autor | Fila «Contraste en vivo» de arriba |
| P11 | Volver a resolver la identidad de Kick si se inicia sesión con otra cuenta con la aplicación en marcha | Parte del engine: P71 (en curso, Claude-D); la pantalla de conexiones es de P65 | | «Riesgos conocidos» de [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md) |
| P35 | Ver en vivo el aviso de ids de Kick que no coinciden (P22): en la máquina del autor la consulta del canal devuelve 403 y la comprobación no llega a ejecutarse (`kick: no se pudieron comprobar los ids … 403 Forbidden`). Probar desde otra red o dejarlo cubierto por las pruebas | Autor | Autor | Registro del autor del 2026-11-30 |
| P41 | Voz (F4): generar el paquete de Windows con `cargo xtask bundle-tts` | Bloqueado: espera P50, el texto de la licencia que lleva el paquete | | El motor, los ajustes y `bundle-tts` ya son los de Supertonic-3 ([WT-0.7.0_05](walkthroughs/WT-0.7.0_05.md)); el autor comprobó la voz el 2026-12-06 (P57); el origen, con Kokoro, está en [WT-0.6.0_04](walkthroughs/WT-0.6.0_04.md) y [WT-0.6.0_09](walkthroughs/WT-0.6.0_09.md) |
| P50 | TTS: licencia OpenRAIL-M de los pesos de Supertonic-3. El texto de la licencia ya está en `docs/LICENSE-OpenRAIL-M.txt` (15 007 bytes) y su huella y tamaño en el manifiesto de ejemplo; falta redactar los términos que trasladan sus restricciones de uso y el aviso de audio sintético. No es asesoría legal: conviene leerla antes de distribuir | Autor | Autor | [ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md), consecuencias; [diseño 012](designs/012-tts-supertonic-3.md), apartado 8; `docs/tts-package-manifest.example.json` |
| P55 | Contrastar en vivo lo de recompensas de [WT-0.6.0_10](walkthroughs/WT-0.6.0_10.md): `/rewards available` en Kick (tras autorizar de nuevo, porque la sesión guardada no tiene `channel:rewards:read`) y en Twitch, `#N` en `add`/`edit`/`remove`, `rewards edit` con cada opción y la hora local de `syon.log`. Los campos de las dos API salen de su documentación y de clientes de terceros | Autor | Autor | [ADR-0034](adr/0034-listado-de-recompensas-de-las-plataformas.md) |
| P65 | Interfaz (F9): ejecutar los parches 5 a 13 del plan del diseño 016 (chat con filtro por plataforma, la pantalla de conexiones —hecha en [WT-0.9.0_09](walkthroughs/WT-0.9.0_09.md); su parte del engine, P11, es P71—, ajustes, recompensas con P38, música, voz y webhooks, overlays, temas e i18n y cierre; el puente y los modelos son P70, hechos) | Parcial: ya hay chat, comandos, recompensas, widgets, música, voz, webhooks, temas e i18n; falta el cierre | | [Diseño 016](designs/016-interfaz-gpui-kit.md), sección 7 |
| P72 | Interfaz (F9): la puerta de decisión del spike del diseño 016 (sección 6). El autor ya vio sin tirones la lista con 10 000 mensajes y las ráfagas, y los acentos del campo de texto; le falta mirar en Windows pegar, mover el cursor, seleccionar y deshacer, **Enviar**, el botón de overlays y el tamaño de `cargo build --release -p syon`, con el guion de [WT-0.9.0_05](walkthroughs/WT-0.9.0_05.md), y elige seguir con GPUI Kit o un respaldo del ADR-0005. Ubuntu con X11 y Wayland, sin probar. Si falla un criterio crítico (1, 2, 3 o 6), no se escriben más pantallas | Autor | Autor | [Diseño 016](designs/016-interfaz-gpui-kit.md), sección 6 |
| P74 | Interfaz (F9): lo que falta de la estructura de la ventana tomada de Sonora: historial de navegación con atrás y adelante, campo de filtro en la barra de título, barra inferior de estado (música sonando y plataformas conectadas, con datos del puente de P70). Solo ideas, sin copiar código | Bloqueado: espera el puente (P70) para la barra inferior; el resto, libre | | [WT-0.9.0_08](walkthroughs/WT-0.9.0_08.md), [diseño 016](designs/016-interfaz-gpui-kit.md), «Estructura de la ventana» |
| P71 | Interfaz (F9): la parte del engine de P11 (parche 7 del plan): volver a resolver la identidad de Kick cuando se inicia sesión con otra cuenta con la aplicación en marcha, con su prueba en el engine. Solo `crates/syon-engine/` y, si hace falta, `crates/syon-platform-kick/`; no toca `crates/syon-ui/` ni el binario. La pantalla de conexiones es parte de P65 | En curso: reserva `WT-0.9.0_07` | Claude-D | «Riesgos conocidos» de [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md), P11 y [diseño 016](designs/016-interfaz-gpui-kit.md), sección 5 |
| P80 | Interfaz (F9): corregir lo hallado en la revisión del 2026-12-08: chat sin estado vacío; errores de conexiones sin color de error; título repetido bajo la miga de pan; icono genérico en lugar del logo; las reglas empujan la lista de comandos; interruptor de comando sin etiqueta accesible; nombre de plataforma repetido en tres vistas; README de `syon-ui` sin la pantalla de comandos | Libre | | [WT-0.9.0_18](walkthroughs/WT-0.9.0_18.md), «Revisión de la interfaz» |
| P97 | Música (F7): pasos 3 y 4 de la opción B de P66: (3) sesión por cookies y cliente `WEB_REMIX` (256 kbps con Premium); (4) PO token con un minter, que necesita un webview (D5, opción C, F9). El paso 2 (solver de yt-dlp/ejs y TV Samsung) está hecho en [WT-0.7.0_15](walkthroughs/WT-0.7.0_15.md); cada paso solo si el anterior no basta, según el registro nuevo de P66 | Bloqueado: no hace falta mientras la música suene (verificado el 2026-12-13) | | [ADR-0046](adr/0046-solver-de-yt-dlp-ejs.md) y diseño 011, D5 |
| P67 | Voz (F4): decidir si la carga del modelo de Supertonic-3 sale del arranque (con el disco frío tardó unos 20 s) | Autor | Autor | Medir el arranque con y sin la carga adelantada; si se decide moverla, es un parche de `syon-engine` o `syon-tts-supertonic` |
| P92 | Recompensas: crear y editar desde el formulario. «Guardar» envía los cambios a la plataforma y luego guarda la asociación ([WT-0.9.0_72](walkthroughs/WT-0.9.0_72.md)); falta que el autor ejecute las pruebas y lo revise en vivo con una recompensa creada desde SYON en Kick y en Twitch | Por probar | Claude-C | [Diseño 008](designs/008-recompensas.md), sección 7 |
| P101 | Música: arrastrar la cola, quitar o guardar en una playlist desde cada fila, playlists en mosaico y campos de texto que perdían el foco dentro de los widgets ([WT-0.9.0_74](walkthroughs/WT-0.9.0_74.md)). Ajustes tras verlo: iconos, recientes en 3 × 2 y playlist en un diálogo ([WT-0.9.0_75](walkthroughs/WT-0.9.0_75.md)); falta revisarlos en la app | Por probar | Claude-C | [Diseño 011](designs/011-musica-y-playlists.md) |
| P102 | Interfaz: recordar la disposición de los widgets de Música y del panel entre sesiones ([WT-0.9.0_76](walkthroughs/WT-0.9.0_76.md)); falta comprobarlo en la app | Por probar | Claude-C | Archivos en `data/layouts/` |
| P103 | Interfaz: tarjetas de Widgets y recientes de Música repartidas a todo el ancho, y etiquetas de rol centradas en Comandos ([WT-0.9.0_78](walkthroughs/WT-0.9.0_78.md)); falta verlo en la app | Por probar | Claude-C | |
| P104 | Interfaz: las miniaturas de tema tomaban la barra lateral del tema activo ([WT-0.9.0_79](walkthroughs/WT-0.9.0_79.md)); falta verlo en la app | Por probar | Claude-C | |
| P105 | Interfaz: la barra lateral se abre según el ancho y la página tiene un ancho máximo centrado ([WT-0.9.0_80](walkthroughs/WT-0.9.0_80.md)); falta verlo en la app | Por probar | Claude-C | |
| P111 | Panel (antes P106, número repetido): repaso visual, paneles de cuenta y reproductor, y menú «Añadir panel» ([WT-0.9.0_85](walkthroughs/WT-0.9.0_85.md)); falta verlo en la app con las dos cuentas | Por probar | Claude-C | |
| P109 | Voz: velocidad y pasos en la pantalla, con el tiempo de cada frase en el registro ([WT-0.9.0_86](walkthroughs/WT-0.9.0_86.md)); falta medirlo | Por probar | Claude-C | |

| P110 | Voz: motores de Windows y de Edge ([WT-0.9.0_88](walkthroughs/WT-0.9.0_88.md)); falta probarlos en un Windows con internet y medir el consumo frente a Supertonic | Por probar | Claude-C | [Diseño 022](designs/022-voces-de-windows.md), [ADR-0051](adr/0051-voces-de-windows-como-motor-ligero.md), [ADR-0052](adr/0052-voces-en-linea-de-edge.md) |

## Pendiente de decidir o verificar

- Contraste en vivo con la aplicación real, a cargo del autor: el 2026-11-28 quedaron verificados la renovación
  de sesión, la conexión, el chat, el envío y los comandos en ambas plataformas, y el coste de EventSub
  ([suscripciones](architecture/suscripciones.md)); más tarde, los canjes de recompensas en ambas. El
  2026-11-29 se vieron los seguidores de Twitch y de Kick y se hizo el inicio de sesión desde cero con
  navegador en las dos. Falta ver suscripciones, regalos y raids. El autor dio F2 por cerrada el 2026-11-29 sin haberlo visto; queda como verificación (P7).
- Música (F7): el cliente propio de YouTube usa su API interna y no documentada; el diseño 011 (sección 10) dice
  qué evita el enfoque y qué no. Antes de publicar (F10), el autor revisa los términos de YouTube con su
  propia lectura; la alternativa del reproductor oficial incrustado en OBS queda como plan B
  ([ADR-0029](adr/0029-cliente-propio-de-youtube-para-la-musica.md)).
- Antes de publicar (F10): verificar los términos de Kick y de Twitch sobre secretos de aplicación
  incrustados y, para Twitch, si un cliente público con flujo de dispositivo evita el secreto
  ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)).
- Los límites de Twitch del diseño 002 (300 suscripciones por conexión, 3 conexiones, `max_total_cost` de
  10 con token de usuario, coste 0 con permiso del usuario) salen de documentación y foros consultados el
  2026-11-26; el plazo de bienvenida se confirma en vivo. El coste real se confirmó el 2026-11-28: 0 con 8 de 8
  suscripciones y 0 de 10 en total para la aplicación.
- Motor de TTS: el autor sustituyó Kokoro por Supertonic-3 el 2026-12-03 ([ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md) y [diseño 012](designs/012-tts-supertonic-3.md)). El autor comprobó la voz el 2026-12-06; la voz por defecto es la 5, que eligió el autor el 2026-12-04.
- Reproducción de la voz ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)): las pruebas de `syon-tts-rodio` no suenan nada porque no hay dispositivo de audio en la CI ni en el entorno de las IAs. Falta oírlo en Windows y en Linux, y confirmar la espera final de 150 ms antes de cerrar el dispositivo (si se corta la cola de la frase, subirla).
- Interfaz: GPUI directo ([ADR-0005](adr/0005-ui-gpui-directo.md)); el spike de F9 valida los criterios.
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
3. Recrear el entorno si falta Rust 1.100.1:
   - Con rustup: `rustup toolchain install` (lee `rust-toolchain.toml`).
   - En Ubuntu sin rustup: `apt` ya no trae esta versión. Instalar `build-essential pkg-config libasound2-dev` (la última,
     para el audio de `rodio`; si apt no la encuentra, `apt-get update` antes) y el toolchain con `micromamba` desde
     conda-forge (`micromamba create -p <ruta> -c conda-forge rust=1.100.1`) y `export PATH=<ruta>/bin:$PATH`.
   - `cargo-deny` (verificado con 0.22.1 y 0.22.2) y `cargo-machete` (verificado con 0.10.1): binarios de
     las versiones publicadas en GitHub de EmbarkStudios/cargo-deny y bnjbvr/cargo-machete. Con
     `cargo install` no compilaban con Rust 1.91.1 (`cargo-deny` pedía 1.95 y `cargo-machete` fallaba con
     `Path::is_empty`); con 1.100.1 deberían compilar, sin comprobar: con rustup, `cargo +stable install cargo-deny cargo-machete --locked` los compila con
     el toolchain estable sin tocar el del repositorio.
4. Partir de verde con las comprobaciones acotadas de [AGENTS.md](../AGENTS.md) (`cargo xtask verify` lo ejecuta el
   autor y una IA no lo lanza; ver el README). Para auditar dependencias, ejecutar
   `cargo deny --manifest-path Cargo.toml --all-features --log-level warn check` y `cargo machete .`.
   Para entregar, repetir estas comprobaciones sobre un clon limpio de `origin/master` con los parches aplicados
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
5. Entrega parches atómicos de git format-patch numerados 0001-..., con la autoría, el trailer «Agente: <tu etiqueta>» y la coautoría de AGENTS.md, validados con las comprobaciones acotadas de AGENTS.md (no ejecutes `cargo xtask verify`: lo ejecuta el autor y lo anotas como «no ejecutado») más la auditoría de dependencias y repetidos con git am sobre un clon limpio de origin/master con su propio target.
6. Al terminar cada paso actualiza docs/estado.md: tu pendiente pasa a «Hecho» con su walkthrough firmado y su fila se mueve entera a docs/pendientes-hechos.md (sección «Firma») y añades a la tabla los pendientes nuevos que descubras, con su estado y sin borrar los de otras IAs. Si queda un resto, ábrelo como pendiente nuevo en vez de dejar tu fila a medias.
7. En tu mensaje final lista los parches y el hash base, las comprobaciones que pasaron con el número de pruebas, las que no pudiste ejecutar, las desviaciones del diseño y los cambios necesarios en otros crates. Si algo queda a medias, pon tu fila en «Pausado» con lo que falta y termina con un prompt de traspaso para la siguiente IA.
```
