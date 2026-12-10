# WT-0.9.0_35: pantalla de ajustes con conexiones, tema, idioma y segundo plano

## Contexto

El autor pidió una pantalla de ajustes como la de Sonora, con el componente Settings de GPUI Kit, y para empezar: las
conexiones de las plataformas, los temas, el idioma y el segundo plano (P93). Decidió que se guarde en `settings.toml`,
que el idioma ya viene dentro de la aplicación y que los temas se importen desde una carpeta `themes`, con tres por
defecto sacados de [gpui-kit](https://github.com/longbridge/gpui-kit/tree/main/themes). Las decisiones están en
[ADR-0044](../adr/0044-preferencias-de-la-interfaz-y-carpeta-de-temas.md).

## Cambios por capa

- **`syon-app`**: `UiSettings` (`theme`, `language`, `keep_in_background`) y el campo `Settings::ui`.
- **`syon-storage-toml`**: la sección `[ui]` en `format/ui.rs`, con el mismo patrón que `[music]` y `[overlay]`. Un
  tema o idioma que ya no existe no la descarta; la descartan, con su aviso, un tipo incorrecto o un texto vacío. El
  esquema sigue en la versión 1.
- **`syon-engine`**: `Engine::save_ui`, en `settings_loading.rs`. Parte del archivo en disco, no escribe si tiene
  secciones inválidas y recarga al terminar, igual que el guardado de comandos. Test de integración propio.
- **`syon-ui`**:
  - `appearance.rs`: copia los tres conjuntos de temas la primera vez que se crea la carpeta `themes`, la vigila con
    `ThemeRegistry`, y aplica el tema, el idioma y el segundo plano. Con un tema concreto, el aspecto del sistema deja de
    cambiarlo.
  - `views/settings.rs`: la pantalla, con tres páginas: Conexiones (estado de cada plataforma y un botón a su
    pantalla), Apariencia (tema e idioma) y General (segundo plano y salir).
  - `shell.rs`: enseña la pantalla en el destino Ajustes y aplica los ajustes de la interfaz al recibirlos recargados.
  - `app.rs`: aplica `[ui]` al abrir la ventana; cerrar la ventana la minimiza si el segundo plano está activado;
    `ask_to_quit` es la confirmación de salida de siempre, que usa también el botón «Salir».
  - `bridge.rs` (`save_ui`), `i18n/language.rs` (nombre propio y elección del idioma), `views/connections.rs`
    (`status_label` y `Tone` pasan a `pub(crate)`).
- **Recursos**: `assets/themes/` con Catppuccin, Gruvbox y Tokyo Night (y su README con el origen y las licencias) y
  `assets/i18n/es/settings.ftl`.

## Decisiones que tomé

- **Los temas por defecto se copian, no se leen incrustados**, la primera vez que se crea la carpeta `themes`: así pasan
  por el mismo camino que los importados y el usuario puede editarlos o borrarlos. Si borra la carpeta entera, se
  vuelven a crear.
- **Se guarda el nombre del tema** (`"Catppuccin Mocha"`), no el archivo, porque un archivo trae varias variantes.
- **Segundo plano = minimizar**, sin icono de bandeja (pide una dependencia nueva y su ADR). Para no dejar al usuario sin
  forma de salir, la página General trae el botón «Salir de SYON», que abre la confirmación de siempre.
- **La página de Conexiones no duplica el inicio de sesión**: muestra el estado y lleva a la pantalla de conexiones.
- **Se aplica al recibir los ajustes recargados, no en el momento de pulsar**: el interruptor y el selector reflejan
  siempre lo guardado, y recargar `settings.toml` a mano tiene el mismo efecto.
- Los temas de GPUI Kit con nombre (Catppuccin, etc.) se eligen por su variante; «Sistema» sigue al claro u oscuro del
  sistema con los temas por defecto de GPUI Kit.
- `save_ui` va en `settings_loading.rs` y no en `engine.rs` porque `engine.rs` y `lib.rs` son del frente de P71. Su
  cuerpo repite el de `save_chat`; al cerrarse P71 conviene unirlos en una función común.

## Verificación

- No ejecutado: **este entorno no tiene el toolchain de Rust**, así que no se corrió `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`,
  `cargo xtask docs-check`, `cargo xtask arch-check`, `cargo deny check` ni `cargo machete`. Lo ejecuta el autor
  (`cargo xtask verify`). La API de `Settings`, `SettingField`, `ThemeRegistry` y `Theme::apply_config` se comprobó
  leyendo `gpui-component 0.12.0`, no compilando; `Window::minimize_window` es de GPUI y no pude leer su fuente aquí.
- Comprobado a mano: que las claves `settings-*` que usa el código existen en `settings.ftl` y que no sobra ninguna;
  que los enlaces de los documentos existen; que `[ui]` solo añade claves con valor por defecto, sin cambiar el
  esquema; que los tres temas son JSON con varias variantes (4, 2 y 3).
- Pruebas nuevas, sin ejecutar: 4 en `syon-storage-toml` (ida y vuelta, sección ausente, tema desconocido válido,
  valores inválidos), 2 en `syon-engine` (`save_ui` escribe y recarga; no escribe sobre un archivo con una sección
  inválida), 4 en `appearance.rs`, 3 en `i18n/language.rs` y 1 en `syon-app`. La pantalla en sí no tiene pruebas: es
  GPUI.

## Riesgos conocidos

- Al no haber compilado, puede haber errores de tipos o de formato de `rustfmt`, sobre todo en `views/settings.rs` y
  `appearance.rs`, que usan APIs de GPUI Kit que solo se leyeron.
- **A mirar en pantalla**: que el desplegable del tema muestre bien el valor elegido; que al cambiar de tema se
  redibuje todo; que, con el segundo plano activado, minimizar funcione en tu sistema (en algunos compositores de Linux
  minimizar no está disponible).
- Si el tema guardado ya no existe (se borró su archivo), se sigue al sistema y queda un aviso en el registro, pero el
  desplegable lo muestra vacío.
- La recarga de la carpeta `themes` aplica el tema elegido de nuevo, así que editar un tema mientras está en uso se ve al
  guardar el archivo.
- Solo hay un idioma: el selector ofrece «Sistema» y «Español».

## Firma

Firmado: Claude-sin-etiqueta · 2026-12-09 · base c69d648 · parches 0001 a 0006 · concluido
