# WT-0.10.1_21: aceptación del diseño 031 de mensajes periódicos

## Contexto

El autor revisó el [diseño 031](../designs/031-mensajes-periodicos.md) y precisó que para los temporizadores no hace falta
saber la categoría ni el título del directo: solo que envíen un mensaje cada cierto tiempo, indicando en qué plataforma.
Esta entrega solo toca documentación. Base: `7862b00`.

## Qué se hizo

- Diseño 031 pasa a **Aceptado**. D3 (sin estado del directo) queda confirmada y con título y categoría fuera del
  alcance; D1 exige al menos una plataforma (por defecto, las dos) y la lista de la pantalla muestra en cuáles envía cada
  temporizador; D8 cambia: los temporizadores del respaldo con `categories` o `keywords` se importan igual, sin ese filtro
  y con aviso, en lugar de quedar desactivados.
- Diseño 030: la fila de temporizadores sigue lo mismo.
- `docs/estado.md`: P135 pasa a hechos; P137 queda libre, sin condición previa.

## Interpretación a confirmar

- Se entendió la respuesta del autor como la aceptación del diseño 031 completo, con esas precisiones. Si algún punto de
  D1 a D9 no era el esperado, se corrige en el diseño antes de implementar.
- Consecuencia asumida: el temporizador «Valorant» de la muestra, que solo debía salir con VALORANT o Minecraft, mandará su
  mensaje con cualquier juego.

## Archivos afectados

`docs/designs/030-importar-configuracion-de-minikick.md`, `docs/designs/031-mensajes-periodicos.md`,
`docs/designs/README.md`, `docs/estado.md`, `docs/pendientes-hechos.md`, `docs/frentes-hechos.md` y
`docs/walkthroughs/WT-0.10.1_21.md`.

## Verificación

- Sin código ni dependencias nuevas: no se ejecutó ninguna comprobación de Rust. `docs-check` no se ejecutó (sin `cargo`
  en este entorno); los enlaces relativos se comprobaron a mano.

## Firma

Firmado: Claude-B · 2026-12-19 · base 7862b00 · parches 0001 a 0003 · diseños 030 y 031 aceptados: quedan P136 (importador) y P137 (temporizadores)
