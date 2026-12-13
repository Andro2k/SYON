# ADR-0047: Webview nativo de Windows (WebView2) para la sesión y el PO token de YouTube Music

- Estado: Propuesta (2026-12-12; la escribe Claude-B a petición del autor, «por si acaso»; no se adopta ninguna dependencia
  hasta que el autor la acepte)
- Fecha: 2026-12-12

## Contexto

Los clientes de invitado sin PO token ([ADR-0037](0037-motor-de-javascript-para-el-reproductor-incrustado.md) y
[ADR-0046](0046-solver-de-yt-dlp-ejs.md)) pueden dejar de servir el audio de algunas pistas, o de todas, cuando YouTube marca
la dirección o exige sesión. Servir con cuenta (`WEB_REMIX`) y con PO token necesita un navegador de verdad: la atestación de
BotGuard no la pasa un entorno escrito a mano, y el inicio de sesión de Google es una web con comprobaciones propias.
[Sonora](https://github.com/sonorahq/sonora) (referencia de ideas, no de código, [ADR-0033](0033-licencia-gpl-3-0-or-later.md))
lo resuelve con un crate de ventana de navegador nativa. SYON no tiene ningún webview.

## Decisión propuesta

1. SYON abre ventanas de navegador **nativas de Windows con WebView2**, con una sesión desechable que no usa el perfil del
   usuario, para dos trabajos: el inicio de sesión de YouTube Music y el minter del PO token (diseño 017).
2. Todo el código que toca WebView2 vive en un adaptador nuevo, `syon-webview-windows`, que implementa dos puertos de
   `syon-app` (`BrowserSession` y `PoTokenMinter`). Ningún otro crate depende de WebView2. Fuera de Windows, el puerto
   responde «no soportado».
3. Las dependencias nuevas, `webview2-com` y `windows`, se anotarán en `docs/deps.md` en el parche que las añada, con
   `cargo deny` en verde y sus versiones exactas.
4. La sesión es un secreto: va al almacén de credenciales ([ADR-0012](0012-almacen-de-credenciales.md)), nunca al registro ni a
   los ajustes.
5. No se implementa nada hasta que el registro de P66 con los parches de WT-0.7.0_14 y WT-0.7.0_15 muestre que hace falta.

## Consecuencias

- Una dependencia grande y específica de plataforma, que solo se puede probar en Windows y contra YouTube real.
- Usar la cuenta de Google de la persona para pedir audio va contra los términos de YouTube: se hace solo si el usuario lo
  pide, con aviso, y sin sesión todo sigue funcionando como hoy.
- La atestación de BotGuard cambia sin aviso: mantenimiento recurrente, como el solver.
- Hay que comprobar que WebView2 convive con el bucle de mensajes de GPUI (un hilo propio con el suyo).

## Alternativas

- **`wry` y `tao`** (multiplataforma): menos código propio y también cubre macOS y Linux, pero trae su propio bucle de eventos,
  que choca con el de GPUI, y dependencias grandes. Se considerará si el autor quiere más plataformas.
- **Pegar a mano la cabecera de cookies** (Sonora también lo admite): evita el navegador para la sesión, pero no da PO token,
  y la sesión sin token vuelve a recibir 403.
- **CEF o Chromium empaquetado:** cientos de megabytes y un proceso más.
- **No hacer nada y vivir sin PO token:** es lo que hay hoy y lo que se queda mientras los clientes de invitado basten.
