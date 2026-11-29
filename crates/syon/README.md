# syon

Binario de consola de SYON. Arranca el [`syon-engine`](../syon-engine/README.md), conecta las
plataformas activadas en `settings.toml` e imprime una línea por evento hasta que se pulsa Ctrl+C.
Es el único crate, junto con el engine, que puede nombrar adaptadores (ver
[ADR-0003](../../docs/adr/0003-arquitectura-hexagonal-workspace.md)) y el único que toca el entorno.
Su diseño está en el [diseño 003](../../docs/designs/003-arranque-de-plataformas-y-binario.md).

## Cómo se conecta

El binario es solo la capa de consola: toca el entorno y la terminal y delega todo en `syon-engine`.

```mermaid
flowchart TB
    persona(["Persona en la consola"]):::ext
    subgraph bin["syon"]
        run["syon run"]:::bin
        login["syon login kick o twitch"]:::bin
        input["chat_input<br/>@kick · @twitch + texto"]:::bin
        salida["events<br/>una línea por evento a stdout"]:::bin
    end
    engine["syon-engine"]:::eng
    plat(["Kick y Twitch"]):::ext
    persona --> run
    persona --> login
    persona -->|"escribe líneas"| input
    run -->|"Engine::start y las plataformas activadas"| engine
    login -->|"sesión lista y tokens guardados"| engine
    input -->|"ChatHandle: enviar"| engine
    engine -->|"eventos"| salida
    salida --> persona
    engine <-->|"conectores y emisores"| plat

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

`syon` solo depende de `syon-domain` y `syon-engine`: nunca nombra un adaptador directamente.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Comandos

| Comando | Qué hace |
|---------|----------|
| `syon` o `syon run` | Conecta las plataformas activadas (`[kick]` y `[twitch]` en `settings.toml`) y muestra los eventos; sale con Ctrl+C. Twitch deja antes lista la sesión: si no hay una válida imprime el enlace y espera a que autorices |
| `syon login <kick\|twitch>` | Deja lista la sesión: imprime el enlace de autorización si hace falta y guarda los tokens |
| `syon --version`, `syon --help` | Versión y uso |

Códigos de salida: 0 correcto, 1 fallo de arranque o sin plataformas activadas, 2 uso incorrecto.
Los fallos de arranque salen por `stderr`, porque puede no haber registro todavía.

## Credenciales de la aplicación

Se incrustan al compilar con las variables `SYON_KICK_CLIENT_ID`, `SYON_KICK_CLIENT_SECRET`,
`SYON_TWITCH_CLIENT_ID` y `SYON_TWITCH_CLIENT_SECRET`
([ADR-0018](../../docs/adr/0018-credenciales-de-aplicacion-incrustadas.md)); compilar sin ellas
funciona. En ejecución, las mismas variables del entorno ganan a lo incrustado. La elección es por
pareja (`client_id` y `client_secret` de la misma procedencia) y una pareja de entorno a medias es un
error. Los mensajes nombran las variables, nunca su valor.

## Salida de eventos

`<hora UTC> <plataforma> <resumen>`, una línea por evento, a `stdout`. El texto lo escribe cualquiera,
así que se eliminan los caracteres de control y los de formato bidireccional antes de imprimirlo. El
formato no es una API estable: la interfaz de F9 lo sustituye.
