# WT-0.10.1_14: envío de reportes a la función de Netlify (P127, diseño 019)

## Contexto

La pantalla de Reportes ([WT-0.10.1_11](WT-0.10.1_11.md)) ya armaba y guardaba el reporte, pero «Enviar» salía
deshabilitado porque no había destino. El autor creó la función de Netlify (`https://syonbot.netlify.app/api/report`, en
el repositorio `syon-web`, no en este) y comprobó con `curl` que responde `204` y el mensaje llega a Discord. Este frente
conecta SYON con ella. Base: `a0a38e5`. El número `WT-0.10.1_12` y el `_13` los tomaron otros frentes mientras este se
hacía, así que este walkthrough es el `_14`.

## Cambios por capa

- **`syon-report-http` (crate nuevo, [ADR-0057](../adr/0057-envio-de-reportes-por-netlify-con-clave-incrustada.md)):**
  `HttpReportSink` implementa `ReportSink` con un `POST` JSON (capturas en base64, lo ausente como `null`), la clave en la
  cabecera `x-syon-key`, 5 s para conectar y 30 s en total, sin redirecciones. Un `2xx` es éxito; cualquier otro código
  es `ReportError::Rejected`. Su `Debug` oculta la clave y sus errores no nombran la dirección. Sin dependencias externas
  nuevas (`reqwest`, `serde_json` y `base64` ya estaban).
- **`syon-engine`:** `Engine::start_reports(key)` crea el adaptador oficial y lo guarda; `Engine::reports()` se lo entrega
  a la pantalla, que habilita «Enviar» sola porque `Reports::can_send()` pasa a ser verdadero.
- **`syon` (binario):** `credentials::report_key()` lee `SYON_REPORT_KEY` con la misma regla que las demás credenciales
  ([ADR-0018](../adr/0018-credenciales-de-aplicacion-incrustadas.md)): el entorno en ejecución gana a lo incrustado al
  compilar y un valor en blanco cuenta como ausente. `ui()` la pasa al engine. `build.rs` vigila la variable.
- **CI y documentación:** el workflow de release recibe `SYON_REPORT_KEY` de los secretos del repositorio;
  `docs/desarrollo.md`, `docs/deps.md`, `AGENTS.md` y el prefijo `syon-report-` de `arch-check` (con su prueba) ponen al día
  el crate nuevo.

## Parches

0001 toma P127 y anota el frente, 0002 el adaptador con su ADR, 0003 la conexión en el engine y el binario, 0004 este
cierre.

## Archivos afectados

`crates/syon-report-http/`, `crates/syon-engine/{Cargo.toml,src/engine.rs}`,
`crates/syon/{build.rs,src/credentials.rs,src/commands.rs}`, `xtask/src/arch_check.rs`, `Cargo.toml`, `Cargo.lock`,
`.github/workflows/release.yml`, `AGENTS.md`, `docs/{adr,deps.md,desarrollo.md,estado.md,frentes-hechos.md,pendientes-hechos.md}`.

## Desviaciones del diseño

- La función de Netlify no está en este repositorio sino en `syon-web`; el contrato que cumple está en el README de
  `syon-report-http`.
- El botón «Reportar» de una línea del Registro no se hizo: necesita que `LogsView` llegue al armazón y que la pantalla de
  Reportes acepte un texto inicial. Pasa a P131.
- No se reintenta: un fallo vuelve a la pantalla con su mensaje y el botón «Guardar .zip» sigue disponible.

## Verificación

- `cargo fmt`, `clippy`, `test`, `xtask docs-check`, `arch-check`, `deny` y `machete`: no ejecutados: el entorno de este
  trabajo no tiene la cadena de Rust (P132 para probar el envío real; el autor corre las comprobaciones).
- Pruebas nuevas, escritas y sin ejecutar: cinco en `syon-report-http` contra un servidor local (cabecera y cuerpo, lo que
  falta como `null`, códigos de rechazo, sin servidor y `Debug` sin la clave) y dos en `credentials.rs` (precedencia y
  valor en blanco de la clave).
- Comprobado a mano: la función de Netlify devolvió `204` al `curl` del autor con el cuerpo que arma `body()`.

## Riesgos conocidos

- La función cuenta la longitud de la descripción en unidades UTF-16 y SYON en caracteres: un texto con muchos emojis que
  cumple en SYON puede pasar de 2 000 unidades y recibir `400`. Se arregla subiendo en la función `MAX_DESCRIPTION` a 4 000
  y `MAX_CONTACT` a 240.
- Si la clave de SYON y la de Netlify no coinciden, la pantalla muestra «el servidor de reportes contestó 401».
- La clave incrustada se puede extraer del binario: solo filtra ruido; la protección real es el límite por IP y las
  validaciones de la función (ADR-0057).
- Nada se compiló: pueden aparecer errores de tipos, sobre todo en las pruebas con el servidor local.
- `Cargo.lock` se editó a mano (`syon-report-http` y la dependencia de `syon-engine`); si `--locked` se queja, se
  regenera con `cargo check --workspace --offline` (nunca `cargo update`).

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-19 · base a0a38e5 · parches 0001 a 0004 · parcial: falta el botón «Reportar» del Registro (P131) y probar el envío real y compilar (P132)
