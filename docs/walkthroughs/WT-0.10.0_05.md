# WT-0.10.0_05: actualizar SYON desde la aplicación

## Contexto

P114. El autor entregó su clave pública de minisign (Ed25519, id `69B62B350930D3B9`).

## Cambios por capa

- **`syon-update-github`:** la clave de publicación y `GithubInstaller::official`.
- **`syon-engine`:** descarga en `cache/updates`, verifica y lanza el instalador con `/SILENT`.
- **`syon-ui`:** en Windows, «Actualizar» en «Acerca de»; al abrirse el instalador, SYON se cierra.
- **Instalador:** vuelve a abrir SYON tras una actualización silenciosa.

## Parches

0004, el cambio y este cierre.

## Archivos afectados

Los crates anteriores, `assets/i18n/es/settings.ftl`, `packaging/windows/syon.iss` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `docs-check`, y `clippy` y pruebas de `syon-update-github`: correctos.
- `syon-engine`, `syon-ui`, el instalador y `verify`: no ejecutado: lo ejecuta el autor.

## Riesgos conocidos

No se ha probado una actualización real: hacen falta un release instalado y otro posterior, firmado.

## Firma

Firmado: Claude-B · 2026-12-17 · parche 0004 · concluido
