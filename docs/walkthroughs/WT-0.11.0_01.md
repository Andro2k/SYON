# WT-0.11.0_01: preparar la versión 0.11.0

## Contexto

El autor pidió terminar la fase F10 y dejar listo el release 0.11.0. Base: `d906129` de `master`. Agente: Claude-B.

## Cambios por capa

- **Workspace:** `version` pasa a `0.11.0` en `Cargo.toml` y en las entradas propias de `Cargo.lock`.
- **Documentación:** notas en `docs/releases/v0.11.0.md`; frente anotado en `docs/estado.md` y filas antiguas en
  `docs/frentes-hechos.md`.

## Verificación

`Cargo.lock` se editó a mano (sin `cargo` en el entorno): solo cambia la versión de los paquetes del workspace.
No ejecutado: `cargo xtask verify`, compilación, pruebas, `docs-check`, `deny` ni `machete`.

## Falta (autor)

- Revisar los términos de YouTube, Kick y Twitch (ADR-0018).
- Ejecutar `cargo xtask verify`, integrar en `master`, probar el instalador del borrador y publicarlo.
- P121: ver el botón y los avisos de actualización con una versión publicada y otra mayor.
