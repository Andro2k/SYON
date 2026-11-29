# syon-domain

Tipos puros del dominio de SYON: los eventos que entregan las plataformas de
streaming, los usuarios y la marca de tiempo. Es la base de la que dependen
todos los demás crates (ver [ADR-0003](../../docs/adr/0003-arquitectura-hexagonal-workspace.md)).

## Cómo se conecta

`syon-domain` es la base del workspace: no depende de ningún otro crate y todos los demás lo usan, directa o indirectamente. Primero, los tipos que define; después, quién depende de quién.

### Modelo

```mermaid
flowchart TB
    Event["Event"]:::dom
    Platform["Platform<br/>Kick · Twitch"]:::dom
    Timestamp["Timestamp<br/>ms Unix UTC"]:::dom
    Kind["EventKind"]:::dom
    Chat["ChatMessage"]:::dom
    Otros["ChatMessageDeleted · UserBanned<br/>Subscription · GiftedSubs · RewardRedeemed<br/>Followed · FollowersUpdated<br/>StreamStarted · StreamEnded · Unknown"]:::dom
    User["User"]:::dom
    Id["MessageId"]:::dom
    Roles["ChatRoles<br/>broadcaster · moderator · vip · subscriber"]:::dom
    Event --> Platform
    Event --> Timestamp
    Event --> Kind
    Kind -->|"Chat"| Chat
    Kind -->|"el resto"| Otros
    Chat --> User
    Chat --> Id
    Chat --> Roles

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

### Dependencias del workspace

```mermaid
flowchart TB
    bin["syon<br/>binario"]:::bin
    engine["syon-engine"]:::eng
    kick["syon-platform-kick"]:::adp
    twitch["syon-platform-twitch"]:::adp
    toml["syon-storage-toml"]:::adp
    cred["syon-storage-credentials"]:::adp
    kokoro["syon-tts-kokoro"]:::adp
    rodio["syon-tts-rodio"]:::adp
    app["syon-app<br/>puertos"]:::app
    domain["syon-domain"]:::dom
    bin --> engine
    engine --> kick
    engine --> twitch
    engine --> toml
    engine --> cred
    engine -.->|"aún no: llega con el trabajador del TTS"| kokoro
    engine -.-> rodio
    kick --> app
    twitch --> app
    toml --> app
    cred --> app
    kokoro --> app
    rodio --> app
    app --> domain

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

Se omiten las flechas hacia `syon-domain` de los demás crates: el binario, el engine y los adaptadores de plataforma y almacenamiento también lo usan; solo los dos de TTS dependen únicamente de `syon-app`. La dirección de las flechas la hace cumplir `cargo xtask arch-check`.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

- Define `Platform`, `User`, `Timestamp`, `Event`, `EventKind`, `ChatMessage`, `ChatRoles` y
  `MessageId` (diseño en [001](../../docs/designs/001-nucleo-dominio-eventos.md), sección 4).
- Convierte un `std::time::SystemTime` en `Timestamp` de forma pura.

## Qué no hace

- No hace I/O, no es asíncrono y no lee el reloj: quien publica un evento llama a
  `SystemTime::now()` y pasa el resultado.
- No tiene dependencias externas ni de otros crates del workspace.
- No conoce el formato de ninguna plataforma: el JSON original se queda en cada adaptador.
- `ChatMessage` conserva el nombre visible, el id opcional de autor, roles normalizados y si se sabe
  que el autor es la cuenta propia.

## API pública

| Tipo | Para qué sirve |
|------|----------------|
| `Platform` | Plataforma de origen (`Kick`, `Twitch`) |
| `User` | Persona que escribe o actúa, por nombre visible |
| `Timestamp` | Milisegundos Unix en UTC, ordenable |
| `MessageId` | Identificador de un mensaje de chat |
| `ChatMessage` | Mensaje de chat con id, autor, identidad opcional, roles y texto |
| `ChatRoles` | Roles conocidos: broadcaster, moderator, vip y subscriber |
| `Event` | Plataforma, hora de recepción y `EventKind` |
| `EventKind` | Qué ocurrió: chat, borrado, ban, suscripción, recompensa, directo... |
