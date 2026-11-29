# syon-tts-rodio

Adaptador del puerto `AudioPlayer` de [`syon-app`](../syon-app/README.md) con `rodio` (ver
[ADR-0022](../../docs/adr/0022-reproduccion-de-audio-con-rodio.md) y el
[diseño 006](../../docs/designs/006-tts.md)). Es el único crate que conoce `rodio`.

## Cómo se conecta

La voz recorre dos adaptadores: el de Kokoro convierte el texto en un WAV y este lo hace sonar.

```mermaid
flowchart LR
    chat(["Mensaje de chat"]):::ext
    subgraph pendiente["syon-engine, pendiente: parche 6 del diseño 006"]
        worker["cola · filtros · límites<br/>trabajador del TTS"]:::todo
    end
    set1["[tts.kokoro]<br/>programa · modelo · voz · velocidad"]:::app
    set2["[tts.audio]<br/>volumen"]:::app
    kokoro["KokoroEngine<br/>syon-tts-kokoro"]:::adp
    proc["sherpa-onnx-offline-tts<br/>proceso externo"]:::ext
    wav[("WAV en la carpeta del engine")]:::ext
    rodio["RodioPlayer<br/>syon-tts-rodio"]:::adp
    dev(["Dispositivo de audio"]):::ext
    chat -.-> worker
    set1 --> kokoro
    set2 --> rodio
    worker -->|"TtsEngine::synthesize"| kokoro
    kokoro -->|"lanza sin intérprete de órdenes y con plazo"| proc
    proc -->|"escribe"| wav
    kokoro -->|"AudioClip"| worker
    worker -->|"AudioPlayer::play"| rodio
    wav -->|"lee y decodifica"| rodio
    rodio --> dev
    worker -.->|"borra el WAV al terminar"| wav
    style rodio stroke-width:4px

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

El trabajador del engine todavía no existe: hoy los dos crates solo se prueban con programas y dispositivos falsos. Los ajustes salen de `[tts]` en `settings.toml` (ver `syon-storage-toml`). El nodo con borde grueso es este crate.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos. Línea discontinua: relación que aún no existe o que solo implementa un puerto.


## Qué hace

- Implementa `AudioPlayer` con `RodioPlayer::new(&TtsAudioSettings)`; el volumen de `[tts.audio]` es fijo
  desde que se construye.
- `play` suena el WAV entero en un hilo propio, sin bloquear el runtime, y vuelve cuando termina. Si el
  futuro se suelta antes (por ejemplo al parar la voz), el hilo corta el sonido.
- Valida el archivo antes de abrir el dispositivo: un WAV dañado o ausente da `PlayError::Decode` aunque no
  haya audio. Abre el dispositivo por defecto en cada frase y lo cierra al terminar.
- Sin dispositivo, o con uno cuya configuración no se puede leer (lo que da ALSA sin tarjeta de sonido),
  da `PlayError::NoDevice`. Otros fallos del dispositivo dan `Failed` con un texto propio en español.

## Qué no hace

- No borra el WAV: es de quien lo recibió del motor.
- No hace cola ni mezcla varias frases: el trabajador del engine llama a `play` una vez cada vez.
- No elige dispositivo ni lo mantiene abierto entre frases.

## Requisitos

- Compilar en Linux exige `libasound2-dev` y `pkg-config`; en tiempo de ejecución, `libasound2`. Windows
  no necesita nada más.

## Pruebas

Cubren la lectura del WAV (válido, dañado y ausente), el mapeo de errores del dispositivo, el rango del
volumen y la señal de corte al soltar el futuro. **No se oye nada en las pruebas:** reproducir de verdad
exige un dispositivo, así que oír el sonido en Windows y en Linux, y la espera final de 150 ms antes de
cerrar el dispositivo, quedan a cargo del autor.
