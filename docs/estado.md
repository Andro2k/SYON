# Estado del proyecto

Última actualización: 2026-12-19. Se actualiza en el mismo parche que completa un paso del
plan (regla 7 de [AGENTS.md](../AGENTS.md)), para que cualquier persona o IA pueda retomar
el trabajo sin depender de una conversación.

## Dónde estamos

Estados: **Cerrada** (terminada; lo que quede por comprobar va como pendiente `P#`), **En curso**,
**En diseño** y **Pendiente**. El detalle de cada pendiente (`P#`) está en
[«Pendientes por tomar»](#pendientes-por-tomar) y el de cada cambio, en su walkthrough.

| Fase | Estado | Qué está hecho | Qué falta |
| --- | --- | --- | --- |
| F0 · Base del repo | Cerrada | Workspace de Cargo, CI en Linux y Windows, `rustfmt`, `clippy`, `deny.toml`, `docs-check` ([WT-0.1.0_02](walkthroughs/WT-0.1.0_02.md)) | Nada |
| F1 · Núcleo | Cerrada | `syon-domain`, `syon-app`, bus de eventos, rutas y registro del engine, `syon-storage-toml`, `arch-check`; `Engine::start` aparta un `settings.toml` inválido ([ADR-0010](adr/0010-arranque-del-engine.md)); todo cuelga de `~/.SYON` ([ADR-0020](adr/0020-carpeta-personal-punto-syon.md)) ([diseño 001](designs/001-nucleo-dominio-eventos.md), [WT-0.2.0_01](walkthroughs/WT-0.2.0_01.md)) | Nada |
| F2 · Plataformas | Cerrada | `syon-platform-kick`, `syon-platform-twitch`, OAuth (`syon login`), `syon run`, `syon-storage-credentials` ([diseño 002](designs/002-plataformas-kick-twitch.md), [diseño 003](designs/003-arranque-de-plataformas-y-binario.md), [WT-0.3.0_01](walkthroughs/WT-0.3.0_01.md)); contrastada en vivo el 2026-11-28 y 29: sesión, chat, envío, canjes, seguidores e inicio de sesión desde cero | Nada |
| F3 · Chat y comandos | Cerrada | Chat unificado y envío ([diseño 004](designs/004-chat-unificado-y-envio.md)), comandos, filtros y antispam ([diseño 005](designs/005-comandos-filtros-antispam.md), [WT-0.4.0_01](walkthroughs/WT-0.4.0_01.md), [WT-0.4.1_01](walkthroughs/WT-0.4.1_01.md)) e identidad propia de Kick ([diseño 007](designs/007-identidad-propia-de-kick.md), [WT-0.4.2_04](walkthroughs/WT-0.4.2_04.md)); contrastada en vivo el 2026-11-28; revisión cruzada hecha (P2, [WT-0.4.2_07](walkthroughs/WT-0.4.2_07.md) y [WT-0.4.2_09](walkthroughs/WT-0.4.2_09.md)) | Nada para el cierre; el filtro del chat por plataforma y renovar la identidad de Kick al cambiar de cuenta (P11) se siguen en F9 |
| F4 · TTS | Cerrada | `syon-tts-supertonic` (Supertonic-3 local dentro del proceso, español nativo; sustituyó a Kokoro, [ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md) y [diseño 012](designs/012-tts-supertonic-3.md)), `syon-tts-rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)), cola y trabajador, `syon tts`, `read_own_messages`, emotes sin leer y ajustes de límite, hilos y frases ([WT-0.6.0_13](walkthroughs/WT-0.6.0_13.md)); voz 5 por defecto, elegida por el autor; el autor la dio por cerrada el 2026-12-06 tras comprobarla | Nada: el autor comprobó el 2026-12-06 que la voz se oye y funciona, `read_own_messages` incluido (P57); el paquete de Windows (P41) y la licencia OpenRAIL-M (P50) están cerrados |
| F5 · Recompensas | Cerrada | `syon-storage-sqlite` (`rewards.sqlite3`, [ADR-0023](adr/0023-almacen-sqlite-para-recompensas.md) y [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md)), `RewardService`, `syon rewards list\|add\|edit\|remove\|available`, `/rewards available` y `#N` en la TUI ([ADR-0034](adr/0034-listado-de-recompensas-de-las-plataformas.md)), aviso del canje en `syon run` ([diseño 008](designs/008-recompensas.md)) | Nada para el cierre |
| F6 · Overlays | Cerrada | `syon-overlay-http` (Axum, 14 páginas, WebSocket, `widgets.sqlite3`, `syon overlay`) ([diseño 009](designs/009-servidor-de-overlays.md), [WT-0.6.0_05](walkthroughs/WT-0.6.0_05.md)); contrastada en OBS el 2026-12-04 (P51) | Nada; el avatar del shoutout queda fuera por decisión del autor (P52) |
| F7 · Música | Cerrada | `syon-music-youtube` (cliente propio de YouTube, sin `yt-dlp`, con el reproductor incrustado y un motor de JavaScript como Sonora, [ADR-0037](adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md)), `syon-music-rodio`, `MusicService` con cola, comandos del chat, playlists, ducking, `syon music` y la página `music` del overlay ([diseño 011](designs/011-musica-y-playlists.md), [ADR-0029](adr/0029-cliente-propio-de-youtube-para-la-musica.md), [ADR-0031](adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md), [WT-0.7.0_09](walkthroughs/WT-0.7.0_09.md)); el cliente prueba otros perfiles de YouTube y dice el motivo real ([WT-0.7.0_10](walkthroughs/WT-0.7.0_10.md) y [WT-0.7.0_11](walkthroughs/WT-0.7.0_11.md)) | Nada; P97 solo si vuelve a fallar YouTube |
| F8 · Webhooks salientes | Cerrada | [Diseño 014](designs/014-webhooks-salientes.md) aceptado por el autor el 2026-12-05 con D1 a D7 tal como se recomendaban (P53, [WT-0.8.0_01](walkthroughs/WT-0.8.0_01.md)); plan ejecutado en P54 ([WT-0.8.0_03](walkthroughs/WT-0.8.0_03.md)): `syon-webhook-reqwest`, `webhooks.toml` en `syon-storage-credentials`, el consumidor `webhooks` del engine con cola, carriles y reintentos, `syon webhooks` y `/webhooks` ([ADR-0035](adr/0035-webhooks-salientes-con-hmac-y-reqwest.md)) | Nada: el autor confirmó el 2026-12-13 que funcionan y registran todos los eventos |
| F9 · Interfaz | En curso | [Diseño 016](designs/016-interfaz-gpui-kit.md) y [ADR-0036](adr/0036-gpui-kit-para-la-interfaz.md) aceptados por el autor el 2026-12-06 con D1 a D9 según la recomendación (P61); la elección es GPUI directo ([ADR-0005](adr/0005-ui-gpui-directo.md)) a través de GPUI Kit, con el spike como puerta | Cierre de P65, puerta del spike (P72), P74, P80 y P92 |
| F10 · Distribución | En curso | [Diseño 020](designs/020-distribucion.md) y [ADR-0050](adr/0050-instalador-inno-setup-y-actualizador-propio.md), aceptados | Probar el actualizador (P114), buscar actualizaciones al abrir (P115) y Twitch sin secreto (P116); antes de publicar, revisar los términos de YouTube, Kick y Twitch ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)) |
| Transversal | Cerrada | TUI de `syon run` ([diseño 013](designs/013-cli-tui-interactiva.md), [ADR-0032](adr/0032-tui-interactiva-con-ratatui-y-crossterm.md)), `cargo xtask verify` ([diseño 015](designs/015-verificacion-y-limpieza-del-prototipo.md), [WT-0.8.0_02](walkthroughs/WT-0.8.0_02.md)), registro `syon.log` ([ADR-0006](adr/0006-registro-de-diagnostico.md)) y licencia GPL-3.0-or-later ([ADR-0033](adr/0033-licencia-gpl-3-0-or-later.md)) | Nada |

## Frentes de trabajo

Quien empieza un frente lo anota aquí **en su primer parche** y solo edita su propia fila; así varias
personas o IAs pueden trabajar a la vez sin pisarse. Al terminar, la fila pasa a «Cerrado» con su walkthrough, sin anotar si el autor ya
aplicó los parches: eso consta en el historial de git y la fila se queda desfasada. La columna «Responsable» lleva la etiqueta de la IA (`Claude-D`, regla 8 de [AGENTS.md](../AGENTS.md)) o el
nombre de la persona que tomó el frente, así que esta tabla también es el registro de quién hizo qué. Las filas
anteriores al 2026-11-29 llevan solo el nombre de la IA (Claude, Gemini o Codex): no se pueden atribuir a una
instancia y no se reescriben. Un frente que se deja a medias pasa a «Pausado (etiqueta)» con lo hecho y lo que falta.

Esta tabla lleva los frentes abiertos y los 10 últimos cerrados, para ver qué archivos tocó cada quien hace poco. Al
anotar una fila «Cerrado» nueva, las más antiguas pasan enteras, con su orden, a
[frentes-hechos.md](frentes-hechos.md) en el mismo parche (regla 11 de [AGENTS.md](../AGENTS.md)).


| Frente | Estado | Crates y archivos que toca | Responsable |
|--------|--------|----------------------------|-------------|
| Documentación: pasar a «Cerrado» los pendientes que el autor probó el 2026-12-19 (P117, P118, P122, P124, P128 a P130, P132 y P133) y renumerar el P134 repetido de `docs/pendientes-hechos.md`, a petición del autor | En curso | `docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md`, WT-0.10.1_23 | Claude-D |
| Chat (F3) e interfaz (F9): implementar el [diseño 031](designs/031-mensajes-periodicos.md) (P137): `ChatTimer` y sus reglas, `[[chat.timers]]` en `settings.toml`, el envío periódico en el engine y la pantalla «Temporizadores», a petición del autor | Pausado (Claude-C): hechos los parches 0001 a 0004 (reglas, almacenamiento y engine, [WT-0.10.1_22](walkthroughs/WT-0.10.1_22.md)); falta la pantalla «Temporizadores» (parche 4 del plan) y compilar `syon-engine`, que no se pudo aquí | `syon-app` (`timers.rs`, `settings.rs`, `lib.rs`), `syon-storage-toml` (`format.rs`), `syon-engine` (`timers.rs`, `engine.rs`, `commands.rs`, `lib.rs`), `syon-ui` (`views/timers.rs`, `views/mod.rs`, `router.rs`, `shell.rs`, `bridge.rs`, `models.rs`), `assets/i18n/es/timers.ftl`, `docs/designs/031-mensajes-periodicos.md`, `docs/designs/README.md`, `docs/estado.md`, WT-0.10.1_22 (reservado) | Claude-C |
| Chat (F3) e interfaz (F9): registrar la decisión del autor sobre el diseño 031 (los temporizadores solo envían cada cierto tiempo a las plataformas elegidas, sin categoría ni título) y ajustar el diseño 030, a petición del autor | Cerrado ([WT-0.10.1_21](walkthroughs/WT-0.10.1_21.md)); quedan P136 (importador) y P137 (temporizadores) | `docs/designs/030-importar-configuracion-de-minikick.md`, `docs/designs/031-mensajes-periodicos.md`, `docs/designs/README.md`, `docs/estado.md`, `docs/pendientes-hechos.md`, WT-0.10.1_21 (reservado) | Claude-B |
| Interfaz (F9) y chat (F3): registrar la decisión del autor sobre el diseño 030 (importar solo recompensas, comandos y temporizadores) y proponer el diseño 031, mensajes periódicos, que la importación necesita, a petición del autor | Cerrado ([WT-0.10.1_20](walkthroughs/WT-0.10.1_20.md)); falta que el autor acepte o corrija el diseño 031 (P135) | `docs/designs/030-importar-configuracion-de-minikick.md`, `docs/designs/031-mensajes-periodicos.md` (nuevo), `docs/designs/README.md`, `docs/estado.md`, `docs/pendientes-hechos.md`, WT-0.10.1_20 (reservado) | Claude-B |
| Interfaz (F9): diseño 030 para importar la configuración de MiniKick (recompensas, comandos, ajustes de voz, música y chat, playlists y widgets) desde su archivo de respaldo, a petición del autor | Cerrado ([WT-0.10.1_19](walkthroughs/WT-0.10.1_19.md)); falta que el autor acepte o corrija el diseño (P134) | `docs/designs/030-importar-configuracion-de-minikick.md` (nuevo), `docs/designs/README.md`, `docs/estado.md`, WT-0.10.1_19 (reservado) | Claude-B |
| Herramientas: limpiar `xtask` (eliminar `json.rs`, pasar `arch_check` a `serde_json`, actualizar `release.yml` en `sync_sherpa`, SHA-256 en streaming y arreglos en `docs_check`, `tts_bundle`, `package`, `notices` y `main`) y mostrar los fallos de `stdout` cuando falla `cargo test` en `verify`, a petición del autor | Cerrado ([WT-0.10.1_18](walkthroughs/WT-0.10.1_18.md)) | `xtask/src/` (`arch_check.rs`, `docs_check.rs`, `json.rs` eliminado, `main.rs`, `notices.rs`, `package.rs`, `sync_sherpa.rs`, `tts_bundle.rs`, `verify.rs`), `docs/estado.md`, `docs/frentes-hechos.md`, WT-0.10.1_18 | Gemini-C |
| Interfaz (F9): botón «Reportar» en cada línea del Registro, que abre Reportes con esa línea incluida (P131), a petición del autor | Cerrado ([WT-0.10.1_17](walkthroughs/WT-0.10.1_17.md)) | `syon-ui` (`views/logs.rs`, `views/reports.rs`, `shell.rs`), `assets/i18n/es/logs.ftl`, `assets/i18n/es/reports.ftl`, WT-0.10.1_17 | Claude-C |
| Documentación: cerrar P41 (paquete de voz de Windows) y corregir lo que decía de `bundle-tts`, a petición del autor | Cerrado ([WT-0.10.1_16](walkthroughs/WT-0.10.1_16.md)) | `docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md`, WT-0.10.1_16 | Claude-D |
| Distribución (F10): firmar `SHA256SUMS` con minisign en el workflow de release en vez de a mano (cambia D4 del diseño 020), a petición del autor | Cerrado ([WT-0.10.1_15](walkthroughs/WT-0.10.1_15.md)); falta configurar los secretos y probar un release real (P133) | `.github/workflows/release.yml`, `docs/designs/020-distribucion.md`, `docs/adr/` (0054, 0058, README), `docs/desarrollo.md`, `docs/releases/README.md`, WT-0.10.1_15 | Claude-C |
| Interfaz (F9): enviar los reportes (P127): adaptador `syon-report-http` del puerto `ReportSink` hacia la función de Netlify de syonbot.netlify.app, conectarlo en `Engine::start_reports` y en el binario con la clave incrustada `SYON_REPORT_KEY` ([ADR-0018](adr/0018-credenciales-de-aplicacion-incrustadas.md)), a petición del autor | Cerrado ([WT-0.10.1_14](walkthroughs/WT-0.10.1_14.md)); falta el botón «Reportar» del Registro (P131) y probar el envío real (P132) | `syon-report-http` (nuevo), `syon-engine` (`engine.rs`, `Cargo.toml`), `syon` (`credentials.rs`, `commands.rs`, `build.rs`), `xtask/src/arch_check.rs`, `Cargo.toml` y `Cargo.lock`, `.github/workflows/release.yml`, `AGENTS.md`, `docs/deps.md`, `docs/desarrollo.md`, `docs/pendientes-hechos.md`, WT-0.10.1_14 (reservado) | Claude-B |
| Herramientas (F10): `cargo xtask verify --notify` avisa con una notificación del sistema al terminar, a petición del autor | Cerrado ([WT-0.10.1_13](walkthroughs/WT-0.10.1_13.md)); falta compilar y probarlo en Windows (P130) | `xtask` (`notify.rs`, `verify.rs`, `main.rs`), `.zed/tasks.json`, `AGENTS.md`, WT-0.10.1_13 | Claude-C |
| Interfaz (F9): pantalla de Reportes (partes 3 y 5 del [diseño 019](designs/019-registro-y-reportes.md)): modelo y puerto `ReportSink`, `.zip` con el registro y capturas reducidas, y la pantalla con «Enviar» tras revisar y «Guardar .zip»; el adaptador de envío y la función de Netlify quedan para otro frente, a petición del autor | Cerrado ([WT-0.10.1_11](walkthroughs/WT-0.10.1_11.md)); falta compilar y probar (P128); el envío y el botón «Reportar» van en P127 | `syon-app` (`report.rs`, `lib.rs`), `syon-engine` (`reports.rs`, `report_pack.rs`, `engine.rs`, `lib.rs`, `Cargo.toml`), `syon-ui` (`bridge.rs`, `router.rs`, `shell.rs`, `views/reports.rs`, `views/mod.rs`), `assets/i18n/es/reports.ftl` y `nav.ftl`, `Cargo.toml` y `Cargo.lock` (zip e image), `docs/deps.md`, ADR-0056, `docs/walkthroughs/WT-0.10.1_11.md` (reservado) | Claude-B |

## Pendientes por tomar

Lista de trabajo abierto que cualquier IA o persona puede tomar sin que le den instrucciones. **Aquí solo hay
pendientes abiertos**; los hechos están en [pendientes-hechos.md](pendientes-hechos.md). Estados: **Libre** (nadie lo
tomó), **En curso**, **Pausado** (alguien empezó y paró: la fila dice qué falta), **Bloqueado** (espera una decisión o
a otro pendiente) y **Autor** (solo lo puede hacer el autor). Quien toma un pendiente cambia su estado a «En curso» y
escribe su etiqueta en «IA o persona» **en su primer parche**, además de anotar su frente en la tabla de arriba; al
terminar mueve la fila entera a `docs/pendientes-hechos.md` con el estado «Cerrado» y su walkthrough; si queda un resto,
lo abre aquí como pendiente nuevo en vez de dejar la fila a medias. Los pendientes nuevos que descubra se añaden aquí
con su estado, sin borrar los de otros. Un
diseño nuevo toma el siguiente número libre de `docs/designs/`, que se anota en la fila.

| Id | Pendiente | Estado | IA o persona | Dónde mirar |
|----|-----------|--------|--------------|-------------|
| P65 | Interfaz (F9): ejecutar los parches 5 a 13 del plan del diseño 016 (chat con filtro por plataforma, la pantalla de conexiones —hecha en [WT-0.9.0_100](walkthroughs/WT-0.9.0_100.md); su parte del engine, P11, es P71—, ajustes, recompensas con P38, música, voz y webhooks, overlays, temas e i18n y cierre; el puente y los modelos son P70, hechos) | Parcial: ya hay chat, comandos, recompensas, widgets, música, voz, webhooks, temas e i18n; falta el cierre | | [Diseño 016](designs/016-interfaz-gpui-kit.md), sección 7 |
| P67 | Voz (F4): decidir si la carga del modelo de Supertonic-3 sale del arranque (con el disco frío tardó unos 20 s) | Autor | Autor | Medir el arranque con y sin la carga adelantada; si se decide moverla, es un parche de `syon-engine` o `syon-tts-supertonic` |
| P72 | Interfaz (F9): la puerta de decisión del spike del diseño 016 (sección 6). El autor ya vio sin tirones la lista con 10 000 mensajes y las ráfagas, y los acentos del campo de texto; le falta mirar en Windows pegar, mover el cursor, seleccionar y deshacer, **Enviar**, el botón de overlays y el tamaño de `cargo build --release -p syon`, con el guion de [WT-0.9.0_05](walkthroughs/WT-0.9.0_05.md), y elige seguir con GPUI Kit o un respaldo del ADR-0005. Ubuntu con X11 y Wayland, sin probar. Si falla un criterio crítico (1, 2, 3 o 6), no se escriben más pantallas | Autor | Autor | [Diseño 016](designs/016-interfaz-gpui-kit.md), sección 6 |
| P97 | Música (F7): pasos 3 y 4 de la opción B de P66: (3) sesión por cookies y cliente `WEB_REMIX` (256 kbps con Premium); (4) PO token con un minter, que necesita un webview (D5, opción C, F9). El paso 2 (solver de yt-dlp/ejs y TV Samsung) está hecho en [WT-0.7.0_15](walkthroughs/WT-0.7.0_15.md); cada paso solo si el anterior no basta, según el registro nuevo de P66 | Bloqueado: no hace falta mientras la música suene (verificado el 2026-12-13) | | [ADR-0046](adr/0046-solver-de-yt-dlp-ejs.md) y diseño 011, D5 |
| P116 | Distribución (F10): Twitch como cliente público con PKCE, sin `client_secret` en el instalador | Bloqueado: falta que el autor acepte el diseño y registre la aplicación «Public» | — | [Diseño 028](designs/028-twitch-como-cliente-publico.md) |
| P117 | Distribución (F10): comprobar en pantalla el aviso al abrir y el interruptor «Buscar actualizaciones al abrir» (el flujo de **Actualizar** ya se probó de la 0.10.0 a la 0.10.1) | En curso | Claude-D | [Guía](desarrollo.md#publicar-una-versión), [P114](#pendientes-por-tomar) |
| P118 | Kick (F10): al desconectar la cuenta, comprobar que la sesión queda revocada: desconectar y volver a conectar pide el navegador, y el token anterior ya no sirve | En curso | Claude-D | [Diseño 016](designs/016-interfaz-gpui-kit.md), [WT-0.10.0_11](walkthroughs/WT-0.10.0_11.md) |
| P119 | Kick (F10): aceptar o rechazar los canjes de recompensas con la API oficial (`/channels/rewards/redemptions`), por ejemplo completarlos al sonar la alerta y rechazarlos si falla, para devolver los puntos | Libre | — | [Changelog de Kick, 15/01/2026](https://docs.kick.com/changelog) |
| P121 | Distribución (F10): ver en pantalla el botón de la esquina y los avisos de P120 (hace falta una versión publicada con ellos y otra mayor) | Libre | Autor | [WT-0.10.1_01](walkthroughs/WT-0.10.1_01.md) |
| P122 | Distribución (F10): probar el instalador al actualizar a mano sobre una versión instalada: debe saltar la bienvenida, la licencia, la carpeta y las tareas, y mostrar solo el avance. Se cambió `syon.iss` sin poder compilar Inno Setup | En curso | Claude-D | [packaging/windows](../packaging/windows/README.md) |
| P124 | Interfaz (F9): compilar y ver «Acerca de»: notas con formato, colaboradores con imagen, los dos interruptores y la instalación automática al abrir (con una versión publicada mayor). No se compiló ni se vio en pantalla | En curso | Claude-D | [WT-0.10.1_06](walkthroughs/WT-0.10.1_06.md) |
| P125 | Distribución (F10): canal de versiones Estable/Beta en «Acerca de»: versiones con sufijo (`0.11.0-beta.1`), listar releases en vez de pedir solo el último y un selector | Libre | — | [Diseño 029](designs/029-acerca-de-y-actualizaciones.md), D5 |
| P126 | Interfaz (F9): compilar `syon-ui` y probar el menú de bienvenida: `cargo fmt`, `clippy -p syon-ui`, `cargo test -p syon-ui -p syon-engine`; con `[ui] onboarding_done` ausente o en `false` debe salir encima de la ventana (tema al elegirlo, «Conectar» abre el diálogo de la plataforma por encima, objetivos, «Ir a…» abre la pantalla y cierra, «Omitir» guarda y cierra) y «Ajustes > General > Bienvenida > Ver ahora» debe volver a mostrarlo | Libre | — |
| P128 | Interfaz (F9): compilar y probar la pantalla de Reportes: `cargo fmt`, `clippy -p syon-app -p syon-engine -p syon-ui`, `cargo test -p syon-app -p syon-engine -p syon-ui`, `docs-check`, `arch-check`, `deny` y `machete`; ver «Reportes» en la barra lateral, guardar un `.zip` con y sin capturas y comprobar que «Enviar» sale deshabilitado con su aviso. Nada se compiló ni se vio en pantalla | En curso | Claude-D | [WT-0.10.1_11](walkthroughs/WT-0.10.1_11.md), [ADR-0056](adr/0056-zip-e-image-para-los-reportes.md) |
| P129 | Interfaz (F9): probar las notificaciones en la app (`syon-ui` ya compila y `cargo test -p syon-ui` pasó el 2026-12-19, salvo dos pruebas del router que corrige WT-0.10.1_13): en la app, «Notificaciones» (barra lateral, grupo Aplicación) debe listar los avisos del más nuevo al más antiguo, «Quitar» borra uno, «Vaciar todas» borra todos y se desactiva sin avisos, y un aviso nuevo aparece sin salir de la pantalla; el icono usa `IconName::Bell` y los colores de aviso `theme.success` y `theme.warning` | En curso | Claude-D | [WT-0.10.1_12](walkthroughs/WT-0.10.1_12.md) |
| P130 | Herramientas (F10): probar `cargo xtask verify --notify` en Windows (MSYS2/UCRT64): `cargo clippy -p xtask -- -D warnings`, `cargo test -p xtask`; con `--notify` debe salir un aviso de Windows al terminar `verify`, tanto si pasa («verify terminó bien en …») como si falla; sin la opción no debe salir nada; la tarea «xtask verify (con aviso al terminar)» de Zed hace lo mismo. Si no sale, revisar el modo «No molestar» y la salida de `powershell -NoProfile -Command` | En curso | Claude-D | [WT-0.10.1_13](walkthroughs/WT-0.10.1_13.md) |
| P132 | Interfaz (F9): probar el envío real de reportes: definir `SYON_REPORT_KEY` al compilar (y como secreto del repositorio para la CI), abrir la pantalla de Reportes, enviar uno con registro y capturas y ver que llega a Discord; sin clave, «Enviar» debe salir deshabilitado. Subir en la función de Netlify `MAX_DESCRIPTION` a 4 000 y `MAX_CONTACT` a 240. Nada se compiló ni se probó contra la función desde SYON | En curso | Claude-D | [WT-0.10.1_14](walkthroughs/WT-0.10.1_14.md), [ADR-0057](adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md) |
| P133 | Distribución (F10): poner `MINISIGN_SECRET_KEY` y `MINISIGN_PASSWORD` como secretos del entorno `release` (comandos en `docs/desarrollo.md`, con la misma clave de siempre) y, en el primer release real, comprobar que el borrador trae `SHA256SUMS.minisig`, que «Acerca de» acepta la actualización y que el entorno `release` pide tu aprobación si le pusiste revisor | En curso | Claude-D | [WT-0.10.1_15](walkthroughs/WT-0.10.1_15.md) |
| P136 | Interfaz (F9): implementar el [diseño 030](designs/030-importar-configuracion-de-minikick.md) (aceptado): lector `syon-import-minikick`, vista previa y aplicación, `syon import minikick` y la sección de Ajustes, para recompensas, comandos propios y comandos integrados | Libre | — | [Diseño 030](designs/030-importar-configuracion-de-minikick.md) |
| P137 | Chat (F3) e interfaz (F9): implementar el diseño 031 (mensajes periódicos) y, con él, la categoría de temporizadores del importador | Pausado | Claude-C | [Diseño 031](designs/031-mensajes-periodicos.md) |

## Pendiente de decidir o verificar

- Contraste en vivo con la aplicación real, a cargo del autor: el 2026-11-28 quedaron verificados la renovación
  de sesión, la conexión, el chat, el envío y los comandos en ambas plataformas, y el coste de EventSub
  ([suscripciones](architecture/suscripciones.md)); más tarde, los canjes de recompensas en ambas. El
  2026-11-29 se vieron los seguidores de Twitch y de Kick y se hizo el inicio de sesión desde cero con
  navegador en las dos. El autor dio F2 por cerrada el 2026-11-29 y el 2026-12-17 indicó que no hace falta comprobar suscripciones, regalos ni raids (P7).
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
6. Al terminar cada paso actualiza docs/estado.md: tu pendiente pasa a «Cerrado» con su walkthrough firmado y su fila se mueve entera a docs/pendientes-hechos.md (sección «Firma») y añades a la tabla los pendientes nuevos que descubras, con su estado y sin borrar los de otras IAs. Si queda un resto, ábrelo como pendiente nuevo en vez de dejar tu fila a medias.
7. En tu mensaje final lista los parches y el hash base, las comprobaciones que pasaron con el número de pruebas, las que no pudiste ejecutar, las desviaciones del diseño y los cambios necesarios en otros crates. Si algo queda a medias, pon tu fila en «Pausado» con lo que falta y termina con un prompt de traspaso para la siguiente IA.
```
