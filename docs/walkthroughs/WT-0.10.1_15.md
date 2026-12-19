# WT-0.10.1_15: firmar `SHA256SUMS` en el workflow de release

## Contexto

La firma minisign de `SHA256SUMS` era un paso manual en el equipo del autor (diseño 020, D4; ADR-0054): sin `SHA256SUMS.minisig`,
SYON rechaza la actualización. El autor es la única persona con acceso al repositorio y pidió que la firma la haga el
workflow. Base: `e51c601` (`ui/design-system`).

## Cambios

- **`.github/workflows/release.yml`:** el trabajo `publicar` usa el entorno `release`, instala `minisign`, firma `dist/SHA256SUMS`
  con los secretos `MINISIGN_SECRET_KEY` y `MINISIGN_PASSWORD`, comprueba la firma con la clave pública que lleva
  `syon-update-github` (la lee de `download.rs`) y comprueba que el instalador cuadra con las huellas. El release sigue
  saliendo en borrador. Sin el secreto avisa (`::warning::`) y deja el borrador sin firma, como hasta ahora. La clave se escribe
  en un archivo temporal con permisos restringidos y se borra al salir.
- **`docs/adr/0058-firmar-sha256sums-en-github-actions.md` (nuevo):** la decisión, las alternativas y que la clave secreta vive
  en GitHub. Fila en `docs/adr/README.md`; `ADR-0054` remite a él.
- **`docs/designs/020-distribucion.md`:** D4, pasos 4 y 5 de la sección 4 y la nota «Sobre D4».
- **`docs/desarrollo.md` y `docs/releases/README.md`:** cómo guardar los secretos con `gh secret set` y el nuevo orden de
  «Publicar una versión» (la firma manual queda como plan B).

## Decisiones

- Se reutiliza la clave de siempre: la pública está en las versiones instaladas y con otra clave rechazarían las
  actualizaciones.
- Publicar sigue siendo manual (**Publish release**); lo único que se automatiza es la firma.
- El entorno `release` permite exigir aprobación antes de firmar; ponerlo es opcional y queda en manos del autor.

## Verificación

- Probado en el entorno de trabajo (Ubuntu 24.04 y `minisign` 0.11, igual que `ubuntu-latest`): firmar leyendo la contraseña por
  la entrada estándar funciona con la clave cifrada y sin cifrar; la firma verifica con la clave pública y un `SHA256SUMS`
  alterado falla; la extracción de la clave pública desde `download.rs` devuelve la clave que usa la aplicación; el YAML es
  válido.
- No ejecutado: el workflow real en GitHub (necesita los secretos y un release): P133.

## Riesgos conocidos

- La clave secreta está en GitHub: quien tenga permisos de administrador en el repositorio o pueda ejecutar el workflow en
  `master` puede firmar.
- Si el entorno `release` no existe, GitHub lo crea en la primera ejecución sin revisores; los secretos pueden ser del
  repositorio o del entorno.

## Firma

Firmado: Claude-C · 2026-12-19 · base e51c601 · parches 0001 y 0002 · parcial: falta configurar los secretos y probar un release real (P133)
