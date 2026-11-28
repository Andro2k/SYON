# syon-tts-kokoro

Adaptador del puerto `TtsEngine` de [`syon-app`](../syon-app/README.md) para Kokoro. Ejecuta
`sherpa-onnx-offline-tts` como proceso externo y devuelve un WAV (ver
[ADR-0021](../../docs/adr/0021-motores-de-tts-como-procesos-externos.md) y el
[diseño 006](../../docs/designs/006-tts.md), sección 5).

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
- Borra el WAV parcial si el programa falla o vence el plazo.

## Qué no hace

- No reproduce el audio ni borra el WAV que entrega: eso es del reproductor y del engine.
- No instala el programa ni el modelo, ni los descarga.
- No registra el texto leído, y lo quita del detalle de un error si el programa lo repite.
- No hace cola ni limita el ritmo: un solo trabajador del engine llama a `synthesize` una vez cada vez.
- Los nombres de los argumentos del programa (`--kokoro-model`, `--sid`, `--kokoro-length-scale`…) salen
  de su documentación y están **por confirmar en vivo** con la versión real.

## Pruebas

Usan un programa falso (un script de `sh`) y cubren éxito, rutas con espacios y acentos, texto hostil,
salida distinta de cero, plazo vencido y ausencia de audio. Esas pruebas solo se ejecutan en Unix; en
Windows corren las de disponibilidad y de argumentos. Oír la voz real queda a cargo del autor.
