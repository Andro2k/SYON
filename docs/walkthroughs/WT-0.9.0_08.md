# WT-0.9.0_08: armazón de la ventana con barra lateral de navegación (P73)

## Contexto

Tras probar el spike, el autor vio la ventana de `syon ui` como una vista suelta y pidió el 2026-12-07 que se parezca a la
de Sonora, con barra lateral. Este trabajo monta el armazón de la interfaz sobre el spike. Aunque el plan del
[diseño 016](../designs/016-interfaz-gpui-kit.md) pide la puerta del spike (P72) antes de las pantallas, el autor lo pidió
expresamente y el armazón no añade dependencias ni toca el engine; P72 sigue abierto por lo que aún no se ha mirado.
Base: `8d54712`.

## Cambios

- `crates/syon-ui/src/router.rs` (nuevo): `Destination`, el destino de cada pantalla (ocho) con su título y su descripción, y
  los grupos de la barra lateral. Lógica pura, con dos pruebas (cada destino aparece una vez; títulos distintos).
- `crates/syon-ui/src/shell.rs` (nuevo): la vista raíz, con el `Sidebar` de GPUI Kit (cabecera «SYON · Panel del
  streamer» y tres grupos: «En directo», «Contenido» y «Aplicación») y un área de contenido que cambia al pulsar. El
  chat es la vista del spike con datos de prueba; las demás pantallas son un esqueleto con su icono, su descripción y
  «Próximamente».
- `crates/syon-ui/src/app.rs`: abre el armazón en lugar del spike y sincroniza el tema con el del sistema (D6).
- `README.md` del crate y el diseño 016 (subsección «Estructura de la ventana») recogen la estructura.

**Sobre Sonora:** se leyeron su README y descripciones públicas de sus cambios y de su organización (barra de título,
barra lateral, contenido por destinos y barra de reproducción). No se abrió ni se tomó código suyo, como pide `AGENTS.md`.

## Ajuste posterior: barra lateral plegable

El autor lo vio y pidió el botón de plegar de la cabecera, como en el ejemplo de la documentación de GPUI Kit. La cabecera
lleva ahora el `SidebarToggleButton`: plegada, la barra queda a solo iconos y oculta el título; el estado vive en el
armazón y no se guarda entre ejecuciones. No se vio en pantalla.

## Archivos afectados

`crates/syon-ui/src/{app,lib,router,shell}.rs`, `crates/syon-ui/README.md`, `docs/designs/016-interfaz-gpui-kit.md`,
`docs/estado.md`, `docs/pendientes-hechos.md` y `docs/walkthroughs/WT-0.9.0_08.md` (nuevo).

## Verificación

Con Rust 1.100.1 en Linux: `cargo fmt --all`, `cargo check -p syon-ui`, `cargo clippy -p syon-ui -p syon --all-targets
--locked -- -D warnings`, `cargo xtask arch-check` (17 crates) y `cargo xtask docs-check` pasan. Las pruebas de `router.rs`
se compilaron pero no se ejecutaron; `cargo xtask verify` lo ejecuta el autor. **No se vio en pantalla** (no hay aquí):
cómo se dibuja la barra, si el tema oscuro se aplica y si el ancho de 220 px sienta bien.

## Riesgos conocidos

- Los iconos salen del paquete por defecto (106): Chat usa «inbox», Recompensas «corazón», Música «play» y Overlays
  «panel»; son provisionales hasta elegir un juego mejor.
- El texto está escrito en español dentro del código; pasa a `rust-i18n` en el parche 12 del plan (D5).
- El chat comparte la vista del spike, que tiene su propio botón de overlays y de ráfagas; se sustituye por la pantalla
  real en el parche 6.

## Firma

Firmado: Claude-B · 2026-12-07 · base 8d54712 · parches 0001 a 0003 · concluido; lo que falta de la estructura de Sonora es P74
