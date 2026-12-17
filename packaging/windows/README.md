# Instalador de Windows

Diseño: [020](../../docs/designs/020-distribucion.md).

## Desde GitHub Actions

- **Probar:** *Actions → release → Run workflow* deja el instalador como artefacto.
- **Publicar:** subir a `master` la versión de `Cargo.toml` con sus [notas](../../docs/releases/README.md) crea el release
  en borrador; se publica a mano.
- **Modelo de voz (una sola vez):** la etiqueta `modelo-voz-supertonic-3-int8-2026-05-11` publica sus archivos.
  Antes hay que cerrar P50. Mientras ese release no exista, el instalador instala SYON sin voz.

Las credenciales de las plataformas se definen en *Settings → Secrets and variables → Actions* con los nombres
`SYON_KICK_CLIENT_ID`, `SYON_KICK_CLIENT_SECRET`, `SYON_TWITCH_CLIENT_ID`, `SYON_TWITCH_CLIENT_SECRET` y, para `!gif`, `SYON_GIPHY_API_KEY`.

## Desde el PC

Con Inno Setup 6 instalado y `SHERPA_ONNX_LIB_DIR` apuntando a las DLL de sherpa-onnx:

```text
cargo build --release -p syon --locked
cargo xtask package
```

`package` genera además `LICENCIAS-DE-TERCEROS.txt`, que se instala junto a `LICENSE.txt`.

El instalador y `SHA256SUMS` quedan en `target/dist/installer`. `VC_REDIST` añade las DLL del runtime de Visual C++ e
`ISCC` indica otra ruta del compilador.
