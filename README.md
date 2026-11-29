<h1 align="center">
  <img src=".github/images/Logo%20horizontal%20-%20Dark.png" alt="SYON" width="440">
</h1>

<p align="center">
  <a href="https://github.com/Andro2k/syon/actions/workflows/ci.yml"><img src="https://github.com/Andro2k/syon/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/Rust-1.91.1-dea584?logo=rust&logoColor=white" alt="Rust 1.91.1">
  <img src="https://img.shields.io/badge/plataformas-Kick%20%7C%20Twitch-6b46c1" alt="Kick y Twitch">
</p>

<p align="center">
  <a href="docs/estado.md">Estado</a> ·
  <a href="docs/roadmap.md">Roadmap</a> ·
  <a href="docs/00-vision.md">Visión</a> ·
  <a href="docs/adr/README.md">ADR</a> ·
  <a href="AGENTS.md">Reglas del repositorio</a>
</p>

Aplicación de escritorio para streamers escrita en Rust: vincula plataformas
de streaming y reacciona a su chat y eventos con comandos, recompensas, voz,
música y overlays. Es la reconstrucción de MiniKick.

Estado: F0 y F1 cerradas; F2 (Kick y Twitch) y F3 (chat, comandos y antispam)
implementadas y probadas en vivo; F4 (TTS) en curso. El detalle y los pendientes
están en [docs/estado.md](docs/estado.md). El prototipo de consola de Kick
vive en [prototypes/kick-console](prototypes/kick-console/README.md) y está
descrito en [WT-0.1.0_01](docs/walkthroughs/WT-0.1.0_01.md).

## Comprobaciones locales

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask docs-check
cargo xtask arch-check
```

`./validar.sh` las ejecuta juntas y resume cada una; las ligeras van en segundo plano. Necesita `bash`, y
`cargo-deny` y `cargo-machete` se omiten, con aviso, si no están instalados. No sustituye a la CI: no ejecuta
el formato, clippy ni las pruebas del prototipo `kick-console`.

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
(`~/.SYON/data/syon.log`) con el valor de los ajustes y el de Kick, sin corregirlos.

## Documentación

- [Visión](docs/00-vision.md)
- [Roadmap](docs/roadmap.md)
- [Estado actual y traspaso](docs/estado.md)
- [Paridad con MiniKick](docs/requirements/paridad.md)
- [Decisiones de arquitectura (ADR)](docs/adr/README.md)
- [Registro de dependencias](docs/deps.md)
- [Walkthroughs](docs/walkthroughs/)

---

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/images/SYON%20Logo%20-%20Light.png">
    <img src=".github/images/SYON%20Logo%20-%20Dark.png" alt="Símbolo de SYON" width="56">
  </picture>
</p>
