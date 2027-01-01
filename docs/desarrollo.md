# Guía de desarrollo

Cómo preparar el entorno, ejecutar, evaluar y desplegar SYON. Las reglas para cambiar el repositorio (arquitectura,
estilo, entregas y trabajo entre varias IAs) están en [AGENTS.md](../AGENTS.md); el estado del trabajo, en
[estado.md](estado.md).

## Herramientas

| Herramienta | Para qué | Cuándo hace falta |
|---|---|---|
| Git | Código y parches (`git format-patch`, `git am`) | Siempre |
| `rustup` con Rust 1.100.1 | Compilar; `rust-toolchain.toml` fija la versión, `rustfmt`, `clippy` y `rust-analyzer` | Siempre |
| Compilador de C | SQLite se compila con el proyecto. Windows: Build Tools de Visual Studio con «Desarrollo para el escritorio con C++». Linux: `build-essential` | Siempre |
| [`cargo-nextest`](https://nexte.st/) 0.9.154 | Ejecutar las pruebas con límite de tiempo: `cargo install cargo-nextest --version 0.9.154 --locked` | Para `cargo xtask verify` |
| [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) | Licencias, avisos de seguridad y origen de las dependencias | Al tocar dependencias |
| [`cargo-machete`](https://github.com/bnjbvr/cargo-machete) | Dependencias sin usar | Al tocar dependencias o quitar `use` |
| [`cargo-sweep`](https://github.com/holmgr/cargo-sweep) | `cargo xtask sweep` borra lo compilado hace más de 3 días | Opcional |
| [Inno Setup 6](https://jrsoftware.org/isinfo.php) | Construir el instalador de Windows | Solo para empaquetar |
| OBS Studio | Ver los overlays como fuente de navegador | Al probar overlays |

## Preparar el entorno

```sh
git clone https://github.com/Andro2k/syon.git
cd syon
rustup toolchain install
```

En Linux (Ubuntu), las bibliotecas de audio e interfaz, las mismas que instala la CI:

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev libvulkan-dev
```

### sherpa-onnx

La voz local enlaza `sherpa-onnx` de forma dinámica. Sin configurar nada, su script de compilación descarga las
bibliotecas, así que la primera compilación necesita red. Para usar una copia propia (obligatorio para
`cargo xtask package`), define `SHERPA_ONNX_LIB_DIR` con la carpeta de las bibliotecas. La versión es la que fija
`Cargo.toml`.

## Ejecutar

```sh
cargo run -p syon -- ui       # interfaz gráfica
cargo run -p syon -- run      # consola (también sin argumentos)
cargo run -p syon -- --help   # todos los comandos
```

Las credenciales de las plataformas se pasan por variables de entorno (ver el [README](../README.md#credenciales)).
SYON no carga archivos `.env`.

Todo se guarda en `~/.SYON` (`%USERPROFILE%\.SYON` en Windows): `config/settings.toml`, `data/`, `cache/` y
`logs/syon.log`. La consola muestra `warn`; el archivo sigue `[logging].level`, que la variable `SYON_LOG` reemplaza:

```sh
SYON_LOG=debug cargo run -p syon -- run
```

En PowerShell: `$env:SYON_LOG = "debug"`.

## Evaluar

### Mientras trabajas

Las comprobaciones acotadas a lo que tocaste están en [AGENTS.md](../AGENTS.md#comprobaciones).

### Antes de integrar

```sh
cargo xtask verify
cargo deny --manifest-path Cargo.toml --all-features --log-level warn check
cargo machete .
```

`verify` ejecuta `fmt`, `clippy` y las pruebas del workspace, `docs-check` y `arch-check`; admite `--jobs N` si la
máquina se queda sin memoria. Según AGENTS.md lo ejecuta el autor o una persona, no una IA.

| Comprobación | Qué detecta |
|---|---|
| `docs-check` | Enlaces rotos, ADR fuera del índice, crates sin README y números, títulos o `P#` repetidos |
| `arch-check` | Dependencias que rompen la dirección `engine → adaptadores → app → domain` |
| `deny` | Licencias no admitidas, avisos de seguridad y fuentes desconocidas |
| `machete` | Dependencias declaradas y sin usar |

### Pruebas en vivo

Las pruebas automáticas no salen a internet ni oyen audio. Lo siguiente se comprueba a mano y se anota en
[estado.md](estado.md):

- Chat, envío, comandos y canjes en Kick y Twitch con una cuenta real.
- Overlays en OBS: `cargo run -p syon -- overlay urls` da las direcciones (llevan el token; no las publiques).
- Voz y música con un dispositivo de salida (`cargo run -p syon -- tts "hola"`).
- Interfaz en Windows y en Linux.

## Integración continua

| Workflow | Cuándo | Qué hace |
|---|---|---|
| [`ci.yml`](../.github/workflows/ci.yml) | PR y `master` | `cargo xtask verify` en Ubuntu y Windows si cambia algo más que documentación; `ci-ok` resume el resultado |
| [`docs.yml`](../.github/workflows/docs.yml) | PR y `master`, si cambia Markdown | `cargo xtask docs-check` |
| [`audit.yml`](../.github/workflows/audit.yml) | Cambios de Rust o dependencias, y cada lunes | `cargo deny` y `cargo machete` |
| [`release.yml`](../.github/workflows/release.yml) | Versión o notas nuevas en `master`, o a mano | Instalador de Windows |
| [`modelo-voz.yml`](../.github/workflows/modelo-voz.yml) | Etiqueta `modelo-voz-*` | Publica el modelo de voz |

## Desplegar

SYON se distribuye como instalador de Windows ([diseño 020](designs/020-distribucion.md)).

### Preparar una vez

1. En GitHub, *Settings → Secrets and variables → Actions*, define `SYON_KICK_CLIENT_ID`,
   `SYON_KICK_CLIENT_SECRET`, `SYON_TWITCH_CLIENT_ID`, `SYON_TWITCH_CLIENT_SECRET`, para `!gif`,
   `SYON_GIPHY_API_KEY` y, para enviar reportes desde la app, `SYON_REPORT_KEY` (la misma clave que la variable del mismo
   nombre de la función de Netlify; [ADR-0057](adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md)). Sin esa
   clave la pantalla de Reportes solo ofrece guardar el `.zip`.
2. Para que el release salga firmado ([ADR-0058](adr/0058-firmar-sha256sums-en-github-actions.md)), guarda tu clave de
   minisign como secretos del entorno `release` (*Settings → Environments → New environment*; en «Required reviewers»
   puedes ponerte a ti para aprobar cada firma). Tiene que ser la clave de siempre: la pública está en `syon-update-github`.

   ```powershell
   Get-Content $HOME\.minisign\minisign.key -Raw | gh secret set MINISIGN_SECRET_KEY --env release
   gh secret set MINISIGN_PASSWORD --env release
   ```

   Sin `MINISIGN_SECRET_KEY` el workflow avisa y deja el borrador sin firma; se firma a mano (paso 5 de «Publicar una versión»).
3. Publica el modelo de voz con la etiqueta `modelo-voz-<modelo>` del
   [manifiesto](tts-package-manifest.example.json). Antes hay que cerrar P50 (licencia de los pesos). Sin ese release,
   el instalador instala SYON sin voz.

### Publicar una versión

1. Comprueba los bloqueos abiertos en [estado.md](estado.md) (instalador sin probar y licencias).
2. Sube `version` en `Cargo.toml` y actualiza `Cargo.lock` con `cargo check --workspace`.
3. Escribe las notas en `docs/releases/vX.Y.Z.md`.
4. Integra en `master`. `release.yml` compila, firma `SHA256SUMS` con tu clave y deja el release `SYON VX.Y.Z` en
   borrador con `SHA256SUMS.minisig` adjunto.
5. Comprueba que el borrador trae `SHA256SUMS.minisig`. Si el workflow avisó de que faltaba el secreto, fírmalo a mano:
   descarga `SHA256SUMS` del borrador en una carpeta vacía (o con `--clobber`, para no firmar uno viejo), fírmalo con tu
   clave Ed25519 y adjunta `SHA256SUMS.minisig`:

   ```powershell
   gh release download vX.Y.Z -p SHA256SUMS --clobber
   minisign -S -s $HOME\.minisign\minisign.key -m SHA256SUMS
   gh release upload vX.Y.Z SHA256SUMS.minisig
   ```

   No uses `-E` junto con `-s`: `minisign` 2 lo rechaza. `-E` solo vale al crear la clave (`-G -E`).

   Sin ese archivo, SYON rechaza la actualización.
6. Prueba el instalador en un Windows limpio y pulsa **Publish release**.

Para obtener un instalador sin publicar: *Actions → release → Run workflow*.

### Empaquetar en tu equipo

```text
cargo build --release -p syon --locked
cargo xtask package
```

Necesita `SHERPA_ONNX_LIB_DIR`. `VC_REDIST` añade el runtime de Visual C++ e `ISCC` indica otra ruta del compilador de
Inno Setup. El resultado y `SHA256SUMS` quedan en `target/dist/installer`. El instalador no está firmado. Más detalle
en [packaging/windows](../packaging/windows/README.md).

## Problemas frecuentes

- **Falla el enlace o las pruebas no encuentran `sherpa-onnx-c-api` u `onnxruntime`:** define `SHERPA_ONNX_LIB_DIR`
  y añade esa carpeta a `PATH` (Windows) o `LD_LIBRARY_PATH` (Linux).
- **Faltan paquetes de `alsa`, `xkbcommon` o `fontconfig`:** instala las bibliotecas de Linux de arriba.
- **El disco se llena:** cada `target` completo ocupa varios GB; usa `cargo xtask sweep` o `cargo clean`.
- **No se activa ninguna plataforma:** revisa `settings.toml` y `logs/syon.log`.
