# WT-0.10.1_20: decisión sobre el diseño 030 y propuesta de mensajes periódicos (diseño 031)

## Contexto

El autor revisó el [diseño 030](../designs/030-importar-configuracion-de-minikick.md): aceptó D1 a D5 y cambió D6 y D7.
No se importan los ajustes, las playlists ni los widgets, porque cada usuario los configura a su gusto, y los
temporizadores sí, para lo cual SYON tiene que crearlos. Esta entrega solo toca documentación. Base: `93cfb26`.

## Qué se hizo

- Diseño 030 pasa a **Aceptado** con el alcance nuevo: recompensas, comandos propios y comandos integrados, y los
  temporizadores cuando exista el diseño 031. Se quitan de «Qué se importa» los ajustes, las playlists y los widgets y
  se explican en «Qué no se importa».
- [Diseño 031](../designs/031-mensajes-periodicos.md) (Propuesto): mensajes periódicos para SYON, con nueve decisiones y
  su plan de parches.
- `docs/estado.md`: P134 pasa a hechos; se abren P135 (aceptar el 031), P136 (implementar el 030) y P137 (implementar el
  031).

## Hallazgo que condiciona el diseño 031

SYON no sabe si el canal está en directo ni qué categoría tiene: no consulta ese dato a Kick ni a Twitch. Por eso el
modelo de MiniKick (`interval_online` e `interval_offline`, `categories` y `keywords`) no se puede copiar tal cual: el
diseño propone un solo intervalo y, al importar, deja desactivados los temporizadores que traen categoría o palabras clave
(en la muestra, «Valorant»).

## Archivos afectados

`docs/designs/030-importar-configuracion-de-minikick.md`, `docs/designs/031-mensajes-periodicos.md`,
`docs/designs/README.md`, `docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y
`docs/walkthroughs/WT-0.10.1_20.md`.

## Interpretaciones a confirmar

- «Las configuraciones» se entendió como el bloque `settings` de MiniKick (voz, música, chat del overlay y demás). Los
  comandos integrados (`!sr`, `!vol`, `!so`…) se siguen importando porque son comandos, no ajustes. Si el autor los quiere
  fuera, se quitan de D6.

## Verificación

- Sin código ni dependencias nuevas: no se ejecutó ninguna comprobación de Rust. `docs-check` no se ejecutó (sin `cargo`
  en este entorno); los enlaces relativos de los diseños se comprobaron a mano.

## Firma

Firmado: Claude-B · 2026-12-19 · base 93cfb26 · parches 0001 a 0003 · falta que el autor acepte o corrija el diseño 031 (P135)
