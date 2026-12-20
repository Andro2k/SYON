# ADR-0044: Preferencias de la interfaz en `[ui]` y temas en una carpeta `themes`

- Estado: Aceptada (pedida por el autor)
- Fecha: 2026-12-09

## Contexto

La pantalla de ajustes necesita guardar el tema, el idioma y si SYON sigue en segundo plano al cerrar la ventana. El
[diseño 016](../designs/016-interfaz-gpui-kit.md) (D7) ya preveía una sección `[ui]` en `settings.toml` y que el tema
siguiera al del sistema (D6). El autor pidió además que los temas se importen desde una carpeta `themes` y que SYON
traiga tres por defecto.

## Decisión

- **Sección `[ui]` de `settings.toml`** con tres claves, todas opcionales: `theme` (`"system"` o el nombre de un tema,
  por ejemplo `"Catppuccin Mocha"`), `language` (`"system"` o el código de un idioma, hoy `"es"`) y
  `keep_in_background` (`false` por defecto). El esquema no cambia de versión: son claves nuevas con valor por defecto.
  Un valor que ya no existe (un tema borrado, un idioma que esta versión no trae) no invalida la sección: la
  interfaz usa «sistema» y lo dice en el registro.
- **Carpeta `themes`** dentro de la carpeta de configuración, junto a `settings.toml`. Cada archivo `.json` es un
  conjunto de temas con el formato de GPUI Kit (puede traer variantes claras y oscuras). `ThemeRegistry` de GPUI Kit
  la vigila: un tema que se copia ahí aparece en el selector sin reiniciar.
- **Tres conjuntos por defecto** (Catppuccin, Tokyo Night y Gruvbox, de [gpui-kit](https://github.com/longbridge/gpui-kit/tree/main/themes))
  en `assets/themes/`, incrustados al compilar (ADR-0041). La primera vez que se crea la carpeta `themes`, SYON copia
  ahí esos tres archivos; después no los vuelve a escribir, así que el usuario puede editarlos o borrarlos.
- **Idioma**: los textos ya vienen en la aplicación (ADR-0040); el ajuste solo elige entre los que trae. Hoy hay uno.
- **Segundo plano**: con `keep_in_background = true`, cerrar la ventana la minimiza en lugar de salir, y SYON sigue
  funcionando (plataformas, comandos, voz, música y overlays). La pantalla de ajustes trae un botón para salir con la
  confirmación de siempre. No hay icono de bandeja: pide una dependencia nueva y su propio ADR.
- **Guardado**: el engine escribe `[ui]` con `Engine::save_ui` y recarga los ajustes; la interfaz aplica el tema, el
  idioma y el segundo plano al recibir `SettingsReloaded`, igual que los comandos.

## Alternativas

- Un archivo propio de la interfaz (`ui.toml`): más pequeño, pero parte los ajustes en dos y se aparta del diseño 016.
- Solo los temas incrustados: no permite importar temas, que es lo pedido.
- Icono de bandeja para el segundo plano: es lo habitual, pero añade una dependencia por plataforma; queda para otro ADR.

## Consecuencias

- Tocar `syon-app`, `syon-storage-toml`, `syon-engine` y `syon-ui`.
- Los temas del usuario pueden estar mal formados: `ThemeRegistry` los ignora y los lista como fallidos; no rompen el
  arranque.
- Los tres temas por defecto llevan las licencias de sus autores (Catppuccin y Gruvbox, MIT; Tokyo Night, Apache-2.0; y
  los archivos de gpui-kit, Apache-2.0). `assets/themes/README.md` las menciona.

## Actualización (2026-12-20)

Por petición del autor se retiran los temas Tokyo Night, Tokyo Storm y Tokyo Moon (`tokyonight.json`), porque se parecían
demasiado a los de Catppuccin. Los conjuntos que trae la aplicación son ahora cinco: Catppuccin, Gruvbox, macOS Classic,
Mellifluous y Rosa Pastel. Quien tuviera elegido un tema Tokyo sigue al del sistema y el registro lo dice, como con
cualquier tema que ya no existe. El texto original de este ADR se conserva como se aceptó.
