# WT-0.9.0_19: animación de los botones al pulsarlos

## Contexto

El autor pidió animar todos los botones al pulsarlos (P81).

## Cambios por capa

Solo `syon-ui`:

- `src/press.rs` (nuevo): `pressable(id, botón)` baja el botón 2 px y le quita un 20 % de opacidad en 90 ms mientras se
  mantiene pulsado.
- `shell.rs` y `views/` (`chat`, `commands`, `chat_rules`, `connections`): los 14 sitios donde se crea un botón propio.
- `lib.rs` y README.

No se usa `with_animation`: cambiaría la identidad del botón al pulsar y se perdería el clic.

## Fuera de alcance

Los crea GPUI Kit por dentro y no se pueden envolver igual: los botones de los avisos de confirmación (salir y borrar
comando), la X de los diálogos, los elementos de la barra lateral, los botones de la ventana y «Ir al último mensaje».
Pulsar con el teclado no anima.

## Verificación

- `cargo fmt --all --check`, `cargo xtask docs-check` y `cargo xtask arch-check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy`, pruebas y verlo en pantalla.

El autor compiló en Windows (UCRT64): sobraba el `import` de `gpui` en `press.rs`, que `clippy -D warnings` rechaza;
se quitó. `cargo run` compiló `syon-ui` sin más avisos que ese.

## Riesgos conocidos

Las API de GPUI se comprobaron leyendo su código, no compilando. En el botón de enviar, la flecha del desplegable puede
no moverse si detiene el evento del ratón.

## Firma

Firmado: Claude-B · 2026-12-08 · base 85f2056 · parches 0001 a 0003 · concluido
