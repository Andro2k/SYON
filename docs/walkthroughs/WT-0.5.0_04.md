# WT-0.5.0_04: sincronizar el estado de diseños y fases

## Contexto

Los diseños 002, 003 y 004 estaban implementados según `docs/estado.md`, pero sus encabezados y el
índice de diseños aún los mostraban como «Aceptado». Se añadió una regla para mantener esos estados
sincronizados y distinguir aprobación de implementación y cierre de fase.

## Cambios

- `AGENTS.md`: exige actualizar juntos el estado del diseño y su fila del índice, y revisar esos
  estados contra el avance de fase.
- `docs/designs/README.md`: define los cuatro estados y aclara que las verificaciones externas
  pendientes se registran en `docs/estado.md`.
- Diseños 002, 003 y 004 y su índice: estado actualizado a `Implementado`, con enlace al walkthrough
  de cierre correspondiente.
- `docs/estado.md`: frente cerrado.

## Parches

- `0001-docs(walkthrough): reservar sincronización de estados`.
- `0002-docs(design): sincronizar estados con el índice y la fase`.

## Archivos afectados

- `AGENTS.md`
- `docs/designs/README.md`
- `docs/designs/002-plataformas-kick-twitch.md`
- `docs/designs/003-arranque-de-plataformas-y-binario.md`
- `docs/designs/004-chat-unificado-y-envio.md`
- `docs/estado.md`
- `docs/walkthroughs/WT-0.5.0_04.md`

## Verificación

- `cargo xtask docs-check`: correcto (`docs-check: sin problemas`).
- `git diff --check`: correcto.
- No se ejecutó la suite de pruebas; el cambio solo modifica documentación e instrucciones.

## Riesgos conocidos

- Los estados del índice y de cada diseño siguen siendo texto; su sincronización depende de la regla
  nueva y de `cargo xtask docs-check`, que comprueba enlaces pero no compara los estados.

## Firma

Firmado: Codex-V · 2026-11-30 · base fec53a1 · parches 0001 a 0002 · concluido
