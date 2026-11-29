# kick-console (prototipo)

Prototipo de consola que escucha el chat y los eventos de un canal de Kick y
envía mensajes con OAuth 2.1. Es una referencia ejecutable fuera del
workspace (ADR-0003): su código se migra por partes a `syon-domain` y
`syon-platform-kick` en F1-F2 y la carpeta se elimina al alcanzar paridad.

Descripción técnica completa: [WT-0.1.0_01](../../docs/walkthroughs/WT-0.1.0_01.md).

## Hacia dónde se migra

El prototipo es la referencia ejecutable de la que salen los crates reales; su código pasa por partes al workspace y la carpeta se elimina al alcanzar paridad.

```mermaid
flowchart LR
    kick(["Kick<br/>chat, feed y OAuth"]):::ext
    subgraph proto["prototypes/kick-console, fuera del workspace"]
        pe["events.rs"]:::bin
        po["oauth.rs"]:::bin
        pr["realtime.rs"]:::bin
    end
    subgraph ws["workspace"]
        domain["syon-domain"]:::dom
        pk["syon-platform-kick"]:::adp
    end
    kick --> proto
    pe -.->|"tipos de evento"| domain
    pe -.->|"traducción"| pk
    po -.->|"inicio de sesión"| pk
    pr -.->|"feed en tiempo real"| pk
    proto -.->|"se elimina al alcanzar paridad"| fin(["carpeta eliminada"]):::todo

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Uso

Desde esta carpeta:

```text
cp .env.example .env        # completar KICK_CLIENT_ID y KICK_CLIENT_SECRET
cargo run -- <canal> --raw  # solo escuchar
cargo run -- --login        # iniciar sesión OAuth
```

`.env` se busca en la carpeta actual y en las superiores, así que también
funciona un `.env` en la raíz del repositorio. El archivo de tokens
(`.kick_tokens.json`) se crea en la carpeta desde la que se ejecuta.
