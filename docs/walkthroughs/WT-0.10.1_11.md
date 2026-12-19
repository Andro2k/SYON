# WT-0.10.1_11: pantalla de Reportes con modelo, puerto y `.zip` (diseño 019, partes 3 y 5)

## Contexto

El [diseño 019](../designs/019-registro-y-reportes.md) decidió que los reportes salen por una función de Netlify que
reenvía a Discord, con un `.zip` siempre disponible. El autor pidió el modelo, el puerto, el `.zip` y la pantalla, y
dejó el adaptador de envío y la función de Netlify para después. Base: `10b7231`. El número `WT-0.10.1_10` lo tomó el
frente del menú de bienvenida mientras este se hacía, así que este walkthrough es el `_11`.

## Cambios por capa

- **`syon-app` (`report.rs`):** `Report`, `ReportKind`, `ReportFile`, los límites (descripción 2 000 caracteres, contacto
  120, tres capturas, 4 MB en total), `ReportError` con `Display` a mano y el puerto asíncrono `ReportSink`. Sin
  dependencias nuevas.
- **`syon-engine` (`reports.rs`, `report_pack.rs`, `engine.rs`):** `Reports` arma el reporte desde un `ReportDraft` (la
  ejecución actual del registro, recortada por el principio si pasa de 2 MiB, y las capturas reducidas a JPEG de 1280
  px), lo guarda como `.zip` (`reporte.txt`, `syon.log`, `capturas/`) y lo envía por el puerto. `Engine::reports()` lo
  entrega sin destino: enviar devuelve `NotConfigured`.
- **Dependencias ([ADR-0056](../adr/0056-zip-e-image-para-los-reportes.md), `docs/deps.md`, `Cargo.toml`,
  `Cargo.lock`):** `zip` e `image` en `syon-engine`. Ya estaban en el lock; solo cambia la lista de dependencias de
  `syon-engine`, editada a mano.
- **`syon-ui` (`views/reports.rs`, `router.rs`, `shell.rs`, `bridge.rs`) y `assets/i18n/es` (`reports.ftl`,
  `nav.ftl`):** destino «Reportes» en el grupo «Aplicación»; formulario con tipo, descripción con contador, contacto,
  interruptor del registro y capturas; «Enviar» arma el reporte y enseña lo que saldrá antes de confirmar; «Guardar
  .zip» pide dónde guardar y no envía nada. Mientras no haya destino, «Enviar» sale deshabilitado con un aviso.

## Parches

0001 reserva el frente, 0002 modelo y puerto, 0003 empaquetado en el engine con su ADR, 0004 la pantalla y 0005 este
cierre.

## Archivos afectados

`crates/syon-app/src/{report.rs,lib.rs}`, `crates/syon-engine/src/{reports.rs,report_pack.rs,engine.rs,lib.rs}`,
`crates/syon-engine/Cargo.toml`, `crates/syon-ui/src/{views/reports.rs,views/mod.rs,router.rs,shell.rs,bridge.rs}`,
`assets/i18n/es/{reports.ftl,nav.ftl}`, `Cargo.toml`, `Cargo.lock`, `docs/`.

## Desviaciones del diseño

- No hay adaptador de prueba que finja un envío correcto: sería código muerto en producción y mentiría en pantalla. En su
  lugar, `Engine::reports()` no trae destino y la pantalla lo dice. Las pruebas de `reports.rs` usan un destino de
  prueba propio.
- El botón «Reportar» de una línea del Registro (que abre esta pantalla con esa línea) no está: necesita que `LogsView`
  conozca al armazón. Queda en P127.
- El límite de 4 MB es el que tendrá el servidor; la función de Netlify aún no existe (P127).

## Verificación

- `cargo fmt --all --check`, `clippy`, `test`, `docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de
  este trabajo no tiene la cadena de Rust; los ejecuta el autor (P128).
- Comprobado leyendo el código fuente de `zip` 9.9.0 y de `image` 0.25.10 (las versiones del lock): `file_names()` de `zip`
  devuelve `ZipResult<Cow<str>>`, `FileOptions` es `Copy`, existen `JpegEncoder::new_with_quality` y `ImageEncoder::write_image`.
- Las pruebas nuevas (`report.rs`, `report_pack.rs`, `reports.rs` y `views/reports.rs`) están escritas pero sin ejecutar.

## Riesgos conocidos

- Nada de esto se compiló: pueden aparecer errores de tipos en `views/reports.rs`, que usa la API de GPUI Kit por
  analogía con `logs.rs`, `rewards.rs` y `commands.rs` (`TextareaState`, `cx.prompt_for_new_path`).
- `Cargo.lock` se editó a mano; si `cargo check --workspace --locked` dice que necesita cambios, se regenera con
  `cargo check --workspace --offline` (nunca `cargo update`).
- `rustfmt` no se ejecutó: puede reordenar algún salto de línea.

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-18 · base 10b7231 · parches 0001 a 0005 · parcial: falta el adaptador de envío, la función de Netlify y el botón «Reportar» del Registro (P127) y compilar y probar (P128)
