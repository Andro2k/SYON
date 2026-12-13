<h1 align="center">
  <img src=".github/images/Logo horizontal - Light.png" alt="SYON" width="440">
</h1>

<p align="center">
  <a href="https://github.com/Andro2k/syon/actions/workflows/ci.yml"><img src="https://github.com/Andro2k/syon/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://syonbot.netlify.app"><img src="https://api.netlify.com/api/v1/badges/7c720036-9165-4ec9-90c6-a6c8585f0d25/deploy-status" alt="Netlify Status"></a>
  <img src="https://img.shields.io/badge/Rust-1.100.1-dea584?logo=rust&logoColor=white" alt="Rust 1.100.1">
  <img src="https://img.shields.io/badge/plataformas-Kick%20%7C%20Twitch-6b46c1" alt="Kick y Twitch">
</p>

<p align="center">
  <a href="docs/estado.md">Estado</a> ·
  <a href="docs/roadmap.md">Roadmap</a> ·
  <a href="docs/00-vision.md">Visión</a> ·
  <a href="docs/adr/README.md">ADR</a> ·
  <a href="AGENTS.md">Reglas del repositorio</a>
</p>

<p align="center">
    <a href='https://ko-fi.com/R6R115RP40' target='_blank'><img height='36' style='border:0px;height:36px;' src='https://storage.ko-fi.com/cdn/kofi6.png?v=6' border='0' alt='Buy Me a Coffee at ko-fi.com' /></a>
</p>

Aplicación de escritorio para streamers escrita en Rust: vincula plataformas
de streaming y reacciona a su chat y eventos con comandos, recompensas, voz,
música y overlays. Es la reconstrucción de MiniKick.

Estado: F0, F1 y F2 (Kick y Twitch) cerradas; F3 (chat, comandos y antispam)
implementada y probada en vivo; F4 (TTS) implementada, pendiente solo de su contraste
de voz real en Windows y Linux. El detalle y los pendientes
están en [docs/estado.md](docs/estado.md). El listener inicial de Kick se migró a
[`syon-platform-kick`](crates/syon-platform-kick/README.md) ([WT-0.1.0_01](docs/walkthroughs/WT-0.1.0_01.md)).

## Probar desde la consola

### Requisitos

- Rust y Cargo 1.100.1. `rustup` instala la versión indicada por `rust-toolchain.toml` con
  `rustup toolchain install`.
- En Linux, las bibliotecas de desarrollo de ALSA y `pkg-config`, que necesita el adaptador de audio:
  `sudo apt-get install build-essential pkg-config libasound2-dev` (en Ubuntu, ejecuta antes
  `sudo apt-get update` si no encuentra el paquete).
- Windows no necesita paquetes nativos adicionales para compilar.

Clona el repositorio y ejecuta el binario del workspace:

```sh
git clone https://github.com/Andro2k/syon.git
cd syon
cargo run -p syon -- --help
```

### Credenciales de desarrollo

Para iniciar sesión y enviar mensajes necesitas las credenciales OAuth de una aplicación de Kick o
Twitch. SYON no carga archivos `.env`: define las variables en la terminal desde la que ejecutarás
Cargo. Puedes usar tus propias credenciales de desarrollo; no las escribas en `settings.toml`, en el
código ni en un archivo versionado.

PowerShell:

```powershell
$env:SYON_KICK_CLIENT_ID = "tu-client-id"
$env:SYON_KICK_CLIENT_SECRET = "tu-client-secret"
# Para Twitch, define en su lugar SYON_TWITCH_CLIENT_ID y SYON_TWITCH_CLIENT_SECRET.
```

Bash (Linux o Git Bash):

```sh
export SYON_KICK_CLIENT_ID="tu-client-id"
export SYON_KICK_CLIENT_SECRET="tu-client-secret"
# Para Twitch, exporta SYON_TWITCH_CLIENT_ID y SYON_TWITCH_CLIENT_SECRET.
```

Las cuatro variables son `SYON_KICK_CLIENT_ID`, `SYON_KICK_CLIENT_SECRET`,
`SYON_TWITCH_CLIENT_ID` y `SYON_TWITCH_CLIENT_SECRET`. Pueden definirse antes de compilar o solo al
ejecutar: las variables presentes en el entorno tienen prioridad sobre las credenciales incrustadas.
Se necesita la pareja completa de la plataforma que se vaya a usar.

Para el comando `!gif` define `SYON_GIPHY_API_KEY` con una clave de
[developers.giphy.com](https://developers.giphy.com/). `SYON_GIPHY_RATING` (`g`, `pg` o `pg-13`) y
`SYON_GIPHY_MIN_ROLE` (`everyone`, `subscriber`, `vip`, `moderator` o `broadcaster`) son opcionales.

### Activar una plataforma

Crea `settings.toml` en la carpeta de configuración de SYON:

- Windows: `%USERPROFILE%\.SYON\config\settings.toml`
- Linux: `~/.SYON/config/settings.toml`

Para probar Kick, usa el nombre del canal (slug de la URL):

```toml
schema_version = 1

[kick]
enabled = true
channel = "tu_canal"
```

Para probar Twitch, habilítalo; SYON escuchará el canal de la cuenta que inicia sesión:

```toml
schema_version = 1

[twitch]
enabled = true
```

También puedes habilitar ambas secciones en el mismo archivo. Los ids `channel_id` y `chatroom_id`
de Kick son opcionales; si los especificas, incluye los dos y consulta [Ajustes de Kick](#ajustes-de-kick).

### Iniciar sesión y ejecutar

Desde la raíz del repositorio, inicia sesión en la plataforma que activaste. Se abrirá el flujo OAuth
en el navegador y los tokens quedarán en `~/.SYON/data/credentials.toml` (en Windows,
`%USERPROFILE%\.SYON\data\credentials.toml`):

```sh
cargo run -p syon -- login kick
# o
cargo run -p syon -- login twitch
```

**Permisos de los tokens.** En Linux y macOS SYON crea `credentials.toml` con permisos `0600`. En
Windows no los cambia: hereda los de la carpeta de tu perfil, que normalmente solo leen tu usuario,
SYSTEM y los administradores. Si compartes el equipo o cambiaste esos permisos, revisa quién tiene
acceso con `icacls "%USERPROFILE%\.SYON\data\credentials.toml"`: quien pueda leer ese archivo puede
usar tus tokens.

Arranca la app para ver los eventos del chat y del canal en la terminal; termina con Ctrl+C:

```sh
cargo run -p syon -- run
```

También puedes probar el envío escribiendo un mensaje y pulsando Enter. Sin prefijo se envía a todas
las plataformas con envío disponible; `@kick` o `@twitch` al inicio limita el destino, por ejemplo:

```text
@kick Hola, estoy probando SYON
```

Kick puede recibir eventos de forma anónima si no hay credenciales, pero no podrá enviar mensajes ni
responder a comandos. Twitch requiere credenciales y una sesión válida. Si el arranque indica que no
hay plataformas activadas, revisa `settings.toml`; el registro está en `~/.SYON/logs/syon.log`.

## Comprobaciones locales

`cargo xtask verify` ejecuta las comprobaciones del workspace con salida breve. Es el mismo comando que usa
la CI en Windows y Linux. Para revisar dependencias, instala `cargo-deny` y `cargo-machete` y ejecuta:

```sh
cargo deny --manifest-path Cargo.toml --all-features --log-level warn check
cargo machete .
```

La auditoría de dependencias se describe en [docs/deps.md](docs/deps.md). Las reglas de
arquitectura, estilo y entrega están en [AGENTS.md](AGENTS.md).

## Ajustes de Kick

En `~/.SYON/config/settings.toml`, la sección `[kick]` lleva el nombre del canal (`channel`, como en la URL)
y, opcionalmente, los dos ids juntos: `channel_id` y `chatroom_id` (uno solo no se usa). Con ellos la conexión
no depende de la consulta a Kick, que a veces responde 403. Ninguno es el id de usuario. Para verlos, abre
`https://kick.com/api/v2/channels/<canal>` en el navegador o con `curl`:

- `channel_id` es el campo `"id"` de nivel superior, el primero de la respuesta, **no** `user_id`.
- `chatroom_id` es `chatroom.id`.

Un `channel_id` equivocado no impide arrancar: el chat puede seguir funcionando, pero se pierden los eventos del
canal. Al arrancar, SYON pregunta una vez a Kick y, si los ids no coinciden, lo avisa en el registro
(`~/.SYON/logs/syon.log`) con el valor de los ajustes y el de Kick, sin corregirlos.

## Documentación

- [Visión](docs/00-vision.md)
- [Roadmap](docs/roadmap.md)
- [Estado actual y traspaso](docs/estado.md)
- [Paridad con MiniKick](docs/requirements/paridad.md)
- [Decisiones de arquitectura (ADR)](docs/adr/README.md)
- [Registro de dependencias](docs/deps.md)
- [Walkthroughs](docs/walkthroughs/)

## Descargas y firma de código

Los binarios oficiales para Windows estarán disponibles en [GitHub Releases](https://github.com/Andro2k/SYON/releases).

Free code signing on Windows provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).


## Licencia

SYON es software libre bajo la [GNU GPL v3.0 o posterior](LICENSE) ([ADR-0033](docs/adr/0033-licencia-gpl-3-0-or-later.md)).
Quien lo distribuya, también modificado, debe ofrecer el código fuente con la misma licencia.

---

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/images/SYON%20Logo%20-%20Light.png">
    <img src=".github/images/SYON%20Logo%20-%20Dark.png" alt="Símbolo de SYON" width="56">
  </picture>
</p>
