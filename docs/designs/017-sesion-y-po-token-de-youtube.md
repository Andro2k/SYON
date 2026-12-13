# Diseño 017: sesión de YouTube Music y PO token con un webview (F7)

- Estado: Propuesta (escrita el 2026-12-12 a petición del autor, «por si acaso»; **no se implementa** hasta que el registro
  de P66 lo pida y el autor la acepte)
- Fase: F7
- Fecha: 2026-12-12
- Origen: pasos 3 y 4 de P97, la opción B de P66 del [diseño 011](011-musica-y-playlists.md) (D5 y D10). El
  [ADR-0047](../adr/0047-webview-para-la-sesion-y-el-po-token-de-youtube.md) recoge la decisión de adoptar el webview.

## 1. Objetivo y alcance

Poder pedir el audio de YouTube Music **con una cuenta** (cliente `WEB_REMIX`, 256 kbps con Premium) y **con PO token**,
para el caso en que los clientes de invitado sin token ([WT-0.7.0_13](../walkthroughs/WT-0.7.0_13.md),
[WT-0.7.0_14](../walkthroughs/WT-0.7.0_14.md) y [WT-0.7.0_15](../walkthroughs/WT-0.7.0_15.md)) no basten. Las dos cosas
necesitan un navegador de verdad, porque la atestación de BotGuard no la pasa un entorno escrito a mano.

**Dentro:** una ventana de inicio de sesión que captura la sesión; una ventana oculta que mina el PO token; el cliente de
`syon-music-youtube` con sesión y token; el botón y el estado en Ajustes → Conexiones; el almacén de la sesión.

**Fuera:** otras plataformas que Windows (ver D1); listas y biblioteca de la cuenta (solo el audio); descargar o cachear
audio; el reproductor de vídeo.

## 2. Cuándo hace falta (criterio de entrada)

No se implementa por adelantado. Se empieza solo si, con los parches de WT-0.7.0_14 y WT-0.7.0_15 aplicados, el `syon.log`
de pistas reales sigue mostrando que **ningún** cliente sin token sirve el audio (las líneas `música: el cliente …` dicen
cuál falló y por qué), o que YouTube pide sesión para esas pistas. Si el 403 lo rescata otro cliente, este diseño queda
como referencia y P97 se cierra.

## 3. Qué hace Sonora (referencia de ideas, [ADR-0033](../adr/0033-licencia-gpl-3-0-or-later.md))

Se leyó su código solo para extraer ideas; no se copia nada.

- Un crate propio de **ventana de navegador nativa** (WebView2 en Windows, WebKit en macOS y Linux) con una **sesión
  desechable**: los datos de la ventana viven lo que ella, así que ningún perfil de navegador rota las cookies por detrás.
- La ventana termina cuando aparecen las **cookies de prueba** del dominio; entonces entrega la cabecera `Cookie` y se cierra.
  Hay tres usos: inicio de sesión (visible, sin script), segundo plano (oculta, con un script que deja la respuesta en una
  cookie) y comprobación (visible, para que el usuario conteste una página).
- Un inicio de sesión que acaba en una pantalla intermedia de Google puede dejar la página sin sesión; entonces se vuelve a
  cargar la dirección de inicio una vez.
- El **PO token** se pide por un trait `Minter` (`async fn mint(binding) -> Option<String>`): el cliente nunca espera una
  ventana que carga. Mientras no hay token usa un token de arranque en frío, que YouTube acepta durante el primer o segundo
  megabyte y no más; el token real lo recoge al renovar la dirección. El token va atado a un identificador (el vídeo, la
  sesión o el visitante, según lo que YouTube pida) y se reutiliza unas seis horas, dentro de las doce que dura el token de
  integridad de Google. Un fallo se retiene contra el minter entero con una espera que se duplica, para no abrir una ventana
  cada pocos segundos si Google no lo atesta.
- La sesión es una **cabecera de cookies** que se guarda en el almacén de credenciales; el cliente firma con la cookie
  `SAPISID` (o `__Secure-3PAPISID`) y pide a Google **rotar las cookies** cada pocos minutos, guardando las nuevas.

## 4. Punto de partida en SYON

- `syon-music-youtube` ya prueba clientes de invitado (VISIONOS, IOS_PRODUCER, TV Samsung y el embebido), pide un visitante,
  resuelve el script con el solver de ejs ([ADR-0046](../adr/0046-solver-de-yt-dlp-ejs.md)) y registra qué cliente sirve.
- `syon-storage-credentials` guarda tokens de Kick y Twitch ([ADR-0012](../adr/0012-almacen-de-credenciales.md)).
- Ajustes → Conexiones ([ADR-0045](../adr/0045-conexion-por-plataforma-y-reconexion-automatica.md)) ya muestra una conexión
  por plataforma, con botón y estado.
- **No hay ningún webview** en el workspace, y la interfaz es GPUI (F9).

## 5. Decisiones propuestas

- **D1. Solo Windows, con WebView2.** Es la plataforma del autor y la que tiene ya el binario (`embed-resource`). En las demás,
  el puerto responde «no soportado» y el cliente sigue sin sesión ni token. Otras plataformas serían otro diseño.
- **D2. Un adaptador nuevo, `syon-webview-windows`**, que implementa un puerto de `syon-app` y es el único crate que
  depende de WebView2 (`webview2-com` y `windows`). La ventana es de nivel superior y propia, no incrustada en la de GPUI.
- **D3. Dos puertos en `syon-app`:** `BrowserSession` (abrir la ventana de inicio de sesión y devolver la cabecera de cookies
  o el motivo: cerrada, no soportada) y `PoTokenMinter` (`mint(binding) -> Option<String>`, sin bloquear la reproducción).
  `syon-music-youtube` los recibe inyectados y no conoce el navegador.
- **D4. La sesión es un secreto.** Se guarda en el almacén de credenciales con los mismos permisos que los tokens de Kick;
  nunca va al registro, a `settings.toml` ni a un evento. Ajustes muestra solo si hay sesión y permite cerrarla (borrar).
- **D5. El inicio de sesión lo pide el usuario**, desde Ajustes → Conexiones, con un aviso claro de que usa su cuenta de
  Google y de los términos de YouTube (sección 8). Nada se abre solo.
- **D6. El minter corre en una ventana oculta** que carga una página de `youtube.com` y ejecuta un script propio de SYON
  que hace la atestación y devuelve tokens por identificador. Se abre solo cuando un cliente lo pide, se mantiene caliente
  mientras suena música y se cierra al parar. El cliente espera como mucho un par de segundos si la página ya está atestada
  y nunca si falta cargarla. Las esperas y los reintentos siguen las ideas de la sección 3.
- **D7. El cliente con sesión** es `WEB_REMIX`: firma con la cookie `SAPISID`, rota las cookies y manda el token donde
  YouTube lo pide. Se prueba **después** de los clientes sin token y solo hay sesión si el usuario la inició.
- **D8. Primero lo que no necesita navegador:** el token de arranque en frío se puede generar solo con Rust y compra un
  megabyte o dos; se considera un paso previo opcional, no una solución.

## 6. Plan de parches (tras la aceptación)

1. `syon-app`: los puertos `BrowserSession` y `PoTokenMinter`, y sus tipos de error. Pruebas con dobles.
2. `syon-music-youtube`: cliente con sesión y token contra un servidor falso (cookies, `SAPISIDHASH`, rotación, `WEB_REMIX`).
3. `syon-webview-windows`: la ventana de inicio de sesión. **Solo se puede probar en Windows.**
4. El minter en segundo plano, con el script de atestación. **Solo se puede probar en Windows y contra YouTube.**
5. Ajustes → Conexiones: botón, estado y cierre de sesión.
6. Walkthrough y estado.

Cada parche deja el repositorio compilando y en verde por sí solo; los 3 y 4 añaden dependencias de Windows y necesitan su
fila en `docs/deps.md`.

## 7. Criterio de salida

- Con una cuenta, `syon music play` reproduce pistas que antes daban 403.
- Sin sesión ni minter, todo sigue como hoy.
- La sesión nunca aparece en el registro ni en los ajustes.
- `cargo xtask verify` en verde en Windows y en Linux (el adaptador compila vacío fuera de Windows).

## 8. Seguridad, privacidad y términos

- Iniciar sesión con la cuenta de Google del streamer y usar su sesión para pedir audio **va contra los términos de YouTube**
  y puede costar la cuenta. Es una decisión del usuario, avisada (D5), y no se activa por defecto. Un cliente de invitado no
  arriesga ninguna cuenta: por eso es el primero.
- La ventana usa una sesión desechable, no el perfil del navegador del usuario.
- El script del minter es de SYON y corre solo en la ventana oculta, contra páginas de `youtube.com`.

## 9. Riesgos y pendientes

- **Hilo y bucle de mensajes:** GPUI es dueño del hilo principal en Windows y WebView2 necesita un hilo con su propio bucle de
  mensajes; hay que comprobar que conviven (un hilo dedicado con su bucle, sin tocar el de GPUI). No se ha probado.
- **La atestación de BotGuard cambia sin aviso** y no se puede probar desde un entorno sin YouTube real: puede romperse con
  cualquier versión. El minter ha de fallar sin bloquear la música.
- **Mantenimiento recurrente**, como el solver (ADR-0046): clientes, versiones y script cambian.
- **No verificable aquí:** los parches 3 y 4 los prueba el autor en Windows.
- Pendiente de decidir si la sesión se guarda cifrada con DPAPI en lugar de solo con permisos de archivo (ADR-0012).
