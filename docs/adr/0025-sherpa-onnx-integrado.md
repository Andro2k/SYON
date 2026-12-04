# ADR-0025: Integrar Sherpa-ONNX en SYON y empaquetar Kokoro

- Estado: Aceptada. La elección de Kokoro como modelo la sustituye el [ADR-0030](0030-supertonic-3-sustituye-a-kokoro.md);
  el resto (integración en el proceso, modo compartido, paquete y sumas fijadas) sigue vigente
- Fecha: 2026-12-01

## Contexto

La decisión anterior ejecuta Kokoro con `sherpa-onnx-offline-tts` como proceso externo. Requiere que el
usuario instale el programa y el modelo, aunque la síntesis funciona localmente.

El objetivo actual es que un usuario instale únicamente SYON y obtenga TTS local sin aplicaciones,
rutas o descargas manuales.

## Decisión

Se integra `sherpa-onnx = "=2.0.3"` como biblioteca nativa dentro del adaptador `syon-tts-kokoro`.

Se reemplaza `std::process::Command` por `OfflineTts::create` y
`OfflineTts::generate_with_config`. El motor se crea una vez y se reutiliza para todas las frases.

El paquete Windows incluye la librería Sherpa-ONNX y el modelo Kokoro multilingüe v1.0. El modelo debe
verificarse por SHA-256 antes de cargarlo.

El adaptador mantiene `TtsEngine`, y el engine conserva cola, cortes, redacción y reproducción con
`RodioPlayer`.

## Alternativas consideradas

- Seguir con el proceso externo: conserva compatibilidad, pero mantiene rutas manuales.
- Descargar al primer arranque: elimina rutas manuales, pero depende de internet y ofrece un primer uso
  incompleto.
- Usar Piper: reduce el tamaño del modelo, pero cambia el motor aceptado y exige otro modelo español.
- Usar voces del sistema: elimina el modelo, pero no ofrece la misma calidad ni portabilidad.
- Embeber Kokoro solo como bytes: puede inflar el ejecutable y dificultar verificaciones y licencias.

## Consecuencias

- Se gana: primera ejecución automática, sin procesos externos y sin configuración manual.
- Se paga: instalador grande, compilación y distribución de librerías nativas, y cargas mayores al inicio.
- Se necesita: recurso de instalación Windows, verificación de integridad y contraste del español.
- La licencia Apache-2.0 de Sherpa-ONNX y Kokoro, y los licencias de sus léxicos, se documentan antes de
  publicar. No se incrustan fuentes con licencias no auditadas.

