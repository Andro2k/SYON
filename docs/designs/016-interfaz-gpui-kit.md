# Diseño 016: interfaz de escritorio con GPUI Kit (F9)

- Estado: Aceptado (el autor lo aceptó el 2026-12-06 con D1 a D9 según la recomendación; el autor superó la puerta del spike, sección 6, en Windows y en Linux el 2026-12-20, [WT-0.10.1_29](../walkthroughs/WT-0.10.1_29.md))
- Fase: F9
- Fecha: 2026-12-06
- Origen: fase F9 del [roadmap](../roadmap.md). El autor dio por cerrada F4 el 2026-12-06 y pidió el plan de F9 con
  GPUI Kit. Parte del [ADR-0005](../adr/0005-ui-gpui-directo.md) (GPUI, a validar con un spike) y del
  [ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md) (GPUI a través de `gpui-kit`). No se copia código de nadie.

## 1. Objetivo y alcance

Paridad con la fila «Interfaz de escritorio (temas, iconos, i18n)» de la [paridad](../requirements/paridad.md): una
ventana de escritorio que es un **cliente del engine**, sin lógica de negocio, para hacer con el ratón lo que hoy se
hace con `syon run`, `syon rewards`, `syon music`, `syon webhooks` y `settings.toml`.

**Dentro:**

- Chat unificado con filtro por plataforma, envío a una, a otra o a todas, y lista virtualizada.
- Estado de las conexiones, inicio de sesión de Kick y de Twitch y renovación de la identidad de Kick al cambiar de
  cuenta (P11).
- Ajustes: chat, voz, música, overlays y registro, con recarga en caliente.
- Recompensas: asociaciones, recompensas ya creadas en cada plataforma y miniaturas de los medios (P38).
- Música: ahora suena, cola, playlists y volumen, y la vista previa que la paridad reserva a la interfaz.
- Overlays: direcciones con su token, estado del servidor y una vista previa.
- Webhooks salientes (F8, ya implementada): destinos, activarlos o desactivarlos, envío de prueba y estadísticas de entrega.
- Temas, iconos y textos traducibles.

**Fuera:**

- Instalador y actualizador: son de F10. F9 solo comprueba que la compilación de lanzamiento arranca sin consola.
- Móvil y web, el entorno de extensiones en JavaScript y `gpui-shell` de GPUI Kit: no se usan.
- Quitar la TUI de `syon run` ([diseño 013](013-cli-tui-interactiva.md)): se mantiene; la interfaz es otra forma de
  usar el mismo engine.

## 2. Punto de partida en SYON

- El engine corre sin interfaz y ya expone lo que una UI necesita en `Engine`: `chat_handle`, `tts`, `music`, `bus`,
  `connection_status`, `settings`, `reload_settings`, `reload_rewards`, `list_platform_rewards`, `observe_rewards`,
  `overlay_publisher`, `overlay_addr`, `overlay_connections`, `start_platforms`, `stop_platforms`, `login` y
  `runtime_handle`, además de `reload_webhooks` y `webhook_stats` para los webhooks ([diseño 014](014-webhooks-salientes.md)).
- `arch-check` ya reconoce `syon-ui` como interfaz: depende de `syon-engine` y de `syon-app`, y el binario `syon`
  depende de `syon-ui`. No hay que tocar `xtask`.
- La gestión de asociaciones de recompensas y de destinos de webhooks (alta, baja, validación) vive hoy en el binario
  (`crates/syon/src/rewards.rs` y `webhooks.rs`), que sobre los puertos de `syon-app` aplica sus propias reglas. `syon-ui`
  no puede depender del binario: si necesita las mismas reglas, hay que subirlas al engine o a `syon-app`, con su prueba y
  en su propio parche, y que el binario las use también, para no duplicarlas.
- El texto de cada línea del feed (`events.rs`) vive en el binario `syon` y no es reutilizable desde otro crate. La UI no
  lo importa: dibuja los eventos de `syon-domain` (autor, color, roles y emotes del chat) con sus propios componentes.
- `Engine::login` bloquea el hilo y devuelve un error si se llama desde una tarea asíncrona (lo prueba
  `engine_blocking_context`): la interfaz debe llamarlo desde un hilo aparte, nunca desde el de dibujo.
- El engine posee un runtime de `tokio`; GPUI trae el suyo para su hilo principal. Los dos se hablan por canales; la UI no
  espera al engine ni el engine a la UI.

## 3. Qué es GPUI Kit

Resumido del [ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md): `gpui-kit` 0.12.0 (Apache-2.0, edición 2024) es el
crate paraguas de Longbridge; fija el GPUI que le corresponde (`=0.3.15`, familia `gpui-pre`), añade `gpui-base`
(comportamiento sin estilo), `gpui-component` (el sistema de interfaz con estilo) y los iconos Lucide. Es anterior a la
1.0, no declara su versión mínima de Rust y su destino principal es el escritorio. Lo que se comprobó en su código:
`gpui-component` incluye lista virtual, campos de texto, tablas, barra lateral, ajustes, diálogos, notificaciones, barra
de título, tema claro y oscuro y `rust-i18n`.

## 4. Arquitectura

```mermaid
flowchart LR
    plataformas["Kick y Twitch"] --> engine["syon-engine<br/>(runtime de tokio)"]
    engine -->|"bus de eventos"| puente["syon-ui · puente<br/>(suscriptor del bus)"]
    puente -->|"canal acotado"| modelos["syon-ui · modelos<br/>(estado en GPUI)"]
    modelos --> vistas["syon-ui · vistas<br/>(chat, conexiones, ajustes...)"]
    vistas -->|"órdenes: enviar, guardar, iniciar sesión"| engine
```

Un crate nuevo, **`syon-ui`**, con cuatro capas internas (módulos, no crates; YAGNI):

1. **`app`**: arranque (`gpui_kit::application()`, `gpui_kit::init`, iconos, tipografías, ventana), el único sitio que
   nombra a GPUI Kit más allá de las vistas.
2. **`bridge`**: el puente con el engine. Es un consumidor más del bus (el bus nunca bloquea): recibe los eventos por su
   cola acotada, los pasa a la UI por un canal y despierta al hilo de dibujo. Si la UI va lenta, **pierde sus propios
   eventos y los cuenta** (`SubscriberStats`), como cualquier otro consumidor; la barra de estado muestra el contador.
3. **`models`**: el estado que dibujan las vistas, en entidades de GPUI: mensajes del chat con tope, conexiones, ajustes
   en edición, recompensas, música y direcciones de los overlays. Solo guardan datos del engine; no deciden nada.
4. **`views`**: una por pantalla, sin consultas ni cálculos. Reciben el modelo y emiten órdenes.

Las órdenes largas (iniciar sesión, listar recompensas, guardar ajustes) corren fuera del hilo de dibujo, en el runtime
del engine (`runtime_handle`) o en un hilo, y devuelven su resultado por el mismo canal. `Engine::login` va en un hilo
propio por lo dicho arriba.

El binario añade el subcomando `syon ui` que arranca el engine, lo entrega a `syon-ui` y abre la ventana (D3).

### Estructura de la ventana (referencia: Sonora)

El autor pidió el 2026-12-07 que la ventana se parezca a la de [Sonora](https://github.com/sonorahq/sonora). De Sonora se
toman solo ideas, como dice `AGENTS.md`, y solo de su documentación pública y de las descripciones de sus cambios, no de
su código: una barra de título, una **barra lateral** de navegación por grupos, un **área de contenido** que cambia de
pantalla según un destino (un `enum` con historial de navegación) y una **barra inferior** con el estado de la
reproducción. En SYON:

- **Hecho (P73 y P76):** barra lateral como riel de iconos con dos grupos («En directo»: Chat y Conexiones; «Contenido»:
  Recompensas, Música, Voz, Webhooks y Overlays) y Ajustes abajo, que se despliega con el botón de la barra de estado
  de arriba (P84, `StatusBar` con la miga de pan); página dentro de un marco, sin título ni subtítulo; destinos como `enum` (`router.rs`) y esqueletos de
  pantalla.
- **Pendiente (P74):** historial con atrás y adelante, campo de filtro en la barra de título, barra inferior de estado
  (música sonando y plataformas conectadas, con datos del puente de P70). 

## 5. Pantallas y de dónde sale cada dato

| Pantalla | Qué muestra o hace | API del engine que usa |
| --- | --- | --- |
| Chat | Feed virtualizado, filtro por plataforma, envío a una o a todas | `bus` (suscriptor), `chat_handle`, `chat_platforms` |
| Conexiones | Estado de Kick y Twitch, iniciar y cerrar sesión, identidad de Kick | `connection_status`, `login`, `start_platforms`, `stop_platforms` |
| Ajustes | Chat, voz, música, overlays y registro, con aviso de lo inválido | `settings`, `reload_settings` |
| Recompensas | Asociaciones, recompensas de cada plataforma (`#N`), miniaturas | `list_platform_rewards`, `reload_rewards`, `observe_rewards` |
| Comandos | Alta, edición, activación y borrado de comandos de chat | `save_commands` |
| Música | Ahora suena, cola, playlists, volumen y vista previa | `music` (`MusicHandle`) |
| Overlays | Direcciones con token, copiar, estado, conexiones y vista previa | `overlay_addr`, `overlay_connections`, `overlay_urls` |
| Voz | Probar una frase y detenerla | `tts` (`TtsHandle`) |
| Webhooks | Destinos, activar o desactivar, enviar una prueba, estadísticas | `WebhookEndpointStore` (`syon-app`), `reload_webhooks`, `webhook_stats`, `generate_webhook_secret`, `webhook_test_event` |

Lo que hoy solo se puede hacer escribiendo en `settings.toml` o con la TUI debe poder hacerse aquí; lo que la interfaz
necesite y el engine no dé (por ejemplo, volver a resolver la identidad de Kick, P11) se pide como cambio en el engine,
en su propio parche y con su prueba, nunca se resuelve dentro de `syon-ui`.

## 6. El spike de F9

Los seis criterios del ADR-0005, cómo se prueban y qué pasa si fallan. Los criterios **1, 2, 3 y 6** son críticos.

| # | Criterio | Cómo se prueba | Aprobado si |
| --- | --- | --- | --- |
| 1 | Estabilidad de la API | `gpui-kit` fijado `=0.12.0`; compilar con el toolchain del repositorio (`1.100.1`); `cargo tree -d` sin dos familias de GPUI; leer qué cambió entre la 0.9 y la 0.12 | Compila con el toolchain del repo (o el autor acepta subirlo) y hay una sola familia de GPUI |
| 2 | Windows y Linux | Ventana con chat y ajustes en Windows (equipo del autor) y en Ubuntu (CI y a mano, X11 y Wayland si se puede) | Arranca y se maneja en ambos |
| 3 | Lista virtualizada y campos de texto reales | 10 000 mensajes sintéticos con emotes y colores; escribir con acentos, pegar y movimiento de cursor | Desplaza sin tirones y el texto se edita como en cualquier aplicación |
| 4 | Tipografía por defecto e iconos | Los iconos Lucide del paquete y la tipografía de GPUI Kit con acentos y emoji (el autor descartó Meslo el 2026-12-07) | Se ven los iconos y el texto en español sin cuadros |
| 5 | Vista previa de overlays | Ver D4 | Una de las tres vías de D4 funciona |
| 6 | Empaquetado | Compilación de lanzamiento: tamaño, arranque sin consola en Windows, icono `.ico` y `.png` | Arranca sin ventana de consola y el tamaño es asumible; el instalador es de F10 |

Si falla un criterio crítico, el autor elige entre los respaldos del ADR-0005 (Tauri, Slint, iced, egui, Qt vía
`cxx-qt`) **antes** de escribir más pantallas. Lo hecho hasta entonces (puente y modelos) no depende de GPUI y se
conserva.

## 7. Plan de parches (tras la aceptación)

Cada parche es atómico, deja `cargo xtask verify` en verde y se entrega como `git format-patch`. La cuenta es una
estimación: las pantallas pueden agruparse o dividirse al implementarlas.

1. `docs(adr)`: aceptar el ADR-0036 y el diseño 016 y decidir D1 a D9 (el autor, 2026-12-06; hecho).
2. `feat(ui)` (hecho, [WT-0.9.0_04](../walkthroughs/WT-0.9.0_04.md)): crate `syon-ui` con `gpui-kit =0.12.0`, ventana vacía y `syon ui`; fila en `docs/deps.md`, medición de
   `cargo deny`, de tiempo y de tamaño, y paquetes de sistema en la CI de Ubuntu. Si hace falta subir el toolchain o
   permitir una licencia nueva en `deny.toml`, va en un parche aparte y lo decide el autor.
3. `feat(ui)` (código hecho, [WT-0.9.0_05](../walkthroughs/WT-0.9.0_05.md); el autor lo comprobó en Windows y en Linux el 2026-12-20, P72): **spike**: lista virtualizada con 10 000 mensajes sintéticos, campo de texto e iconos (criterios 3
   y 4) y medición de la compilación de lanzamiento (6).
4. `docs(walkthrough)`: resultado del spike con una tabla de criterios y **la puerta de decisión** del autor.
5. `feat(ui)`: puente con el engine (suscriptor del bus con canal acotado, contador de eventos perdidos) y arranque y
   parada del engine; el inicio de sesión va en su hilo.
6. `feat(ui)`: pantalla de chat con **filtro por plataforma** y envío (lo que F3 dejó para la interfaz).
7. `feat(engine)` y `feat(ui)`: conexiones e inicio de sesión; volver a resolver la identidad de Kick al cambiar de
   cuenta (**P11**), con su prueba en el engine.
8. `feat(ui)`: ajustes, con `reload_settings` y el aviso de secciones inválidas.
9. `feat(ui)` (código hecho, [WT-0.9.0_21](../walkthroughs/WT-0.9.0_21.md); falta ejecutar las pruebas y mirarla el autor): recompensas con las de cada plataforma y `#N`; las **miniaturas (P38)** piden su propio ADR (biblioteca de
   imágenes y `ffmpeg` para vídeo) y van en un parche aparte (9b), justo después.
10. `feat(ui)`: música (cola, playlists, volumen), voz y webhooks (destinos, prueba y estadísticas).
11. `feat(ui)`: overlays (direcciones con token, copiar, estado) y la vista previa de D4.
12. `feat(ui)`: temas, iconos e i18n.
13. `docs(walkthrough)`: cierre de F9 con la paridad, `docs/estado.md` y la firma.

**Lo que las fases anteriores dejaron a la interfaz**, en el orden en que entra: el filtro del chat por plataforma (F3,
parche 6), la renovación de la identidad de Kick al cambiar de cuenta (P11, parche 7) y las miniaturas de los medios de las
recompensas (P38, parche 9b). Quien exporte parches de este plan hace `git fetch` y `git rebase origin/master` antes de
exportar, por si el autor aplicó mientras tanto parches de F7 o F8.

## 8. Dependencias y licencias

- Directa y nueva: `gpui-kit =0.12.0`, con un ADR (el 0035), su fila en `docs/deps.md` y `cargo deny` en verde. Se
  empieza con las funciones por defecto y se estudia reducirlas en el parche 2 (D2); `gpui-fast` queda fuera.
- Indirectas a vigilar: la familia `gpui-pre` (`=0.3.15`), `rust-i18n` y el árbol de captura de pantalla y desarrollo de
  `gpui-pre`, que `cargo deny` y `cargo machete` deben dejar pasar.
- `unsafe`: el workspace lo prohíbe en el código de SYON, no en las dependencias; `syon-ui` hereda la prohibición.
- Tipografía: solo la de GPUI Kit. Meslo Nerd Font queda fuera por decisión del autor (2026-12-07); si se retoma, su
  inclusión exige revisar su licencia y anotarla en `docs/deps.md`.

## 9. Criterio de salida

- Los seis criterios del ADR-0005 cumplidos y anotados en el walkthrough del spike.
- Cada pantalla de la sección 5 funciona contra el engine real en Windows y en Ubuntu.
- P11 resuelto, el filtro del chat por plataforma hecho y las miniaturas (P38) hechas o descartadas por el autor.
- `cargo xtask verify`, `cargo deny` y `cargo machete` en verde en Ubuntu y Windows.
- La TUI y la consola siguen funcionando como hasta ahora.

## 10. Riesgos y pendientes

- **Versión mínima de Rust**: `gpui-kit` y `gpui-pre` no declaran `rust-version`. Medido el 2026-12-06 en Linux
  ([WT-0.9.0_02](../walkthroughs/WT-0.9.0_02.md)): con `1.91.1` no compila y con `1.100.1` sí; el mínimo exacto está por
  determinar. Decidirlo es P64 (D9).
- **API inestable**: cada subida de `gpui-kit` puede romper. Se sube a mano y de una en una.
- **Árbol de dependencias grande**: más tiempo de compilación, más licencias que revisar y más posibilidad de avisos en
  `cargo deny`. Se mide, no se supone.
- **Dos ejecutores**: el de GPUI y el `tokio` del engine. Un `await` mal colocado en el hilo de dibujo congela la ventana;
  por eso todo pasa por canales acotados.
- **Sin vista web**: ver D4. La política de seguridad de los overlays (solo `127.0.0.1` y con token) no cambia.
- **Verificación**: este diseño se escribió sin compilar nada de GPUI Kit en este repositorio; todo lo dicho de la
  biblioteca sale de su documentación y de su código publicado, no de una prueba propia.

## 11. Decisiones del autor

Tomadas el 2026-12-06 (P61): el autor aceptó el diseño y el [ADR-0036](../adr/0036-gpui-kit-para-la-interfaz.md) y
decidió D1 a D9 **según la recomendación de este diseño**. Lo que cada una queda así:

- **D1**: GPUI a través de `gpui-kit =0.12.0`, con el spike como puerta (ADR-0036).
- **D2**: `gpui-component` completo; solo se estudia reducir sus funciones en el parche 2 del plan.
- **D3**: `syon ui` mientras dure F9; `syon` sin argumentos no abre la ventana.
- **D4**: vista previa de los overlays con (a) botón «abrir en el navegador» y (b) aproximación dibujada con componentes
  nativos para música y chat; sin vista web incrustada (c).
- **D5**: solo español al empezar; los textos van por Fluent (`.ftl`, [ADR-0040](../adr/0040-textos-de-la-interfaz-con-fluent.md))
  desde el principio para añadir otro idioma sin tocar las vistas. Antes iban por `rust-i18n` (ADR-0039, reemplazado).
- **D6**: tema que sigue el sistema.
- **D7**: tamaño de la ventana y filtros en una sección `[ui]` de `settings.toml`.
- **D8**: la recomendación era incluir Meslo Nerd Font en el repositorio; el 2026-12-07, tras probar el spike, el autor la
  cambió: **sin Meslo por ahora**, solo los componentes y las tipografías de GPUI Kit. El criterio 4 del ADR-0005 se juzga
  con los iconos y la tipografía por defecto.
- **D9**: este diseño no daba una recomendación explícita; se sigue lo que dice el plan (parche 2): si el spike obliga a
  subir el toolchain de `1.91.1`, el cambio va en un parche aparte y el autor confirma la versión antes de aplicarlo. No se
  pasa a un respaldo por eso solo. El autor lo confirmó el 2026-12-06: se sube a `1.100.1` ([WT-0.9.0_03](../walkthroughs/WT-0.9.0_03.md)).
