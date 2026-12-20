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

## Qué hace

- **Chat unificado** de Kick y Twitch, con envío, comandos, filtros y antispam.
- **Recompensas** de puntos que muestran imágenes, vídeos o sonidos en OBS.
- **Voz (TTS)** local con Supertonic-3 y, como alternativas, voces de Windows o de Edge (en línea).
- **Música** de YouTube pedida desde el chat, con cola y playlists.
- **Overlays** para OBS: alertas, chat, música y widgets.
- **Webhooks** salientes, también hacia Discord.

El proyecto está en desarrollo: la interfaz (F9) está cerrada y la distribución (F10) sigue en curso. El detalle está en
[docs/estado.md](docs/estado.md).

## Empezar desde el código

Necesitas Rust 1.100.1, un compilador de C y, en Linux, bibliotecas de audio y de interfaz. La lista completa está en
la [guía de desarrollo](docs/desarrollo.md#preparar-el-entorno).

```sh
git clone https://github.com/Andro2k/syon.git
cd syon
rustup toolchain install
cargo run -p syon -- ui
```

### Credenciales

Para iniciar sesión y enviar mensajes necesitas las credenciales OAuth de una aplicación de Kick o Twitch. Defínelas
en la terminal desde la que ejecutas Cargo; SYON no carga archivos `.env`. No las escribas en `settings.toml` ni en
archivos versionados.

```sh
export SYON_KICK_CLIENT_ID="tu-client-id"
export SYON_KICK_CLIENT_SECRET="tu-client-secret"
```

En PowerShell: `$env:SYON_KICK_CLIENT_ID = "tu-client-id"`. Para Twitch son `SYON_TWITCH_CLIENT_ID` y
`SYON_TWITCH_CLIENT_SECRET`. Hace falta la pareja completa. Las variables del entorno ganan a las incrustadas al
compilar.

`!gif` necesita `SYON_GIPHY_API_KEY` ([developers.giphy.com](https://developers.giphy.com/)); `SYON_GIPHY_RATING`
(`g`, `pg` o `pg-13`) y `SYON_GIPHY_MIN_ROLE` (`everyone`, `subscriber`, `vip`, `moderator` o `broadcaster`) son
opcionales.

### Conectar una plataforma

Puedes hacerlo desde **Ajustes → Conexiones** en la interfaz. Desde la consola, crea
`~/.SYON/config/settings.toml` (en Windows, `%USERPROFILE%\.SYON\config\settings.toml`):

```toml
schema_version = 1

[kick]
enabled = true
channel = "tu_canal"

[twitch]
enabled = true
```

Deja solo las secciones que vayas a usar. Kick necesita el nombre del canal (el de la URL); Twitch escucha el canal de
la cuenta que inicia sesión.

```sh
cargo run -p syon -- login kick     # o twitch
cargo run -p syon -- run
```

En la consola, escribe un mensaje y pulsa Enter para enviarlo; `@kick` o `@twitch` al inicio limita el destino. Kick
puede recibir eventos sin credenciales, pero no enviar mensajes.

Los tokens quedan en `~/.SYON/data/credentials.toml`. En Linux y macOS SYON lo crea con permisos `0600`; en Windows
hereda los de tu perfil. Quien pueda leer ese archivo puede usar tus tokens.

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

- [Guía de desarrollo](docs/desarrollo.md): herramientas, pruebas y despliegue
- [Reglas del repositorio](AGENTS.md)
- [Estado actual y traspaso](docs/estado.md)
- [Visión](docs/00-vision.md) y [roadmap](docs/roadmap.md)
- [Paridad con MiniKick](docs/requirements/paridad.md)
- [Diseños](docs/designs/README.md) y [decisiones de arquitectura](docs/adr/README.md)
- [Registro de dependencias](docs/deps.md)
- [Walkthroughs](docs/walkthroughs/)

## Descargas y firma de código

Los binarios oficiales para Windows estarán disponibles en [GitHub Releases](https://github.com/Andro2k/SYON/releases).

El instalador no está firmado, así que Windows puede mostrar un aviso de SmartScreen («Más información» → «Ejecutar de todas formas»).


## Aviso

SYON no está afiliado a ninguna plataforma. Antes de usarlo, lee el [aviso sobre las plataformas y los
datos](docs/aviso-legal.md).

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
