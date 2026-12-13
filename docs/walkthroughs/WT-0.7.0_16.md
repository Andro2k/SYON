# WT-0.7.0_16

## Contexto

Tras [WT-0.7.0_15](WT-0.7.0_15.md) (solver de ejs y TV Samsung) quedaban los pasos 3 y 4 de P97: la sesión de YouTube Music y el
PO token. Los dos necesitan un navegador embebido que SYON no tiene. El autor pidió dejarlos preparados «por si acaso» y solo en
papel; no hay código en este cambio. Para dimensionarlos se leyó el crate de webview de Sonora, el trait `Minter` y su manejo de
cookies, solo para extraer ideas.

Base: los parches de WT-0.7.0_13 a WT-0.7.0_15 aplicados.

## Cambios

- [Diseño 017](../designs/017-sesion-y-po-token-de-youtube.md) (Propuesta): objetivo, criterio de entrada, lo que hace Sonora,
  diez decisiones propuestas (solo Windows con WebView2, adaptador `syon-webview-windows`, dos puertos en `syon-app`, sesión como
  secreto, inicio de sesión pedido por el usuario, minter en una ventana oculta, cliente `WEB_REMIX`, token de arranque en
  frío como paso previo opcional), plan de seis parches, criterio de salida, términos de YouTube y riesgos.
- [ADR-0047](../adr/0047-webview-para-la-sesion-y-el-po-token-de-youtube.md) (Propuesta): adoptar WebView2 en un adaptador
  propio, con las alternativas descartadas (`wry`, pegar cookies, CEF, no hacer nada).
- Las filas de sus índices y la fila de P97 en `docs/estado.md`.

## Parches

0001 reserva el frente; 0002 diseño y ADR; 0003 este cierre.

## Archivos afectados

`docs/designs/017-sesion-y-po-token-de-youtube.md` y `docs/designs/README.md`,
`docs/adr/0047-webview-para-la-sesion-y-el-po-token-de-youtube.md` y `docs/adr/README.md`, `docs/estado.md` y este walkthrough.

## Verificación

Ejecutado: `cargo xtask docs-check`. No hay código que compilar ni probar.

## Riesgos conocidos

- Lo que describe el diseño sobre BotGuard, la atestación y la convivencia de WebView2 con el bucle de GPUI **no está
  probado**: sale de leer Sonora y de lo que se sabe de estos sistemas. Es lo primero que habría que comprobar en Windows.
- Los dos documentos son Propuesta: nada de esto es una decisión hasta que el autor la acepte.

## Qué falta

Con WT-0.7.0_14 y WT-0.7.0_15 aplicados, el registro de P66 decide: si algún cliente sin token sirve el audio, P97 se cierra y
los documentos quedan como referencia; si no, el autor acepta o ajusta el diseño y se empieza por el parche 1 del plan.

## Firma

Firmado: Claude-B · 2026-12-12 · base 207d996 · parches 0001 a 0003 · concluido
