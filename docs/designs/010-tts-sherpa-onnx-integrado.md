# Diseño 010: TTS integrado con Sherpa-ONNX y Kokoro (F4)

- Estado: Implementado (la elección de Kokoro se sustituyó luego en el [diseño 012](012-tts-supertonic-3.md))
- Fase: F4
- Fecha: 2026-12-01

## Motivo

El adaptador actual conserva Kokoro detrás de un proceso externo. Funciona, pero obliga al usuario a
instalar Sherpa-ONNX, descargar un modelo y configurar rutas. La distribución objetivo de SYON exige que
la voz esté disponible desde el primer arranque.

## Objetivo

Que SYON sintetice y reproduzca voz sin un `.exe`, una librería o un modelo que el usuario tenga que
configurar o descargar.

## Alcance

Dentro:

- reemplazar `syon-tts-kokoro` por un adaptador que usa el crate Rust `sherpa-onnx`;
- cargar Kokoro con `OfflineTts`;
- fijar idioma español y una voz española;
- incluir Sherpa-ONNX y Kokoro en el instalador Windows;
- seguir exponiendo el puerto `TtsEngine`;
- conservar cola, filtros, `RodioPlayer` y `speak_and_wait`;
- validar modelo y librería al arrancar sin bloquear plataformas.

Fuera:

- soporte de Piper o de voces del sistema;
- descarga opcional de modelos;
- selección de voz por interfaz;
- instaladores para plataformas distintas de Windows en esta fase.

## Decisiones

1. Sherpa-ONNX se enlaza dentro de SYON mediante `sherpa-onnx = "=2.0.3"`.
2. Kokoro se fija a `kokoro-multi-lang-v1_0`, versión de paquete `2.0.3`.
3. El modelo se incluye en el instalador o en su recurso firmado equivalente; SYON no muestra rutas al
   usuario ni requiere descargas manuales.
4. El texto se sintetiza dentro de `sherpa-onnx` con `--` equivalente a `kokoro_lang = "es"`.
5. La voz inicial fija es el hablante español `em_santa`, con `sid = 53` y velocidad `1.0`.
6. Los ajustes antiguos con `executable`, `model_dir`, `lexicon` y `dict_dir` dejan de ser necesarios.
7. El modelo se resuelve desde una carpeta privada de instalación; el adaptador no consulta `PATH`.
8. Las pruebas con modelo falso siguen sin depender de audio real. La comparación de calidad española se
   realiza una vez con el programa real.

## Flujo

```text
mensaje de chat
  -> TtsHandle
  -> SpeechText
  -> SherpaOnnxEngine::synthesize
  -> OfflineTts.generate_with_config
  -> WAV temporal
  -> RodioPlayer
  -> altavoces
```

## Paquete distribuido

El instalador contiene:

- el ejecutable de SYON;
- la librería nativa de Sherpa-ONNX para Windows x64;
- `model.onnx`;
- `voices.bin`;
- `tokens.txt`;
- los léxicos necesarios;
- su manifiesto de versión y huellas SHA-256.

SYON rechaza el arranque del TTS si falta algún archivo o no coincide su huella, sin detener el engine
ni las plataformas.

## Criterios de salida

- `syon tts "Hola"` genera y reproduce la frase sin rutas manuales ni archivo externo.
- Español con los nombres, acentos y puntuación básicos.
- La reproducción no bloquea el bus ni las plataformas.
- `stop` corta una síntesis en curso sin dejar procesos externos.
- `cargo check`, clippy y tests pasan en Windows y Linux según las plataformas soportadas.
- El paquete publicado no exige internet ni pasos manuales de instalación TTS.

