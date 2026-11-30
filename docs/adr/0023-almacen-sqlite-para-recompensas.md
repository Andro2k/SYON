# ADR-0023: SQLite para las asociaciones de recompensas

- Estado: Aceptada (2026-11-30)
- Fecha: 2026-11-30

## Contexto

El [diseño 008](../designs/008-recompensas.md) necesita guardar asociaciones entre recompensas y medios.
MiniKick usa SQLite para sus asociaciones. SYON ya usa TOML para ajustes y credenciales, pero esos archivos
no obligan a que el estado relacional de recompensas comparta el mismo formato ni el mismo adaptador.

## Decisión

Las asociaciones de recompensas se guardan en `rewards.sqlite3`, dentro de la carpeta de datos de SYON. Un
adaptador de almacenamiento separado implementará el puerto `RewardStore`; las escrituras se harán con
transacciones. La biblioteca Rust para acceder a SQLite se elegirá y documentará en otro ADR antes de añadirla.

## Alternativas consideradas

- **TOML en `syon-storage-toml`:** mantiene el formato actual de ajustes y evita una base de datos, pero no
  sigue el almacenamiento de MiniKick que pidió el autor y obliga a resolver guardados estructurados como
  sustitución de archivos completos.
- **SQLite en un adaptador separado:** sigue a MiniKick, permite actualizaciones transaccionales y mantiene
  las decisiones sobre ajustes en `syon-storage-toml` independientes.

## Consecuencias

- Se crea `syon-storage-sqlite` durante F5 para implementar `RewardStore`; el prefijo ya está reconocido
  como adaptador por `cargo xtask arch-check`.
- El archivo de asociaciones es `~/.SYON/data/rewards.sqlite3` en Linux y Windows, según
  [ADR-0020](0020-carpeta-personal-punto-syon.md).
- Esta decisión no añade todavía una dependencia. Antes de elegir una biblioteca SQLite se documentarán su
  ADR, la fila correspondiente en `docs/deps.md` y el resultado de `cargo deny`.
- La validación de cada asociación sigue aislada: un registro inválido no impide leer los demás, según el
  [diseño 008](../designs/008-recompensas.md).
