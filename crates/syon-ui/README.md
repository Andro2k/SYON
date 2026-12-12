# syon-ui

Interfaz gráfica de SYON (F9) con [GPUI Kit](../../docs/adr/0036-gpui-kit-para-la-interfaz.md). Es otra forma de usar el
mismo engine que la TUI del binario: recibe un `Engine` ya arrancado y abre la ventana. Solo depende de
[`syon-engine`](../syon-engine/README.md); el binario `syon` la arranca con `syon ui`. El diseño completo está en el
[diseño 016](../../docs/designs/016-interfaz-gpui-kit.md).

## Estado

`syon_ui::run(engine, credentials)` abre una ventana con el título «SYON» y termina al cerrar la última ventana; el engine vive
mientras la ventana siga abierta. La ventana tiene el armazón de la interfaz: un **riel de iconos** a la izquierda (Chat, Recompensas,
Música, Voz, Webhooks y Widgets, con Ajustes abajo) que se despliega con el botón de la barra de estado de arriba (`StatusBar`, que lleva también la miga de pan: SYON,
grupo y pantalla, y a la derecha los mensajes guardados del chat y la conexión de Kick y Twitch, que se enciende al
conectar), y la página, dentro de un marco y sin título ni subtítulo; el contenido cambia según el
`Destination` elegido. Dibujan algo el **chat** (componente `Message` de GPUI Kit con avatar, cabecera con el icono de la plataforma, iconos de rol, la hora y el avatar del usuario (de `avatars.sqlite3`, con las iniciales mientras llega), contenido y pie, filtro por plataforma con un panel lateral derecho `Sheet`, envío y emotes dibujados con su imagen, [ADR-0042](../../docs/adr/0042-imagenes-de-emotes-en-disco.md)), **Comandos** (barra de herramientas con búsqueda y alta; tabla `DataTable` con filtros de rol, plataforma y estado en las cabeceras; diálogo con las pestañas General y Avanzado), y **Recompensas** (barra de herramientas con búsqueda, filtro por plataforma, actualizar, historial y alta; cuadrícula de tarjetas recompensa → medio con edición y baja, y los canjes de la sesión en un panel lateral `Sheet`; sin miniaturas, P38) y **Widgets** (el estado del servidor de overlays, un carrusel `Carousel` de sugerencias con varios elementos a la vista, los once widgets en una cuadrícula y, al abrir uno, otra pantalla con su configuración —activarlo, su comando y sus parámetros, el rol mínimo y la apariencia comunes— y una vista previa dibujada con datos de ejemplo, más copiar su dirección o abrirla en el navegador; se guarda en `[overlay]` y se aplica al reiniciar SYON); las demás pantallas son un esqueleto que dice qué harán. Al cerrar la ventana se pide confirmación con un aviso con icono. Los eventos del canal (seguidor, suscripción, regalo, canje y directo iniciado o terminado) salen como notificaciones arriba a la derecha, sea cual sea la pantalla abierta; el chat no avisa. También avisan la conexión de una plataforma y los cambios en los comandos (creado, editado, eliminado, activado o desactivado) y en las asociaciones de recompensa (creada, editada o eliminada); se detectan comparando el estado antes y después de cada mensaje del engine, así que salen venga el cambio de la pantalla que venga o de recargar un `settings.toml` editado a mano. La pantalla de **Ajustes** (componente Settings de GPUI Kit) tiene cuatro páginas, en este orden: General (segundo plano, salir y acceso a la carpeta de configuración, al archivo de ajustes y al registro), Apariencia (tema, con acceso a la carpeta `themes` para importar temas, e idioma), Conexiones (una fila por plataforma con su estado y un botón para conectarla o desconectarla, que abre el diálogo de «Permitir acceso» de [ADR-0045](../../docs/adr/0045-conexion-por-plataforma-y-reconexion-automatica.md), y los webhooks) y Acerca de (versión, enlaces al repositorio, a la documentación y a la licencia, y créditos). Lo que se elige se guarda en `[ui]` de `settings.toml` ([ADR-0044](../../docs/adr/0044-preferencias-de-la-interfaz-y-carpeta-de-temas.md)); los temas se leen de la carpeta `themes` junto a `settings.toml`, con tres conjuntos que trae SYON, y con el segundo plano cerrar la ventana la minimiza en lugar de salir. Todos los textos salen de `assets/i18n/<idioma>/<pantalla>.ftl` (en la raíz del repositorio, [ADR-0041](../../docs/adr/0041-recursos-de-la-aplicacion-en-assets.md)) con Fluent ([ADR-0040](../../docs/adr/0040-textos-de-la-interfaz-con-fluent.md)); para añadir un idioma se crea la carpeta `assets/i18n/<idioma>/` con los mismos archivos. Usa solo los componentes y las tipografías de GPUI
Kit (sin Meslo, decisión del autor del 2026-12-07) y el tema del sistema. El puente con el bus, los modelos y las pantallas
reales llegan en los parches siguientes.

Los botones propios se envuelven con `press::pressable`, que los hunde y atenúa mientras se pulsan; un botón nuevo se
añade igual, con un id distinto.

## Estructura prevista

Capas internas, como módulos y no como crates: `app` (arranque, el único sitio que abre la aplicación), `i18n` (textos con Fluent, idioma activo y prueba de claves), `router` (los
`Destination`, lógica pura), `shell` (barra lateral, contenido y notificaciones), `toasts` (qué eventos avisan y con qué texto, lógica pura), `appearance` (el tema, el idioma y el segundo plano que salen de `[ui]`), `appearance` (el tema, el idioma y el segundo plano que salen de `[ui]`), `bridge`
(consumidor del bus con cola acotada), `models` (el estado que se dibuja) y `views` (una por pantalla).

## Dependencias de sistema

En Linux, GPUI pide las bibliotecas de desarrollo de teclado, ventanas, tipografías y gráficos: `libxkbcommon-dev`,
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`, `libxcb1-dev`, `libfontconfig-dev`, `libfreetype-dev` y
`libvulkan-dev` (la lista que usa la CI de Ubuntu). Requiere Rust 1.100 o más.
