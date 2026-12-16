# syon-storage-toml

Adaptador del puerto `SettingsStore` de [`syon-app`](../syon-app/README.md) sobre un archivo
`settings.toml`. Es el único crate que conoce el formato TOML y `serde`; traduce desde y hacia el
modelo plano `Settings` (ver [ADR-0008](../../docs/adr/0008-configuracion-toml.md) y el
[diseño 001](../../docs/designs/001-nucleo-dominio-eventos.md), secciones 5 y 7).

## Cómo se conecta

El engine habla con el puerto `SettingsStore`; este crate lo implementa sobre `settings.toml` y es el único que conoce TOML y `serde`.

```mermaid
flowchart TB
    engine["syon-engine<br/>resuelve la ruta"]:::eng
    port["SettingsStore<br/>puerto de syon-app"]:::app
    impl["TomlSettingsStore"]:::adp
    file[("settings.toml")]:::ext
    engine -->|"load · save"| port
    port --> impl
    impl --> file
    subgraph load["load"]
        l0{"¿existe el archivo?"}:::bin
        l1{"¿contenido válido?"}:::bin
        d["Settings::default, sin escribir nada"]:::adp
        ok["Settings: lo ausente toma su valor por defecto<br/>y lo desconocido se ignora"]:::adp
        inv["SettingsError::Invalid con la ruta y la clave<br/>no escribe nada"]:::ext
        l0 -->|"no"| d
        l0 -->|"sí"| l1
        l1 -->|"sí"| ok
        l1 -->|"no"| inv
    end
    subgraph save["save, serializado dentro del proceso"]
        s1["crea la carpeta si falta"]:::adp
        s2["escribe un temporal en la misma carpeta"]:::adp
        s3["lo sincroniza"]:::adp
        s4["lo renombra sobre el destino"]:::adp
        s5["el archivo anterior queda intacto<br/>y el temporal se borra"]:::ext
        s1 --> s2 --> s3 --> s4
        s2 -.->|"si algo falla"| s5
    end
    impl --> load
    impl --> save
    inv -.->|"decide el engine"| apartar["aparta settings.toml.invalid y usa los valores por defecto"]:::eng

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

- Implementa `SettingsStore` con `TomlSettingsStore`.
- `load`: archivo ausente devuelve `Settings::default()` sin escribir nada; las claves ausentes
  toman su valor por defecto y las desconocidas se ignoran.
- `load` con contenido ilegible (TOML roto, no UTF-8, tipo incorrecto o nivel desconocido) devuelve
  `SettingsError::Invalid` con la ruta y, cuando se conoce, la clave (`logging.level: …`). Nunca
  escribe, así que el archivo no se sobrescribe.
- `save`: crea la carpeta si falta, escribe un temporal en la misma carpeta, lo sincroniza y lo
  renombra sobre el destino. Si falla, el archivo anterior queda intacto y el temporal se borra.
  Los guardados del proceso se serializan: varios `save` a la vez, desde hilos o desde distintas
  instancias del adaptador, no fallan y gana el último en entrar.
- Conserva `schema_version` y `[logging].level` en la ida y vuelta.
- Conserva `[chat]` con prefijo, comandos, alias, plataformas de origen y destinos, rol mínimo,
  exclusiones de usuario, frases y límites. La sección es opcional al leer archivos anteriores;
  valores inválidos devuelven `SettingsError::Invalid` sin modificar el original.
- Conserva `[tts]` (con `[tts.supertonic]`, `[tts.audio]` y, opcionales, `[tts.windows]` y `[tts.edge]`): motor,
  filtros, límites, voz, velocidad y volumen. Ausente, deja la voz apagada. Los rangos (`max_chars`,
  `queue_size`, `timeout_seconds`, `speed`, `volume`), el rol y las plataformas se validan como en `[chat]`:
  un valor inválido devuelve `Invalid` con la clave.
- Conserva `[music]` (con `[music.commands]`): encendido, volumen, límites de la cola, duración y tamaño máximos
  de una pista, cola persistente y nombres de los comandos. Ausente, deja la música apagada. Los rangos y los
  nombres (una palabra, sin repetirse entre sí) se validan como en `[overlay]`; un valor inválido descarta solo
  esa sección con un aviso que nombra la clave ([ADR-0028](../../docs/adr/0028-un-valor-invalido-descarta-solo-su-seccion.md)).
- Conserva `[ui]` (ADR-0044): `theme`, `language` (ambos `"system"` por defecto) y `keep_in_background`. Un tema o un idioma que ya no existe no descarta la sección; solo la descartan un tipo incorrecto o un texto vacío.

## Qué no hace

- No decide dónde vive el archivo: la ruta llega por constructor; `syon-engine` la resuelve (ADR 0009).
- No guarda el estado de ejecución, solo preferencias, ni secretos.
- No conserva comentarios ni el orden del archivo al guardar, y no migra entre versiones de esquema.
- No decide qué hacer ante un `Invalid`: lo decide el engine, que aparta el archivo y no guarda
  valores por defecto encima ([ADR-0010](../../docs/adr/0010-arranque-del-engine.md)).
- No usa `thiserror`: los errores son los de `syon-app`.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `TomlSettingsStore::new(ruta)` | Crea el adaptador para ese archivo; no toca el disco |
| `TomlSettingsStore::path()` | Ruta del archivo de ajustes |
| `impl SettingsStore` | `load` y `save` según el contrato del puerto |

Dependencias: `syon-app`, `syon-domain`, `toml` y `serde` (con `derive`).
