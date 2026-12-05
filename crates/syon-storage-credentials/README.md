# syon-storage-credentials

Adaptador del puerto `CredentialStore` de [`syon-app`](../syon-app/README.md) sobre un archivo
`credentials.toml`. Guarda los tokens OAuth de cada plataforma, separados de los ajustes (ver
[ADR-0012](../../docs/adr/0012-almacen-de-credenciales.md) y el
[diseño 002](../../docs/designs/002-plataformas-kick-twitch.md), sección 5).

## Cómo se conecta

Los `TokenManager` de Kick y de Twitch guardan y recuperan sus tokens por el puerto `CredentialStore`; este crate lo implementa sobre `credentials.toml`, separado de los ajustes.

```mermaid
flowchart TB
    kick["TokenManager<br/>syon-platform-kick"]:::adp
    twitch["TokenManager<br/>syon-platform-twitch"]:::adp
    engine["syon-engine<br/>resuelve la ruta"]:::eng
    port["CredentialStore<br/>puerto de syon-app"]:::app
    impl["TomlCredentialStore"]:::adp
    file[("credentials.toml<br/>una sección por plataforma<br/>permisos 0600 en Unix")]:::ext
    kick -->|"load · save · clear"| port
    twitch -->|"load · save · clear"| port
    engine -.->|"ruta"| impl
    port --> impl
    impl --> file
    subgraph guardar["save o clear, serializados dentro del proceso"]
        g1["lee el archivo"]:::adp
        g2["cambia solo la sección de esa plataforma"]:::adp
        g3["escribe un temporal en la misma carpeta<br/>con 0600 desde el primer byte"]:::adp
        g4["lo sincroniza y lo renombra"]:::adp
        g5["el archivo anterior queda intacto"]:::ext
        g1 --> g2 --> g3 --> g4
        g3 -.->|"si algo falla"| g5
    end
    impl --> guardar

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

Un `credentials.toml` ilegible da `CredentialError::Invalid` con la ruta y la línea, sin copiar el contenido, y ni `save` ni `clear` lo sobrescriben.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

- Implementa `CredentialStore` con `TomlCredentialStore`: `load`, `save` y `clear` por plataforma.
- El archivo tiene `schema_version` y una sección por plataforma (`[kick]`, `[twitch]`). Solo el
  `access_token` es obligatorio; las claves desconocidas se ignoran.
- `save` y `clear` leen el archivo, cambian la sección de esa plataforma y lo reescriben con un
  temporal en la misma carpeta que se sincroniza y se renombra. Las demás secciones no se tocan y, si
  falla, el archivo anterior queda intacto. Los guardados del proceso se serializan.
- En Unix el archivo queda con permisos `0600` desde antes de escribir el primer byte.
- Un archivo ilegible (TOML roto, no UTF-8, tipo incorrecto) devuelve `CredentialError::Invalid` con
  la ruta y la línea, **sin copiar el contenido**, y nunca se sobrescribe: ni `save` ni `clear` lo
  tocan.

## Qué no hace

- No decide dónde vive el archivo: la ruta llega por constructor; `syon-engine` la resuelve.
- No cifra los tokens: confía en los permisos del archivo y de la carpeta del usuario. En Windows no
  cambia las ACL; hereda las de la carpeta del perfil.
- No renueva tokens ni conoce OAuth: eso es de cada adaptador de plataforma.
- No imprime tokens: ni `Debug` ni los errores los incluyen.

## API pública

| Elemento | Para qué sirve |
|----------|----------------|
| `TomlCredentialStore::new(ruta)` | Crea el adaptador para ese archivo; no toca el disco |
| `TomlCredentialStore::path()` | Ruta del archivo de credenciales |
| `impl CredentialStore` | `load`, `save` y `clear` según el contrato del puerto |

| `TomlWebhookStore::new(ruta)` | Crea el adaptador de los destinos de webhooks para ese archivo; no toca el disco |
| `TomlWebhookStore::path()` | Ruta del archivo de destinos |
| `impl WebhookEndpointStore` | `load` y `save` (la lista entera) según el contrato del puerto |

Dependencias: `syon-app`, `syon-domain`, `toml` y `serde` (con `derive`).

## Los destinos de webhooks (`webhooks.toml`)

Desde F8 ([diseño 014](../../docs/designs/014-webhooks-salientes.md), [ADR-0035](../../docs/adr/0035-webhooks-salientes-con-hmac-y-reqwest.md))
el crate guarda también los destinos de los webhooks salientes, en `webhooks.toml` junto a `credentials.toml`. Contienen
direcciones (la de Discord lleva su token en la ruta) y secretos de firma, por eso viven aquí y no en `settings.toml`.

- Una tabla `[[webhook]]` por destino, con `id`, `name`, `url`, `events` y, opcionales, `format` (`generic` por defecto),
  `platforms` (`kick` y `twitch` por defecto), `secret` y `enabled` (verdadero por defecto). El archivo lleva
  `schema_version` y una cabecera que avisa de que no se comparta.
- `load` valida cada destino y la lista entera con las reglas de `syon-app` (`validate_endpoints`): al menos un evento y
  una plataforma, `https` y sin secreto en Discord, sin identificadores ni nombres repetidos. Un fallo nombra el destino
  («destino 2 («Casa»): …») y **no copia la dirección ni el secreto**; el valor ajeno que cita (un evento desconocido)
  va recortado.
- `save` escribe la lista completa con el mismo temporal privado, sincronizado y renombrado que las credenciales, con
  `0600` en Unix. Una lista inválida no se escribe y un archivo ilegible no se sobrescribe. Los guardados del proceso se
  serializan junto con los de las credenciales.
- Sin archivo, la lista está vacía. Los secretos quedan **en claro en disco**, como los tokens OAuth (ADR-0012).
