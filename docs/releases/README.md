# Notas de release

Cada versión publicada en `master` lleva su archivo de notas en esta carpeta con el nombre `vX.Y.Z.md` (por ejemplo, `v0.10.0.md`), coincidiendo con `version` en [Cargo.toml](../../Cargo.toml).

Cuando se sube una nueva versión a `master` junto a su archivo `docs/releases/vX.Y.Z.md`, el workflow [release.yml](../../.github/workflows/release.yml) compila el instalador, firma `SHA256SUMS` y deja el release `SYON VX.Y.Z` en borrador. Se publica a mano con **Publish release**. Sin el archivo de notas no se compila nada.

La web arma su changelog con estos archivos: solo muestra las secciones `## Añadido`, `## Cambiado` y `## Corregido`, con una viñeta por cambio. Las demás, como la instalación, quedan solo en la release.
