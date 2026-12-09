# ADR-0041: Recursos de la aplicación en `assets/`, en la raíz

- Estado: Aceptada (pedida por el autor)
- Fecha: 2026-12-08

## Contexto

Los textos de la interfaz estaban en `crates/syon-ui/locales/` y el icono del ejecutable en `crates/syon/assets/`; el
original del icono, en `.github/images/`. El autor pidió tener juntos, en una carpeta `assets/` en la raíz, las fuentes,
los iconos, los textos y los temas.

## Decisión

- `assets/i18n/<idioma>/<pantalla>.ftl`, `assets/icons/`, `assets/fonts/` y `assets/themes/`.
- Los recursos se siguen incrustando al compilar; no se distribuye ninguna carpeta junto al ejecutable.
- Cada crate llega a ellos con una ruta relativa a su `CARGO_MANIFEST_DIR` (`../../assets/…`).
- Los textos siguen en Fluent ([ADR-0040](0040-textos-de-la-interfaz-con-fluent.md)); solo cambia su ruta. No se vuelve a
  YAML: `rust-i18n` no tiene plurales ([ADR-0039](0039-textos-de-la-interfaz-con-rust-i18n.md)).
- `fonts/` y `themes/` solo llevan un README hasta que haya un recurso y código que lo cargue.

## Alternativas

- Dejar cada recurso en su crate: cada crate es autocontenido, pero hay que saber cuál usa cada archivo.
- Un crate `syon-assets`: no hay más de un consumidor por recurso (YAGNI).

## Consecuencias

- `syon-ui` y `syon` dependen de archivos fuera de su carpeta, así que no se podrían publicar sueltos; el workspace
  tiene `publish = false`.
- Los iconos de la interfaz siguen siendo los de GPUI Kit (Lucide) y no están en el repositorio.
