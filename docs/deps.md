# Registro de dependencias

Cada dependencia directa se anota aquí con su motivo, una alternativa y su
riesgo (ADR-0004). Se actualiza en el mismo parche que añade o quita la
dependencia.

## Workspace (raíz)

`xtask` y `syon-domain` usan solo la biblioteca estándar y `syon-app` solo depende de
`syon-domain`. `syon-engine` depende también de los adaptadores `syon-platform-kick` y `syon-platform-twitch` (arrancan su conector e inician sesión), `syon-storage-credentials` (guarda los tokens), `syon-storage-sqlite` (lee las asociaciones de recompensas) y `syon-tts-supertonic` y `syon-tts-rodio` (la voz, solo si `[tts] enabled` es verdadero; compilar el engine en Linux exige `libasound2-dev` por `rodio`); son crates del workspace y no suman dependencias externas. El binario `syon` depende además de `syon-app` y de `syon-storage-sqlite` (solo para `syon rewards`), también sin dependencias externas nuevas. Dependencias directas de `syon-engine` y de los adaptadores `syon-storage-toml`,
`syon-storage-credentials` y `syon-platform-kick` (este último reutiliza `toml` y `serde`, [ADR-0012](adr/0012-almacen-de-credenciales.md)). `syon-music-youtube` reutiliza `reqwest`, `serde_json`, `log` y `tokio` (con `time`; `macros`, `rt`, `net` e `io-util` solo en sus pruebas). `syon-tts-supertonic` suma `sherpa-onnx` ([ADR-0025](adr/0025-sherpa-onnx-integrado.md) y [ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md)), usa `serde_json` (para `GenerationConfig::extra`) y `tokio` con `rt`, `sync` y `time` (`macros` solo en sus pruebas). `syon-tts-rodio` suma `rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)) y usa `tokio` solo con `sync`. `syon-music-rodio` suma `rodio` con los códecs AAC e isomp4 de `symphonia` ([ADR-0031](adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md)) y también usa `tokio` solo con `sync`:

| Dependencia | Para qué | Alternativa | Riesgo |
|-------------|----------|-------------|--------|
| tokio 1 (`sync`; `syon-tts-supertonic` añade `rt` y `time` (y `macros` en sus pruebas); `syon-engine` añade `rt-multi-thread` y `time`; `syon-overlay-http` añade `net`, `rt`, `time`, `fs` e `io-util`; `syon`, el binario, añade `rt`, `signal`, `sync`, `time` y `macros`) | Canales acotados del bus ([ADR-0007](adr/0007-bus-de-eventos.md)) y runtime asíncrono del engine ([ADR-0011](adr/0011-runtime-asincrono-del-engine.md)) | flume, async-channel; smol | Bajo; `signal` suma `signal-hook-registry` y `errno` al `Cargo.lock` (Ctrl+C del binario) |
| log 0.4 | Fachada de registro ([ADR-0006](adr/0006-registro-de-diagnostico.md)) | tracing con su puente a `log` | Pre-1.0, pero estable de hecho |
| env_logger 0.11 (funciones por defecto) | Filtros por módulo, `SYON_LOG` y hora de las líneas, en `syon-engine` ([ADR-0006](adr/0006-registro-de-diagnostico.md)) | tracing con `tracing-subscriber` | Pre-1.0; con las funciones por defecto trae `jiff` 1.x, `regex`, `anstream` y `env_filter` (MIT o Apache-2.0, aceptadas por `deny.toml`) |
| jiff 1 (funciones por defecto) | Hora local con desplazamiento en las líneas del registro, en `syon-engine` ([ADR-0006](adr/0006-registro-de-diagnostico.md)); ya entraba por `env_logger` | `time` con `local-offset`; escribir la hora a mano con la API del sistema | Bajo; en Windows las funciones por defecto traen `jiff-tzdb`, `jiff-tzdb-platform` y `windows-link` (Unlicense o MIT, aceptadas por `deny.toml`) |
| toml 1 (`std`, `serde`, `parse`, `display`) | Leer y escribir `settings.toml` en `syon-storage-toml` ([ADR-0008](adr/0008-configuracion-toml.md)) | toml_edit, si hace falta conservar comentarios | Bajo; trae `winnow` y los crates `toml_*` y `serde_spanned` (MIT o Apache-2.0) |
| serde 1 (`derive`) | Serializar el formato del archivo; solo `syon-storage-toml` lo usa ([ADR-0008](adr/0008-configuracion-toml.md)) | Escribir el TOML a mano | Bajo; la derivación suma `syn`, `quote` y `proc-macro2` al tiempo de compilación |
| serde_json 1 | Lectura tolerante de los eventos de las plataformas, en los adaptadores `syon-platform-*` ([ADR-0013](adr/0013-json-tolerante-en-adaptadores.md)), los mensajes JSON de los overlays, en `syon-overlay-http`, y el idioma que se pide a Supertonic-3 (`GenerationConfig::extra`, un `HashMap<String, serde_json::Value>`), en `syon-tts-supertonic` ([ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md)) | Structs con `derive(Deserialize)`; simd-json | Bajo; trae `itoa`, `ryu` y `memchr` (MIT o Apache-2.0) |
| reqwest 0.12 (`json`, `rustls-tls`) | Cliente HTTP del OAuth de Kick y, después, de las APIs de las plataformas, en `syon-platform-*` ([ADR-0014](adr/0014-oauth-de-kick.md)), y de la fuente de música, en `syon-music-youtube` ([ADR-0029](adr/0029-cliente-propio-de-youtube-para-la-musica.md)) | ureq, hyper | Pre-1.0: actualizar con parche propio; trae `hyper`, `rustls` y `ring` |
| sha2 0.10 | Desafío PKCE S256 en `syon-platform-kick` ([ADR-0014](adr/0014-oauth-de-kick.md)) | — | Pre-1.0 |
| base64 0.22 | Codificación URL-safe sin relleno del PKCE y del `state` | — | Pre-1.0 |
| rand 0.9 | Bytes aleatorios del `verifier` y del `state`, y los 16 bytes del token de los overlays en `syon-engine` ([ADR-0026](adr/0026-servidor-de-overlays.md)) | — | Pre-1.0 |
| tokio-tungstenite 0.26 (`rustls-tls-webpki-roots`) | WebSocket del feed de Kick y, después, de EventSub de Twitch ([ADR-0015](adr/0015-conexion-al-feed-de-kick.md)) | async-tungstenite, fastwebsockets | Pre-1.0; comparte `rustls` con `reqwest` (solo `ring`) |
| futures-util 0.3 (`std`, `sink`) | `StreamExt` y `SinkExt` sobre el WebSocket y, en `syon-overlay-http`, el flujo que lee un medio por trozos | — | Pre-1.0 |
| rodio `=0.23.0` (`playback`, `hound`; sin funciones por defecto; `syon-music-rodio` añade `symphonia-aac` y `symphonia-isomp4`) | Reproducir el WAV de la voz en el dispositivo por defecto, en `syon-tts-rodio` ([ADR-0022](adr/0022-reproduccion-de-audio-con-rodio.md)), y el AAC en MP4 de la música desde memoria, en `syon-music-rodio` ([ADR-0031](adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md)) | `cpal` directo con `hound`; reproductor del sistema como proceso externo | 0.x, por eso va exacta; en Linux compilar exige `libasound2-dev` y `pkg-config` (ALSA), y el `Cargo.lock` suma unos 58 paquetes porque lista las plataformas que no se compilan aquí (macOS, Android y otras); los códecs de la música suman 14 paquetes más, seis de ellos `symphonia*` 0.5.5 con licencia MPL-2.0 (copyleft débil, permitida en `deny.toml` por el ADR-0031) |
| sherpa-onnx `=2.0.3` (`shared`; sin funciones por defecto) | Supertonic-3 dentro del proceso: `OfflineTts` sintetiza la voz local, solo en `syon-tts-supertonic` ([ADR-0025](adr/0025-sherpa-onnx-integrado.md), [ADR-0030](adr/0030-supertonic-3-sustituye-a-kokoro.md) y [diseño 012](designs/012-tts-supertonic-3.md)) | `sherpa-onnx-offline-tts` como proceso externo ([ADR-0021](adr/0021-motores-de-tts-como-procesos-externos.md)), Piper o las voces del sistema | Va exacta y enlaza bibliotecas nativas (`sherpa-onnx-c-api` y `onnxruntime`) en modo compartido, por el problema de rlib observado al compilar en Windows ([WT-0.6.0_04](walkthroughs/WT-0.6.0_04.md)): el paquete debe distribuirlas. El script de compilación de `sherpa-onnx-sys` las descarga de GitHub (trae `ureq`, `bzip2`, `tar` y `zip` en tiempo de compilación) salvo que se indique `SHERPA_ONNX_LIB_DIR`, que es lo que hace la CI con versión y SHA-256 fijados ([WT-0.6.0_07](walkthroughs/WT-0.6.0_07.md)); subir de versión obliga a cambiar `SHERPA_ONNX_VERSION` y las sumas de `ci.yml`. `cargo deny` pasa en verde en la CI |
| rusqlite `=0.42.0` (`bundled`; sin funciones por defecto) | Leer y escribir `rewards.sqlite3` con transacciones, solo en `syon-storage-sqlite` ([ADR-0023](adr/0023-almacen-sqlite-para-recompensas.md) y [ADR-0024](adr/0024-biblioteca-sqlite-para-recompensas.md)) | `sqlite` 0.37.3 (menos paquetes, pero transacciones y tipos a mano y mucha menos comunidad); SQLite como proceso externo | 0.x y publicada hace pocas semanas, por eso va exacta; `bundled` compila SQLite con un compilador de C (en Windows, MSVC), que ya usa el resto del árbol; además de `rusqlite` suma 4 paquetes externos al `Cargo.lock` (`libsqlite3-sys`, `fallible-iterator`, `fallible-streaming-iterator` y `vcpkg`; MIT o Apache-2.0). Sin sus funciones por defecto no entran `hashlink` ni `foldhash` (Zlib), que harían fallar `cargo deny`: activar la función `cache` es una decisión nueva |
| axum `=0.8.9` (`http1`, `query`, `tokio`, `ws`; sin funciones por defecto) | `Router` del servidor de overlays: páginas, medios y WebSocket, solo en `syon-overlay-http` ([ADR-0026](adr/0026-servidor-de-overlays.md) y [ADR-0027](adr/0027-dependencias-del-servidor-de-overlays.md)) | Parser HTTP y WebSocket a mano; `actix-web`, `warp` | Va exacta porque el servidor depende de sus límites de HTTP/1 y del WebSocket; suma `axum-core`, `matchit`, `mime`, `httpdate`, `serde_path_to_error` y su propia copia de `tokio-tungstenite`/`tungstenite` 0.29 al `Cargo.lock` |
| hyper `=1.9.0` (`http1`, `server`; sin funciones por defecto) | Conexión HTTP/1 con búfer máximo de 8 KiB, solo en `syon-overlay-http` | `axum::serve`, que no expone ese límite | Va exacta; sube de versión con las pruebas de red del servidor |
| hyper-util `=0.1.21` (`http1`, `server`, `service`, `tokio`; sin funciones por defecto) | Servir el `Router` con Hyper: E/S de Tokio, `TowerToHyperService` y plazo de lectura de cabeceras de 5 s, solo en `syon-overlay-http` | `axum::serve` | Pre-1.0, por eso va exacta |
| subtle `=2.6.1` (`std`; sin funciones por defecto) | Comparar en tiempo constante el token de los overlays, solo en `syon-overlay-http` | Comparar con `==` (no es de tiempo constante) | Bajo |
| ratatui 0.30 | Interfaz interactiva de terminal (paneles, barra de estado y menú `/` de comandos) exclusivamente en el binario `syon` ([ADR-0032](adr/0032-tui-interactiva-con-ratatui-y-crossterm.md)) | REPL plano sobre `stdin`/`stdout`; `rustyline` | Pre-1.0; licencia MIT, solo en el binario |
| crossterm 0.29 | Backend de terminal multiplataforma (modo raw, eventos de teclado y pantalla alternativa) para `ratatui`, exclusivamente en `syon` ([ADR-0032](adr/0032-tui-interactiva-con-ratatui-y-crossterm.md)) | `termion` (solo Unix) | Pre-1.0; licencia MIT, solo en el binario |

## prototypes/kick-console

| Dependencia | Para qué | Alternativa | Riesgo |
|-------------|----------|-------------|--------|
| anyhow 1 | Errores con contexto en el binario | thiserror, para errores tipados en librerías | Bajo |
| tokio 1 (`full`) | Runtime asíncrono, canales y temporizadores | smol | Bajo; `full` activa más funciones de las necesarias, afinar al migrar |
| reqwest 0.12 (`json`, `rustls-tls`) | Cliente HTTP de la API y del OAuth | ureq, hyper | Pre-1.0: actualizar con parche propio |
| serde 1 (`derive`) | Estructuras serializables | — | Bajo |
| serde_json 1 | JSON de eventos, API y tokens | — | Bajo |
| tokio-tungstenite 0.26 (`rustls-tls-webpki-roots`) | WebSocket del feed en tiempo real | fastwebsockets | Pre-1.0 |
| futures-util 0.3 | `SinkExt` y `StreamExt` sobre el socket | — | Pre-1.0 |
| uuid 1 (`v4`) | Identificadores de cliente | — | Bajo |
| chrono 0.4 (`clock`) | Hora de la salida por consola | jiff, time | RUSTSEC-2026-0543: sin mantenimiento; ignorado en `deny.toml` hasta migrar |
| dotenvy 0.15 | Carga del `.env` | — | Pre-1.0 |
| sha2 0.10 | Desafío PKCE S256 | — | Pre-1.0 |
| base64 0.22 | Codificación URL-safe del PKCE | — | Pre-1.0 |
| rand 0.9 | `state` y verificador aleatorios | — | Pre-1.0 |

## Auditoría

```text
cargo deny --manifest-path Cargo.toml check
cargo deny --manifest-path prototypes/kick-console/Cargo.toml check
cargo machete .
```

`cargo deny` revisa avisos de seguridad, licencias, versiones duplicadas y
fuentes (`deny.toml`); `cargo machete` detecta dependencias sin uso. Ambas
corren en CI.
