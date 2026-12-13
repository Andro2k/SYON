# syon-storage-sqlite

Desde [ADR-0048](../../docs/adr/0048-una-base-sqlite-y-jerarquia-de-syon.md), música, recompensas y widgets comparten
`data/syon.sqlite3` (tablas `music_*`, `reward_mappings` y `widget_*`), y `migrate_legacy` copia las bases antiguas.

Adaptador del puerto `RewardStore` de [`syon-app`](../syon-app/README.md) sobre un archivo
`syon.sqlite3`. Guarda las asociaciones recompensa → medio del [diseño 008](../../docs/designs/008-recompensas.md),
que son datos del usuario y por eso no viven en `settings.toml` (ver
[ADR-0023](../../docs/adr/0023-almacen-sqlite-para-recompensas.md) y
[ADR-0024](../../docs/adr/0024-biblioteca-sqlite-para-recompensas.md)). Es el único crate que conoce
`rusqlite`.

También implementa `MusicStore` (`SqliteMusicStore`) en esa misma base
([diseño 011](../../docs/designs/011-musica-y-playlists.md)): la cola y el volumen entre arranques, el
historial (las 1000 pistas más recientes), las playlists y las búsquedas ya resueltas (las 500 más recientes). Solo
guarda datos de pistas, nunca audio. Como los otros almacenes, abre el archivo en cada operación, escribe en una
transacción y no toca una base de una versión de esquema posterior.

## Cómo se conecta

El engine y el binario hablan con el puerto `RewardStore`; este crate lo implementa sobre SQLite y es el
único que conoce la biblioteca.

```mermaid
flowchart TB
    engine["syon-engine<br/>resuelve la ruta"]:::eng
    bin["syon rewards<br/>binario"]:::bin
    port["RewardStore<br/>puerto de syon-app"]:::app
    impl["SqliteRewardStore"]:::adp
    file[("syon.sqlite3<br/>tabla reward_mappings<br/>user_version = 1")]:::ext
    engine -->|"load"| port
    bin -->|"load · save"| port
    port --> impl
    impl --> file
    subgraph save["save: una sola transacción"]
        s1["comprueba la versión del esquema"]:::adp
        s2["borra las filas y inserta las nuevas"]:::adp
        s3["commit; si algo falla, rollback<br/>y lo anterior queda intacto"]:::adp
        s1 --> s2 --> s3
    end
    subgraph load["load: solo lectura"]
        l1{"¿existe el archivo?"}:::bin
        l2["carga vacía, sin crear nada"]:::adp
        l3["una fila inválida se descarta con un aviso<br/>y no impide cargar las demás"]:::adp
        l1 -->|"no"| l2
        l1 -->|"sí"| l3
    end
    impl --> save
    impl --> load

    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
```

Colores: azul, puertos de `syon-app` · verde, adaptador · naranja, engine · gris, binario · rojo, sistemas externos.

## Qué hace

- Implementa `RewardStore` con `SqliteRewardStore`: `load` y `save` de todas las asociaciones.
- La tabla `reward_mappings` tiene una fila por asociación: `position` (el orden), `platform` (`kick` o `twitch`),
  `title`, `media` (ruta, como texto), `volume`, `scale`, `pos_kind` (`at` o `random`) con `pos_x` y `pos_y`, y
  `duration_ms`. La versión del esquema va en `PRAGMA user_version`.
- `save` reemplaza todo el contenido en **una transacción**: si falla, las asociaciones anteriores siguen
  como estaban.
- `load` abre el archivo **solo para leer**. Una fila cuyos datos no son válidos (plataforma desconocida,
  título vacío, extensión no admitida, volumen o escala fuera de rango, posición o duración incorrectas) se
  descarta **una a una** con un aviso en español que nombra la fila y el título, pero no la ruta del medio;
  las demás se cargan.
- Sin archivo, `load` devuelve una carga vacía y no crea nada.
- Un archivo que no es una base de datos SQLite, está dañado o tiene un esquema de una versión **más nueva**
  da `RewardStoreError::Invalid` y nunca se sobrescribe: ni `load` ni `save` lo tocan.
- Espera hasta 5 segundos si otro proceso tiene la base ocupada (por ejemplo, `syon rewards` mientras corre
  `syon run`).

## Qué no hace

- No decide dónde vive el archivo: la ruta llega por constructor y `syon-engine` la resuelve.
- No comprueba que el archivo del medio exista: eso se hace al canjear (diseño 008, sección 5).
- No guarda una ruta que no sea texto UTF-8: `save` falla con `Invalid` y no escribe nada.
- La duración de una imagen se guarda en milisegundos, con un mínimo de uno.
- No migra esquemas todavía: hay una sola versión.
- No genera miniaturas (F9).

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `SqliteRewardStore::new(ruta)` | Crea el adaptador para ese archivo; no toca el disco |
| `SqliteRewardStore::path()` | Ruta del archivo |
| `impl RewardStore` | `load` y `save` según el contrato del puerto |
| `SCHEMA_VERSION` | Versión del esquema que escribe y entiende este crate |

Dependencias: `syon-app`, `syon-domain` y `rusqlite` (con `bundled` y sin funciones por defecto).
