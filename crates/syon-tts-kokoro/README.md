# syon-tts-kokoro

Adaptador del puerto `TtsEngine` de [`syon-app`](../syon-app/README.md) para Kokoro. Ejecuta
`sherpa-onnx-offline-tts` como proceso externo y devuelve un WAV (ver
[ADR-0021](../../docs/adr/0021-motores-de-tts-como-procesos-externos.md) y el
[diseño 006](../../docs/designs/006-tts.md), sección 5).

## Cómo se conecta

La voz recorre dos adaptadores: este convierte el texto en un WAV y el de reproducción lo hace sonar.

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

- Implementa `TtsEngine` con `KokoroEngine::new(&TtsKokoroSettings, plazo)`.
- Por cada frase lanza el programa con `tokio::process` (sin intérprete de órdenes, con
  `kill_on_drop`) y escribe el WAV en la carpeta que le da el engine, con un nombre único.
- Busca el programa en la ruta de `[tts.kokoro] executable` o, si está vacía, `sherpa-onnx-offline-tts`
  en `PATH`. El modelo es la carpeta `model_dir`, que debe traer `model.onnx`, `voices.bin` y
  `tokens.txt`; `espeak-ng-data` se pasa si existe, y `lexicon` y `dict_dir` solo si los ajustes los dan.
- Sin programa, sin carpeta de modelo o con el modelo incompleto devuelve `TtsError::NotAvailable`.
  Si el programa no termina en el plazo lo mata y devuelve `Timeout`. Una salida distinta de cero o
  sin audio devuelve `Failed` con el código y la última línea de `stderr` recortada a 200 caracteres.
- Quita los guiones del inicio del texto, que va como último argumento, para que nunca parezca una
  opción. Un texto de solo guiones da `TtsError::Empty` sin lanzar nada.
- Lee `stderr` sin guardarlo entero: conserva solo las últimas líneas completas dentro de 8 KiB y
  descarta el resto sobre la marcha. Si la última línea no cabe, el error lleva solo el código.
- Borra el WAV parcial si el programa falla, vence el plazo o quien llama suelta el futuro antes de que
  termine. Al vencer el plazo espera a que el proceso muera antes de borrarlo.
- Las comprobaciones de disco usan `tokio::fs`, así que no bloquean un hilo del runtime. En Windows lanza
  el programa con `CREATE_NO_WINDOW`, para que no abra una consola.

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
