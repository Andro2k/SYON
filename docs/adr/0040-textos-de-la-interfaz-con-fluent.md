# ADR-0040: Textos de la interfaz con Fluent, como Sonora

- Estado: Aceptada
- Fecha: 2026-12-08
- Reemplaza a: [ADR-0039](0039-textos-de-la-interfaz-con-rust-i18n.md)

> Nota: [ADR-0041](0041-recursos-de-la-aplicacion-en-assets.md) movió los recursos a `assets/`; las rutas de este documento son las anteriores.

## Contexto

El [ADR-0039](0039-textos-de-la-interfaz-con-rust-i18n.md) puso los textos de la interfaz en `rust-i18n`. Al usarlo apareció
lo que ya se temía: no tiene plurales, y el chat decía «1 mensajes». Descartar Fluent con «no hace falta todavía» fue un error.
Sonora, otro proyecto en GPUI, resuelve esto con archivos `.ftl` de Fluent, un crate `i18n` pequeño y la macro `t!`;
`syon-ui` replica esa forma dentro de su propio crate (ADR-0036: sin crates nuevos para la interfaz).

## Decisión

- Los textos viven en `crates/syon-ui/locales/<idioma>/<pantalla>.ftl` (`app`, `nav`, `chat`, `connections`, `commands`, `rules`,
  `bridge`). Un archivo por pantalla; los identificadores van con guiones (`chat-count`).
- `crates/syon-ui/build.rs` recorre `locales/` y genera, para cada idioma, la lista de `(nombre, texto)` con `include_str!`;
  añadir un archivo o un idioma no toca código, y Cargo recompila al cambiar un `.ftl`.
- `src/i18n/` tiene el cargador: un `FluentBundle` concurrente por idioma, que se lee la primera vez que se necesita, con
  `set_use_isolating(false)` (GPUI dibuja como cuadros las marcas Unicode de aislamiento). `t!("clave", nombre = valor)`
  devuelve un `String`; si la clave falta en el idioma activo busca en el español y, si falta también, avisa una vez en el
  registro y devuelve la propia clave.
- Los plurales se escriben en el `.ftl` con selectores (`{ $count -> [one] ... *[other] ... }`).
- Dependencias directas, solo en `syon-ui`: `fluent-bundle 0.16` y `unic-langid 0.9` (sin la función `macros`, que arrastraba
  `proc-macro-hack`), más `log`, que ya era del workspace. `rust-i18n` sale de `syon-ui`; sigue en el árbol por `gpui-component`.
- Las pruebas del módulo comprueban que los `.ftl` se leen sin errores ni identificadores repetidos, que cada mensaje tiene valor,
  que cada clave usada con `t!` existe, los plurales y que una clave ausente se devuelve a sí misma.
- Regla de Sonora que se hereda: no se llama a `t!` en un constructor; se guarda la clave y se resuelve al dibujar, para que un
  cambio de idioma se vea sin reabrir la ventana. Hoy hay llamadas en constructores (por ejemplo el marcador del campo del
  chat) que habrá que mover cuando exista el selector de idioma.

## Alternativas

- Seguir con `rust-i18n`: sin plurales.
- `fluent-templates`: trae el cargador hecho, pero es otra dependencia y esconde cómo se carga; el cargador propio son unas 150
  líneas y se ve entero.
- Cargar los `.ftl` desde disco en tiempo de ejecución: permite traducir sin compilar, pero hay que distribuir los archivos
  junto al ejecutable; se incrustan.

## Consecuencias

- Añadir un idioma es crear `locales/<idioma>/` con los mismos archivos, una variante en `Language` y su etiqueta en `tag`.
- Hoy solo hay español: la prueba de claves detecta las que faltan, no las que faltan en otro idioma; con un segundo idioma
  conviene comparar los identificadores de cada uno con los del español, como hace Sonora.
- El selector de idioma de Ajustes ya existe. «Sistema» elige el idioma por la configuración regional del sistema, que se lee con
  `sys-locale` como hace Sonora; si no coincide con ningún idioma de la aplicación, usa el español. `i18n::set` cambia el activo.
- Los textos de otros crates (errores del engine y de las plataformas) siguen en español; los datos de ejemplo no se traducen.
