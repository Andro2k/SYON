# WT-0.4.2_23: diseño 008 de recompensas, F5 (P5)

## Contexto

Cierra la parte de diseño de P5. F5 pide paridad con «Recompensas, con miniaturas» de MiniKick, y la tabla de
paridad solo tenía esa línea. Para saber qué se pedía de verdad se leyó el código de MiniKick (`e4d7502`,
2026-11-25): almacén, servicio, canje, overlay, miniaturas y gestión remota. Base: `origin/master` en `d4eb594`.

## Cambios

- **[Diseño 008](../designs/008-recompensas.md)**, en estado «Propuesta»: qué hace MiniKick pieza por pieza,
  el modelo y los puertos de `syon-app` (`RewardKey`, `RewardMapping`, `RewardAlert`, `RewardStore`,
  `AlertOverlay`), el `RewardService` del engine, `rewards.toml`, el contrato de las miniaturas, los comandos
  `syon rewards`, un plan de siete parches y el criterio de salida.
- **Fuera de F5 a propósito:** el servidor del overlay (F6), la interfaz (F9) y la gestión remota de
  recompensas, que pide permisos nuevos y, en Twitch, solo permite editar lo que creó la misma aplicación
  (por confirmar), así que SYON no podría gestionar las recompensas creadas con MiniKick.
- **Lo que no se copia de MiniKick:** la deduplicación por cubos de 8 s (pierde canjes legítimos y deja pasar
  duplicados en el borde), las miniaturas como BLOB y mezclar datos de la plataforma con la asociación local.
- `docs/designs/README.md` (índice) y la fila de F5 de `docs/requirements/paridad.md`.

Siete decisiones quedan para el autor (D1 a D7, sección 13 del diseño): almacén, quién reproduce el medio,
gestión remota, miniaturas, deduplicación, comparación de títulos y el id de la recompensa en el evento.

## Parches

- `0004-docs-design-proponer-el-dise-o-008-de-recompensas-F5.patch`
- `0005`, el cierre con los walkthroughs 22 y 23 y `docs/estado.md`.

## Archivos afectados

`docs/designs/008-recompensas.md`, `docs/designs/README.md`, `docs/requirements/paridad.md` y `docs/estado.md`.

## Verificación ejecutada

- `cargo xtask docs-check` sin problemas con los parches aplicados. Los enlaces relativos del diseño se
  comprobaron uno a uno. No hay código: ninguna otra comprobación aplica.

## Límites

- Los endpoints, permisos y la restricción de `client_id` de Twitch y Kick para gestionar recompensas salen
  del código de MiniKick y de mi conocimiento de sus API, **no de su documentación oficial**: el diseño los
  marca «por confirmar».
- Lo que MiniKick hace con `pos_x` y `pos_y` (píxeles) y la cola de 50 alertas se leyó en su `rewards.html`;
  no se ejecutó MiniKick.
- Un canje trae solo el título (sin id de recompensa), así que renombrar la recompensa en la plataforma rompe
  la asociación sin aviso. Está anotado como riesgo y como D7.

## Firma

Firmado: Claude-D · 2026-11-29 · base d4eb594 · parches 0001 a 0005 · concluido (el diseño está entregado; su aceptación y el código quedan en P27 y P28)
