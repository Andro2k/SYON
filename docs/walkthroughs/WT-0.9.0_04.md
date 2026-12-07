# WT-0.9.0_04: crate `syon-ui` con ventana vacía y `syon ui` (P62, parche 2 del plan de F9)

## Contexto

Con el toolchain en `1.100.1` ([WT-0.9.0_03](WT-0.9.0_03.md)) ya se puede añadir GPUI Kit. Este es el parche 2 del plan del
[diseño 016](../designs/016-interfaz-gpui-kit.md): el crate de la interfaz con lo mínimo para abrir una ventana. No hay
pantallas, puente con el bus ni modelos. Base: `6eebab2`.

## Cambios

**Código**

- `crates/syon-ui` (nuevo): depende de `syon-engine` y de `gpui-kit`. `syon_ui::run(engine)` abre la aplicación con
  `gpui_kit::application()`, inicializa `gpui_kit::init`, abre una ventana vacía titulada «SYON» y cierra la aplicación al
  cerrarse la última ventana. El engine vive dentro de la vista raíz: se detiene al cerrar la ventana.
- `crates/syon`: subcomando `syon ui` (`Command::Ui`, uso en la ayuda y prueba de `parse`) que arranca el engine y se lo
  entrega a `syon-ui` (D3). `syon` sin argumentos sigue abriendo la TUI.
- `Cargo.toml`: `gpui-kit = "=0.12.0"` y `syon-ui` en el workspace. `Cargo.lock` solo añade paquetes (439); ninguna versión
  fijada cambia.

**Dependencias y CI**

- `docs/deps.md`: fila de `gpui-kit`. `AGENTS.md`: línea de `syon-ui`. README del crate.
- `deny.toml`: se permiten `0BSD` (`enum-iterator`) y `BSL-1.0` (`xxhash-rust`), en un parche aparte y antes del crate, como
  pide el plan. La lista salió de `cargo metadata` para Linux y Windows; no se ejecutó `cargo deny`.
- CI de Ubuntu: paquetes de sistema de GPUI (`libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`,
  `libxcb1-dev`, `libfontconfig-dev`, `libfreetype-dev` y `libvulkan-dev`). Es la lista con la que compiló aquí; no se probó
  una más corta.

## Archivos afectados

`deny.toml`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml`, `docs/deps.md`, `crates/syon-ui/` (nuevo),
`crates/syon/Cargo.toml`, `crates/syon/src/{cli,commands,main}.rs`, `docs/estado.md`, `docs/pendientes-hechos.md`,
`docs/designs/016-interfaz-gpui-kit.md` y `docs/walkthroughs/WT-0.9.0_04.md` (nuevo).

## Verificación

Con Rust 1.100.1 en Linux: `cargo fmt --all`, `cargo check -p syon-ui -p syon --bins`, `cargo clippy -p syon-ui -p syon
--all-targets --locked -- -D warnings`, `cargo xtask arch-check` (17 crates) y `cargo xtask docs-check` pasan. `cargo xtask
verify`, `deny` y `machete` los ejecuta el autor.

**No comprobado:** que la ventana se abra (aquí no hay pantalla ni GPU), la prueba nueva de `parse` y el resto de pruebas
(solo se compilaron), `cargo deny`, Windows y la medición de tiempo y tamaño de la compilación de lanzamiento que pide el
plan. Una compilación limpia de `syon-ui` con una sola CPU tardó unos siete minutos en `cargo check`.

## Riesgos conocidos

- `Application::run` y la apertura de la ventana pueden fallar en una máquina sin servidor gráfico o sin Vulkan; en ese
  caso `syon ui` imprime el error y sale. Falta ver cómo se comporta en Windows y en Wayland (P69).
- Dejar el engine dentro de la vista significa que se detiene en el hilo de dibujo al cerrar la ventana; si su cierre bloquea,
  habrá que moverlo (el puente lo resolverá en el parche 5).
- La lista de licencias puede ser incompleta hasta que `cargo deny` corra en la CI.

## Firma

Firmado: Claude-B · 2026-12-06 · base 6eebab2 · parches 0001 a 0004 · P62 hecho por lo hecho; lo que falta del spike es P69
