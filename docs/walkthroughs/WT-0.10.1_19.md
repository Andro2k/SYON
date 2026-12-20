# WT-0.10.1_19: diseño para importar la configuración de MiniKick (diseño 030)

## Contexto

El autor pidió poder importar a SYON la configuración de MiniKick para no repetirla a mano, y adjuntó un respaldo
exportado por MiniKick 1.6.9. Esta entrega es solo el diseño: no cambia código. Base: `2aee57e`. Los números
`WT-0.10.1_16` a `_18` los tomaron otros frentes mientras se hacía, así que este es el `_19`.

## Qué se hizo

- Se leyó la estructura del respaldo sin volcar valores sensibles: `_metadata`, `settings` (97), `rewards` (48),
  `commands` (27), `spam_filters`, `timers`, `schedules`, `widgets`, `playlists` y `alerts`.
- Se contrastó cada bloque con lo que SYON ya guarda: `NewMapping` (recompensas), `ChatCommand` y `BuiltinRule`
  (comandos), `TtsSettings`, `MusicSettings`, `OverlayChatSettings`, `OverlayWidgetsSettings` y `Playlist`.
- [Diseño 030](../designs/030-importar-configuracion-de-minikick.md) (Propuesto): tabla de equivalencias, lo que no se
  importa y por qué, decisiones D1 a D7 y plan de parches. Se abre P134 para que el autor lo acepte o corrija.

## Hallazgos que condicionan el diseño

- Las URL de `webhook_endpoints` van cifradas con DPAPI de Windows (`enc:v1:…`): solo la cuenta que exportó puede
  descifrarlas, así que no se pueden importar.
- Las 48 recompensas son 24 pares Kick y Twitch con el mismo nombre y medio: encajan con la clave (plataforma, título) de
  SYON. Todas las rutas son absolutas (`C:/Users/…`).
- Los cuatro comandos con expresión regular no usan *look-around* ni referencias hacia atrás, así que compilan con el
  motor de SYON. El patrón está en el campo `aliases`.
- La plantilla del shoutout usa `{target}` y SYON usa `{channel}`: hay que traducirla.
- Sin equivalente en SYON: filtros de spam con castigo, mensajes periódicos (3 en la muestra), programación de título y
  categoría, alertas y TikTok o YouTube como plataformas.

## Archivos afectados

`docs/designs/030-importar-configuracion-de-minikick.md`, `docs/designs/README.md`, `docs/estado.md`,
`docs/frentes-hechos.md`, `docs/walkthroughs/WT-0.10.1_19.md`.

## Verificación

- No hay código ni dependencias nuevas, así que no se ejecutó ninguna comprobación de Rust. `docs-check` no se ejecutó
  (sin `cargo` en este entorno); los enlaces relativos del diseño se comprobaron a mano.

## Riesgos conocidos

- La muestra es de un solo usuario: el formato puede tener variantes que aquí no se vieron.
- La traducción de permisos (un rol mínimo en MiniKick, una lista de roles en SYON) queda por confirmar al implementar.

## Firma

Firmado: Claude-B · 2026-12-19 · base 2aee57e · parches 0001 a 0003 · diseño propuesto: falta que el autor lo acepte o lo corrija (P134)
