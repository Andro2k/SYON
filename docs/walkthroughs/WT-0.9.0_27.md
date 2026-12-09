# WT-0.9.0_27: indicadores en la barra de estado y panel lateral del chat

## Contexto

El autor pidió, sobre una captura del chat (P89): quitar «0 mensajes» de la franja de arriba y mostrar en la esquina de la
barra de estado un icono de mensajes con su cantidad; mostrar también Twitch y Kick con un icono que se enciende al
conectarse; y poner un panel lateral derecho (`Sheet`) en esa franja.

## Cambios por capa

- **`status.rs`** (nuevo): vista `StatusInfo`, a la derecha de la barra de estado. Muestra el icono de mensajes con los
  guardados (el tooltip añade los descartados por el tope) y un icono por plataforma: con el color de la marca cuando
  está `Connected`, y apagado en cualquier otro estado. El tooltip dice el estado («Kick: Conectado»). Es una vista aparte
  que observa el estado, para que un mensaje nuevo no redibuje el armazón.
- **`assets.rs`** (nuevo) y `app.rs`: origen de recursos propio. Sirve `icons/kick.svg` y `icons/twitch.svg`
  (incrustados desde `assets/icons/`), el icono de mensajes del catálogo de GPUI Kit (por nombre) y, para el resto, los
  iconos por defecto de GPUI Kit.
- **`assets/icons/`**: `kick.svg` y `twitch.svg` de Simple Icons (CC0), con su README.
- **`views/chat.rs`**: la franja de arriba pasa a tener solo el botón «Filtros», que abre un `Sheet` a la derecha con las
  tres opciones (ambas plataformas, Kick, Twitch), cada una con su número de mensajes, y los descartados si los hay.
  Cambia el mismo filtro que el desplegable de enviar.
- **`models.rs`**: `ChatModel::count_for`, con su prueba.
- **`press.rs`**: `pressable_block`, el envoltorio a todo el ancho, para las opciones del panel.
- **`views/connections.rs`**: `status_text`, que da el texto del estado a la barra.
- Textos nuevos en `chat.ftl` y `nav.ftl`; README de `syon-ui`.

## Decisiones que tomé

- Lo que va en el `Sheet` lo elegí yo (tú solo pediste el panel): el filtro por plataforma con sus conteos, que ya existía
  escondido en el desplegable de enviar. Si prefieres otra cosa (ajustes de la lista, estadísticas, conexiones), el
  contenedor sirve igual.
- Un icono de plataforma se enciende solo con `Connected`; «Conectando» y «Reconectando» se ven apagados, y el tooltip
  dice cuál es el caso.
- El número de mensajes es el de los guardados, sin mirar el filtro.
- Los iconos de marca vienen de Simple Icons y no de Lucide, que ya no los incluye.

## Verificación

- `cargo fmt --all --check` y `cargo xtask docs-check`.
- No ejecutado, lo ejecuta el autor: compilación, `clippy -D warnings`, pruebas (hay nuevas en `assets.rs` y
  `models.rs`) y verlo en pantalla. Las API se comprobaron leyendo `gpui-component 0.12.0` y `gpui-kit-assets 0.12.0`.

Al compilar el autor, `press.rs` usaba `Styled::w_full` con `Styled` importado solo como `_`; se cambió por una
clausura. El resto de `syon-ui` quedó pendiente de ese error.

## Riesgos conocidos

- Si un icono sale en blanco, mirar que `AppAssets` esté registrado y que la ruta sea la de `assets.rs`.
- Los SVG de marca no tienen `currentColor`; GPUI los pinta con el color de texto, que debería bastar.
- Falta confirmar que el tooltip no tape la barra al estar pegada al borde de arriba.

## Firma

Firmado: Claude-B · 2026-12-09 · base c69d648 · parches 0001 a 0003 · concluido
