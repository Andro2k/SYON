# WT-0.4.2_18: decoración de los README

## Contexto

Encargo del autor: decorar un poco los README. El principal usa las imágenes de `.github/images` y los demás
explican con diagramas Mermaid las conexiones que existen. Base: `origin/master` en `895ff49`. Solo toca
documentación; el código no cambia.

## Qué se comprobó

- **Las conexiones de los diagramas salen del código, no del texto de los README:** los `Cargo.toml` de cada
  crate, los `impl` de cada puerto de `syon-app`, `Engine::start` y los `connector.rs` y `sender.rs` de las
  plataformas. Por ejemplo, `syon` solo depende de `syon-domain` y `syon-engine`, y el engine todavía no
  depende de los crates de TTS.
- **`docs-check` y los nombres de imagen:** los tres logos tienen espacios en el nombre. El comprobador corta
  el destino de `![]()` en el primer espacio y lo da por roto, así que el README usa etiquetas HTML
  (`<img>` y `<picture>`), que no revisa.

## Cambios

- **`README.md`:** cabecera centrada con `Logo horizontal - Dark.png`, insignias (CI, Rust 1.91.1 y
  plataformas), enlaces rápidos y, al pie, el símbolo con `SYON Logo - Light.png` en tema oscuro y
  `SYON Logo - Dark.png` en tema claro. El texto del README no cambia. `Icono App 1024.png` no se usa.
- **Núcleo:** `syon-domain` (modelo de tipos y grafo de dependencias de todo el workspace), `syon-app` (los siete
  puertos y quién los implementa), `syon-engine` (ajustes, bus, automatización de chat y emisores) y `syon`
  (comandos y consola).
- **Plataformas:** `syon-platform-kick` y `syon-platform-twitch`, cada uno con un diagrama de piezas y uno de
  secuencia (OAuth con PKCE en Kick, conexión a EventSub en Twitch).
- **Almacenes:** `syon-storage-toml` (ramas de `load` y `save`) y `syon-storage-credentials` (guardado atómico y
  permisos `0600`).
- **TTS:** `syon-tts-kokoro` y `syon-tts-rodio` comparten el diagrama del flujo de la voz; el trabajador del
  engine aparece discontinuo porque todavía no existe.
- **Prototipo y documentación:** `prototypes/kick-console` (a qué crates migra cada archivo) y los índices de
  `docs/adr` y `docs/designs` (ciclo de vida de los estados).
- **`docs/estado.md`:** solo mi fila de «Frentes de trabajo».

Los diagramas comparten una paleta: morado para el dominio, azul para los puertos, verde para los adaptadores,
naranja para el engine, gris para el binario y rojo para lo externo.

## Parches

- `0001-docs-estado-anotar-el-frente-de-la-decoraci-n-de-los.patch`
- `0002-docs-readme-decorar-el-README-principal-con-los-logo.patch`
- `0003-docs-readme-a-adir-diagramas-Mermaid-al-n-cleo-domai.patch`
- `0004-docs-readme-a-adir-diagramas-Mermaid-a-los-adaptador.patch`
- `0005-docs-readme-a-adir-diagramas-Mermaid-a-los-almacenes.patch`
- `0006-docs-readme-a-adir-el-diagrama-Mermaid-del-flujo-de-.patch`
- `0007-docs-readme-a-adir-diagramas-Mermaid-al-prototipo-y-.patch`
- `0008-docs-walkthrough-cerrar-la-decoraci-n-de-los-README.patch`

## Verificación ejecutada

- En un clon limpio de `origin/master`, `git am` de los parches sin `-3` y réplica en Python de
  `xtask docs-check` (enlaces relativos de `README.md`, `AGENTS.md` y `docs/`, índice de ADR y README de cada
  crate) después de cada parche: sin problemas.
- Sintaxis de los 17 diagramas Mermaid comprobada con `mermaid.parse` (mermaid 11): sin errores. No se
  renderizaron, así que el aspecto final en GitHub no está visto.
- **No se ejecutó** `./validar.sh` ni ninguna comprobación de Cargo (`fmt`, `clippy`, `test`, `xtask`, `deny`,
  `machete`): este entorno no tiene el toolchain de Rust. Al ser solo Markdown, ninguna toca los archivos
  cambiados salvo `cargo xtask docs-check`, cuya lógica se replicó a mano. Conviene correr `./validar.sh` antes
  de aplicar.

## Riesgos conocidos

- **Texto desfasado que los diagramas dejan a la vista** (no se corrigió, queda fuera de este encargo):
  - `syon-app/README.md` solo lista `EventSink` y `SettingsStore` en «Qué hace»; el crate ya define también
    `CredentialStore`, `PlatformConnector`, `ChatSender`, `TtsEngine` y `AudioPlayer`.
  - `syon-engine/README.md` dice que todavía no hay binario que llame a `Engine::start`, y ya existe `syon`.
  - `syon-platform-kick/README.md` y `syon-platform-twitch/README.md` dicen que no envían mensajes (F3), y ya
    tienen `KickChatSender` y `TwitchChatSender`; el de Twitch dice además que no está conectado al engine.
- **Dos puntos del diagrama caducan con el TTS:** la flecha discontinua del engine hacia los crates de TTS en
  `syon-domain` y el recuadro «pendiente» de `syon-tts-kokoro` y `syon-tts-rodio` deben cambiarse cuando llegue
  el parche 6 del diseño 006.
- Las insignias de CI, de Rust y de plataformas se piden a `github.com` y a `img.shields.io` al abrir el
  README; la de CI apunta a `ci.yml`, así que hay que cambiarla si el archivo cambia de nombre.
