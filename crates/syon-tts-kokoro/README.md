# syon-tts-kokoro

Adaptador del puerto `TtsEngine` de [`syon-app`](../syon-app/README.md) para Kokoro integrado mediante
`sherpa-onnx` y devuelve un WAV (ver [ADR-0025](../../docs/adr/0025-sherpa-onnx-integrado.md) y el
[diseño 010](../../docs/designs/010-tts-sherpa-onnx-integrado.md)).

## Cómo se conecta

La voz recorre dos adaptadores: este carga `OfflineTts` dentro de SYON y el de reproducción hace sonar el WAV.

```mermaid
flowchart LR
    chat(["Mensaje de chat"]):::ext
    subgraph pendiente["syon-engine, pendiente: parche 6 del diseño 006"]
        worker["cola · filtros · límites<br/>trabajador del TTS"]:::todo
    end
    set1["[tts.kokoro]<br/>programa · modelo · voz · velocidad"]:::app
    set2["[tts.audio]<br/>volumen"]:::app
    kokoro["KokoroEngine<br/>syon-tts-kokoro"]:::adp
    wav[("WAV en la carpeta del engine")]:::ext
    rodio["RodioPlayer<br/>syon-tts-rodio"]:::adp
    dev(["Dispositivo de audio"]):::ext
    chat -.-> worker
    set1 --> kokoro
    set2 --> rodio
    worker -->|"TtsEngine::synthesize"| kokoro
    kokoro -->|"generate_with_config dentro del proceso"| wav
    kokoro -->|"AudioClip"| worker
    worker -->|"AudioPlayer::play"| rodio
    wav -->|"lee y decodifica"| rodio
    rodio --> dev
    worker -.->|"borra el WAV al terminar"| wav
    style kokoro stroke-width:4px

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

- Implementa `TtsEngine` con `KokoroEngine::new(&TtsKokoroSettings, &model_dir)`.
- Carga `OfflineTts` una vez y lo reutiliza para todas las frases.
- El modelo debe traer `model.onnx`, `voices.bin` y `tokens.txt`.
- Configura Kokoro con idioma español, hablante `53` y velocidad `1.0`.
- Ejecuta la síntesis en `spawn_blocking`, sin frenar el runtime asíncrono.
- Sin modelo, con archivos incompletos o sin el motor crea `TtsError::NotAvailable`.

## Qué no hace

- No reproduce el audio ni borra el WAV que entrega: eso es del reproductor y del engine.
- No instala el programa ni el modelo, ni los descarga.
- No registra el texto leído, y lo quita del detalle de un error si el programa lo repite.
- No hace cola ni limita el ritmo: un solo trabajador del engine llama a `synthesize` una vez cada vez.
- Los nombres de los argumentos del programa (`--kokoro-model`, `--sid`, `--kokoro-length-scale`…) salen
  de su documentación y están **por confirmar en vivo** con la versión real.

## Pruebas

Usan un programa falso (un script de `sh`) y cubren éxito, rutas con espacios y acentos, texto hostil,
salida distinta de cero, plazo vencido, ausencia de audio, `stderr` enorme y futuro soltado a mitad de la
síntesis. Esas pruebas solo se ejecutan en Unix; en Windows corren las de disponibilidad, de argumentos
y de lectura de `stderr`. Oír la voz real queda a cargo del autor.
