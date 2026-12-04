# syon-tts-rodio

Adaptador del puerto `AudioPlayer` de [`syon-app`](../syon-app/README.md) con `rodio` (ver
[ADR-0022](../../docs/adr/0022-reproduccion-de-audio-con-rodio.md) y el
[diseño 006](../../docs/designs/006-tts.md)). Con [`syon-music-rodio`](../syon-music-rodio/README.md), que reproduce la música,
es el único crate que conoce `rodio`.

## Cómo se conecta

La voz recorre dos adaptadores: el de Supertonic-3 convierte el texto en un WAV y este lo hace sonar.

```mermaid
flowchart LR
    chat(["Mensaje de chat"]):::ext
    subgraph engine["syon-engine (tts.rs)"]
        worker["cola · filtros · límites<br/>trabajador del TTS"]:::eng
    end
    set1["[tts.supertonic]<br/>voz · velocidad · pasos"]:::app
    set2["[tts.audio]<br/>volumen"]:::app
    supertonic["SupertonicEngine<br/>syon-tts-supertonic"]:::adp
    wav[("WAV en la carpeta del engine")]:::ext
    rodio["RodioPlayer<br/>syon-tts-rodio"]:::adp
    dev(["Dispositivo de audio"]):::ext
    chat --> worker
    set1 --> supertonic
    set2 --> rodio
    worker -->|"TtsEngine::synthesize"| supertonic
    supertonic -->|"generate_with_config dentro del proceso"| wav
    supertonic -->|"AudioClip"| worker
    worker -->|"AudioPlayer::play"| rodio
    wav -->|"lee y decodifica"| rodio
    rodio --> dev
    worker -->|"borra el WAV al terminar"| wav
    style rodio stroke-width:4px

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

El trabajador vive en `syon-engine` (`tts.rs`): hace la cola, los filtros y los límites, llama a Supertonic-3 y a este reproductor y borra el WAV al terminar. Los ajustes salen de `[tts]` en `settings.toml` (ver `syon-storage-toml`). El nodo con borde grueso es este crate.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos.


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
