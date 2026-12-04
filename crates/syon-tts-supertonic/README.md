# syon-tts-kokoro

Adaptador del puerto `TtsEngine` de [`syon-app`](../syon-app/README.md) para Kokoro integrado mediante
`sherpa-onnx` y devuelve un WAV (ver [ADR-0025](../../docs/adr/0025-sherpa-onnx-integrado.md) y el
[diseño 010](../../docs/designs/010-tts-sherpa-onnx-integrado.md)).

## Cómo se conecta

La voz recorre dos adaptadores: este carga `OfflineTts` dentro de SYON y el de reproducción hace sonar el WAV.

```mermaid
flowchart LR
    chat(["Mensaje de chat"]):::ext
    subgraph engine["syon-engine (tts.rs)"]
        worker["cola · filtros · límites<br/>trabajador del TTS"]:::eng
    end
    set1["[tts.kokoro]<br/>voz · velocidad"]:::app
    set2["[tts.audio]<br/>volumen"]:::app
    kokoro["KokoroEngine<br/>syon-tts-kokoro"]:::adp
    wav[("WAV en la carpeta del engine")]:::ext
    rodio["RodioPlayer<br/>syon-tts-rodio"]:::adp
    dev(["Dispositivo de audio"]):::ext
    chat --> worker
    set1 --> kokoro
    set2 --> rodio
    worker -->|"TtsEngine::synthesize"| kokoro
    kokoro -->|"generate_with_config dentro del proceso"| wav
    kokoro -->|"AudioClip"| worker
    worker -->|"AudioPlayer::play"| rodio
    wav -->|"lee y decodifica"| rodio
    rodio --> dev
    worker -->|"borra el WAV al terminar"| wav
    style kokoro stroke-width:4px

    classDef dom fill:#e9d8fd,stroke:#6b46c1,color:#1a202c
    classDef app fill:#bee3f8,stroke:#2b6cb0,color:#1a202c
    classDef adp fill:#c6f6d5,stroke:#2f855a,color:#1a202c
    classDef eng fill:#feebc8,stroke:#c05621,color:#1a202c
    classDef bin fill:#e2e8f0,stroke:#4a5568,color:#1a202c
    classDef ext fill:#fed7d7,stroke:#c53030,color:#1a202c
    classDef todo fill:#f7fafc,stroke:#718096,color:#1a202c,stroke-dasharray:5 5
```

El trabajador vive en `syon-engine` (`tts.rs`): crea este motor con la carpeta del modelo (`resources/tts/kokoro-multi-lang-v1_0` junto al ejecutable o, si ahí no está completo, `models/kokoro-multi-lang-v1_0` dentro de la carpeta de caché), hace la cola, los filtros y los límites, reproduce con `RodioPlayer` y borra el WAV al terminar. Los ajustes salen de `[tts]` en `settings.toml` (ver `syon-storage-toml`). El nodo con borde grueso es este crate.

Colores: morado, dominio · azul, puertos de `syon-app` · verde, adaptadores · naranja, engine · gris, binario · rojo, sistemas externos.


## Qué hace

- Implementa `TtsEngine` con `KokoroEngine::new(&TtsKokoroSettings, &model_dir)` y `with_timeout` para el plazo de síntesis (`[tts] timeout_seconds`; 20 s por defecto en el adaptador).
- Carga `OfflineTts` una vez, en CPU con dos hilos, y lo reutiliza para todas las frases.
- El modelo debe traer `model.onnx`, `voices.bin` y `tokens.txt`; usa `lexicon-us-en.txt` y `lexicon-gb-en.txt` si están.
- Toma el hablante y la velocidad de `[tts.kokoro]` (por defecto `53` y `1.0`; una velocidad fuera de 0,5 a 2,0 vuelve a `1.0`) y pide `lang = "es"`, que Sherpa-ONNX 2.x ignora (ver P42 más abajo).
- Ejecuta la síntesis en `spawn_blocking`, sin frenar el runtime asíncrono. Si se suelta el future o vence el plazo, la tarea nativa se cancela en la siguiente frase generada y no deja archivos.
- Escribe el audio en un `.wav.part` y lo renombra al terminar: nadie ve un WAV a medias.
- Sin modelo, con archivos incompletos o sin el motor crea `TtsError::NotAvailable`.

## Qué no hace

- No reproduce el audio ni borra el WAV que entrega: eso es del reproductor y del engine.
- No instala ni descarga el modelo ni las bibliotecas nativas: los aporta el paquete, que `cargo xtask bundle-tts` verifica por tamaño y SHA-256 ([WT-0.6.0_04](../../docs/walkthroughs/WT-0.6.0_04.md)).
- No registra el texto leído.
- No hace cola ni limita el ritmo: un solo trabajador del engine llama a `synthesize` una vez cada vez.
- No logra todavía que el español suene: con Sherpa-ONNX 2.x el idioma lo decide el léxico y el paquete solo trae los de inglés y chino, así que las palabras españolas se descartan y el audio sale casi vacío. Falta decidir cómo fonemizarlo ([P42](../../docs/estado.md)).

## Enlace nativo

Enlaza `sherpa-onnx` en modo compartido: para compilar y para ejecutar las pruebas hacen falta `sherpa-onnx-c-api` y `onnxruntime`. La CI las baja del release oficial con versión y SHA-256 fijados y las indica con `SHERPA_ONNX_LIB_DIR` ([WT-0.6.0_07](../../docs/walkthroughs/WT-0.6.0_07.md)).

## Pruebas

Las pruebas normales no necesitan el modelo: comprueban que el constructor rechaza un modelo no instalado o incompleto, que soltar el future avisa a la tarea de síntesis y que la publicación del WAV quita el parcial o, si se cancela, no deja nada, y que el nombre de salida es un `.wav` dentro de la carpeta pedida.

Hay una prueba con el modelo real, ignorada por defecto: síntesis, plazo vencido y ningún `.wav` ni `.part` residual.

```text
SYON_KOKORO_MODEL_DIR=<carpeta del modelo> cargo test -p syon-tts-kokoro -- --ignored
```

Oír la voz real y contrastarla en Windows queda a cargo del autor.
