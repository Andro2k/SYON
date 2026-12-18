# WT-0.10.1_06: «Acerca de» con notas, instalación automática y colaboradores

## Contexto

El autor pidió una pantalla «Acerca de» como la de Sonora: notas de versión, instalar actualizaciones automáticamente y
colaboradores con avatar. Eligió que las notas salgan de GitHub, también las de la versión nueva antes de instalar. El
canal Estable/Beta queda fuera (P125). Diseño: [029](../designs/029-acerca-de-y-actualizaciones.md); la instalación
sin preguntar, [ADR-0055](../adr/0055-instalar-actualizaciones-sin-preguntar.md). Base: `37608f9`.

## Cambios por capa

- **`syon-app`:** `Release::notes`, `UpdateSource::notes`, el puerto `ContributorSource` y el ajuste
  `UiSettings::auto_install_updates` (desactivado por defecto).
- **`syon-update-github`:** lee el cuerpo del release (limpio y con tope), pide el release de una etiqueta y baja las
  cuentas de usuario de `contributors` con su imagen de 96 px, solo de `avatars.githubusercontent.com`.
- **`syon-storage-toml`:** guarda `[ui] auto_install_updates`.
- **`syon-engine`:** `Updates::notes_blocking` y `contributors_blocking`.
- **`syon-ui`:** página «Acerca de» rehecha, con «Buscar al abrir» movido desde General; las notas y los colaboradores
  se piden una vez por sesión al abrir Ajustes; con el ajuste activo, la búsqueda del arranque instala sin preguntar
  en Windows.

## Parches

Reserva, diseño y ADR, backend, interfaz y este cierre.

## Archivos afectados

`crates/syon-app`, `crates/syon-update-github`, `crates/syon-storage-toml`, `crates/syon-engine`, `crates/syon-ui`,
`assets/i18n/es/settings.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check`, `docs-check`, y `clippy` y pruebas de `syon-app`, `syon-storage-toml` y
  `syon-update-github`: correctos.
- `syon-engine`, `syon-ui` y `verify`: no ejecutado: lo ejecuta el autor, que pidió no hacer pruebas pesadas.

## Riesgos conocidos

- El código de `syon-ui` y `syon-engine` no se compiló: pueden salir errores de tipos en `verify`.
- GitHub limita a 60 peticiones por hora sin autenticar; sin red, las notas y los colaboradores muestran un aviso.
- La instalación automática no se probó con dos versiones publicadas (P124).

## Firma

Firmado: Claude-B · 2026-12-17 · base 37608f9 · concluido
