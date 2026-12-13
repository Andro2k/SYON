# WT-0.9.0_52: icono SVG en el diálogo y en «Acerca de», botones iguales y galería de temas

## Contexto

Tras probar la entrega anterior, el autor vio que el diálogo de conexión y «Acerca de» seguían mostrando una «S» en lugar
del icono SVG, pidió botones del mismo tamaño y una maqueta de muestra para cada tema (los de serie y los importados),
con una galería como referencia. Base: `febf826` (`ui/design-system`).

## Cambios por capa

- **Icono**: el recuadro del diálogo de conexión y el de «Acerca de» pintan `syon-mark.svg` en lugar de la letra «S».
- **Botones**: los tres del pie del diálogo de conexión miden lo mismo (140 px) y los botones de acción de las filas de
  Ajustes («Abrir», «Abrir carpeta»…) también (132 px), sea cual sea el texto.
- **Galería de temas** (Ajustes → Apariencia): sustituye al selector y a la fila «Importar temas». Cada tema, el del sistema,
  los que trae la aplicación y los importados, es una maqueta de ventana (barra lateral, título, tarjetas y punto de acento)
  dibujada con sus propios colores, con el nombre debajo; el elegido lleva el borde del color primario. «Sistema» muestra
  la mitad clara y la mitad oscura. Tocar una maqueta aplica el tema; el último recuadro, con borde discontinuo, abre la
  carpeta `themes`. Lo que un tema no defina sale de los colores del tema aplicado. Se registra el icono `FolderPlus`.

## Archivos afectados

`assets/i18n/es/settings.ftl`, `crates/syon-ui/src/assets.rs`, `crates/syon-ui/src/views/{connect_dialog,settings}.rs`,
`docs/estado.md`.

## Verificación

- Revisión del código y de las firmas de `gpui-component` 0.13.0 (esquema de colores de los temas, campos de Ajustes);
  cruce de las claves de `t!` con `settings.ftl` (ninguna falta ni sobra).
- No ejecutado, lo ejecuta el autor: compilación, `cargo fmt`, `clippy -D warnings`, pruebas y revisión en pantalla.

## Limitaciones

- El selector de idioma sigue siendo el desplegable del componente de Ajustes, que no admite un ancho fijo.
- La maqueta es una ilustración con los colores principales del tema (fondo, barra lateral, texto, primario y apagado), no
  una captura de la interfaz real.
- Un tema importado sin colores propios se dibuja con los del tema que esté aplicado.
