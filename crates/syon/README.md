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

`syon` depende de `syon-domain`, `syon-app`, `syon-engine`, `syon-ui` (para `syon ui`) y, solo para `syon rewards` y `syon webhooks`, de los adaptadores `syon-storage-sqlite` (`syon.sqlite3`), `syon-storage-credentials` (`webhooks.toml`) y `syon-webhook-reqwest` (el envío de prueba): esos comandos editan sus archivos sin arrancar el engine.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Comandos

| Comando | Qué hace |
|---------|----------|
| `syon` o `syon run` | Conecta las plataformas activadas (`[kick]` y `[twitch]` en `settings.toml`) y muestra los eventos; sale con Ctrl+C. Twitch deja antes lista la sesión: si no hay una válida imprime el enlace y espera a que autorices |
| `syon ui` | Abre la interfaz gráfica ([`syon-ui`](../syon-ui/README.md)) |
| `syon tts <texto>` | Sintetiza y reproduce una frase de prueba |
| `syon overlay urls` | Muestra las direcciones de las 14 páginas de overlay, con su token |
| `syon overlay token --regenerate` | Crea un token nuevo; las direcciones pegadas en OBS dejan de servir |
| `syon rewards available [kick\|twitch]` | Lista las recompensas de puntos que ya tiene el canal |
| `syon rewards edit <kick\|twitch> "<título>" [opciones]` | Cambia solo lo indicado de una asociación que ya existe (ver `--help`) |
| `syon login <kick\|twitch>` | Deja lista la sesión: imprime el enlace de autorización si hace falta y guarda los tokens |
| `syon music play <canción o enlace de YouTube>` | Pide la pista como el streamer, la reproduce con la música del engine y espera a que termine; sale con error si no se pudo abrir o reproducir. Funciona aunque `[music] enabled` esté apagado ([diseño 011](../../docs/designs/011-musica-y-playlists.md)) |
| `syon music playlist list ["<nombre>"]` | Muestra las playlists o, con nombre, sus pistas numeradas |
| `syon music playlist create "<nombre>"` | Crea una playlist vacía; el nombre no distingue mayúsculas |
| `syon music playlist add "<nombre>" <canción o enlace de YouTube>` | Busca la pista y la añade al final de la playlist |
| `syon music playlist remove "<nombre>" <posición>` | Quita la pista en esa posición, desde 1 |
| `syon music playlist play "<nombre>" [--first]` | La encola como pistas del streamer, por delante con `--first`, y espera a que termine; solo cuenta el tamaño de la cola |
| `syon rewards list` | Muestra las asociaciones recompensa → medio, con el aviso de las que apuntan a un archivo que no existe ([diseño 008](../../docs/designs/008-recompensas.md), sección 8) |
| `syon rewards add <kick\|twitch> "<título>" <archivo> [--volume N] [--scale N] [--pos X,Y\|--random]` | Añade la asociación o sustituye la de la misma recompensa (el título no distingue mayúsculas ni espacios de los extremos). Guarda la ruta absoluta y avisa si el archivo no existe todavía |
| `syon rewards remove <kick\|twitch> "<título>"` | Quita la asociación; falla si no existe |
| `syon webhooks list` | Muestra los destinos de webhooks (nombre, formato, estado, host, eventos, plataformas y si firman), **sin dirección ni secreto** ([diseño 014](../../docs/designs/014-webhooks-salientes.md), sección 6) |
| `syon webhooks add <nombre> --events <lista> [--format generic\|discord] [--platforms <lista>] [--generate-secret]` | Añade un destino. **La dirección se lee de la entrada estándar**, no es un argumento, para que no quede en el historial del intérprete. `--generate-secret` crea un secreto de firma de 256 bits y lo muestra una sola vez. El nombre no puede repetirse (sin distinguir mayúsculas) y avisa si la dirección usa `http` y no es de Discord |
| `syon webhooks remove\|enable\|disable\|test <nombre\|id>` | Quita, activa o desactiva un destino, o le envía un evento `test` sin pasar por la cola (funciona aunque esté desactivado) y cuenta el estado y la latencia; sale con 1 si falla |
| `syon --version`, `syon --help` | Versión y uso |

Códigos de salida: 0 correcto, 1 fallo de arranque o sin plataformas activadas, 2 uso incorrecto.
Los fallos de arranque salen por `stderr`, porque puede no haber registro todavía.

Con `syon run`, tras la línea de cada canje la consola dice si la recompensa tenía asociación (`↳ «título» tiene asociación: alerta enviada al overlay`, sin asociación con el comando para crearla, archivo ausente o fallo del overlay). `syon rewards` no arranca el engine ni las plataformas, y `syon run` lee las asociaciones solo al arrancar: un cambio hecho con `rewards` lo aplica la siguiente ejecución de `run`. `add` y `remove` no modifican nada si `syon.sqlite3` es ilegible o contiene asociaciones inválidas o repetidas, porque guardar reemplaza todo el contenido y las perdería; `list` las muestra como avisos y sigue.

`syon webhooks` tampoco arranca el engine: un `syon run` en marcha lee `webhooks.toml` al arrancar y se entera de los cambios con `/webhooks reload` en la TUI (o al reiniciarlo). En la TUI, `/webhooks list|test|enable|disable|reload` funcionan con el engine vivo (`enable` y `disable` lo recargan solos); añadir y quitar destinos solo se hace en la terminal, para que la dirección no pase por el feed ni por el historial de la TUI. Un `webhooks.toml` ilegible hace fallar cada acción sin tocarlo, y `list` y los mensajes nunca imprimen una dirección ni un secreto.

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
formato no es una API estable.
