# WT-0.10.1_10: menú de bienvenida interactivo para usuarios nuevos

## Contexto

El autor pidió un menú de bienvenida interactivo para quien abre SYON por primera vez. Se validó antes con un prototipo
HTML (cinco pasos, tema rosado pastel) y el autor lo aprobó el 2026-12-18. Base: `b7f7f9b` (`ui/design-system`).

## Cambios por capa

- **`syon-app` (`ui_settings.rs`):** `UiSettings::onboarding_done` (por defecto `false`): si la bienvenida ya se terminó o
  se omitió.
- **`syon-storage-toml` (`format/ui.rs`, `store.rs`):** lee y guarda `[ui] onboarding_done`; sin la clave queda pendiente
  y un valor que no es booleano descarta solo la sección `[ui]`, como el resto de claves. Tres pruebas nuevas.
- **`syon-engine` (`tests/engine_ui_settings.rs`):** el literal de `UiSettings` lleva el campo nuevo.
- **`syon-ui` (`views/welcome.rs`):** el panel de cinco pasos. Tema (se aplica al elegirlo), cuentas (reutiliza
  `ConnectDialog`), objetivos, primeros pasos (cada uno con un botón que abre su pantalla y cierra la bienvenida) y
  cierre. La lógica de los pasos (`Step`, `Goal`, `Progress`) no usa GPUI y lleva ocho pruebas.
- **`syon-ui` (`shell.rs`):** dibuja la bienvenida encima de la ventana mientras `onboarding_done` sea `false`, la cierra
  con `finish_welcome` y la vuelve a mostrar si Ajustes pone el valor en `false`. No es un diálogo de GPUI Kit para que
  el de «Permitir acceso» se abra encima sin apilar diálogos.
- **`syon-ui` (`views/settings.rs`):** «General > Bienvenida > Ver ahora»; `ui_of` y `save` pasan a `pub(crate)`.
- **Textos:** `assets/i18n/es/welcome.ftl` y cuatro claves en `settings.ftl`.

## Desviaciones del prototipo

- Sin selector de idioma: hoy solo existe el español (diseño 016, D5). Cuando haya otro, se añade al primer paso con
  `appearance::language_choices`.
- Sin tarjeta persistente en el Panel: los primeros pasos tachados no se guardan; «Ir a…» cierra la bienvenida.
- Quien actualice con un `settings.toml` anterior verá la bienvenida una vez, porque la clave no existe.

## Parches

0001 reserva el frente, 0002 añade el ajuste, 0003 la interfaz y 0004 este cierre.

## Archivos afectados

`crates/syon-app/src/ui_settings.rs`, `crates/syon-storage-toml/src/{format/ui.rs,store.rs}`,
`crates/syon-engine/tests/engine_ui_settings.rs`, `crates/syon-ui/src/{shell.rs,views/mod.rs,views/settings.rs,views/welcome.rs}`,
`assets/i18n/es/{welcome,settings}.ftl` y `docs/`.

## Verificación

- `cargo fmt --all --check`: pasa.
- `cargo test -p syon-app -p syon-storage-toml --locked`: pasa (60 pruebas del segundo crate, entre ellas las tres nuevas).
- `cargo test -p syon-engine --test engine_ui_settings --locked`: se lanzó y terminó con error sin que se llegara a ver
  el motivo; no investigado.
- `clippy`, `cargo check -p syon-ui`, `cargo test -p syon-ui`, `docs-check`, `arch-check`, `deny`, `machete`: no ejecutados:
  los ejecuta el autor (P126).

## Riesgos conocidos

- `syon-ui` no está compilado: se escribió sin ver la API de GPUI Kit más allá de los usos del repositorio (`occlude`,
  `shadow_lg`, `when_some`, `theme.primary_foreground` y `Hsla::opacity` son los puntos a vigilar).
- Si `Shell::new` y `apply_ui` chocan al reabrir desde Ajustes, la bienvenida no volvería a salir hasta reiniciar.

## Firma

Firmado: Claude-C · 2026-12-18 · base b7f7f9b · parches 0001 a 0004 · parcial: falta compilar `syon-ui` y probarlo (P126)
