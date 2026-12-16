# Diseño 022: voces de Windows como motor ligero

- Estado: Implementado (aceptado por el autor el 2026-12-14; falta medirlo en equipos limitados)
- Fecha: 2026-12-14
- Fase: F4

## Problema

Supertonic sintetiza en el equipo y en máquinas modestas puede costar. El autor quiere una alternativa para quien no
quiera usarlo. Primero se mide con los pasos y el registro de la pantalla de Voz.

## Propuesta

- Crate nuevo `syon-tts-windows`, adaptador del puerto `TtsEngine`, con `Windows.Media.SpeechSynthesis`: las voces
  instaladas en Windows, sin descargas ni red, que entregan WAV.
- Fuera de Windows el crate compila un motor no disponible.
- Ajustes: `[tts] engine = "supertonic" | "windows"` (por defecto, `supertonic`) y `[tts.windows]` con `voice` (nombre
  de la voz; vacío es la del sistema) y `speed`.
- El engine elige el motor al crear el servicio y lo recrea al cambiar `engine`, sin reiniciar.
- Voz: selector «Motor» arriba. Con Windows se listan sus voces con «Probar» y «Usar»; se ocultan los pasos y las
  descargas.
- Elegir Windows no exige tener el modelo de Supertonic.
- Segundo motor alternativo: las voces en línea de Edge ([ADR-0052](../adr/0052-voces-en-linea-de-edge.md)), en el crate
  `syon-tts-edge`, con `[tts.edge]`. Se elige igual que Windows y se avisa en la pantalla de que el texto sale del equipo.

## Por decidir

- Decidido: `synthesize_with_voice` recibe la voz como texto; Supertonic lo interpreta como su número.
- Abierto: si el instalador deja de descargar el modelo a quien elija Windows.

## Fuera de alcance

Azure Speech con clave propia y otros motores en línea.

## Plan

1. Puerto y ajustes. 2. Adaptador. 3. Engine. 4. Pantalla de Voz.

## Criterios de salida

En Windows se elige una voz del sistema, se prueba y lee el chat sin reiniciar; volver a Supertonic funciona igual que
antes. El autor compara el consumo de ambos.

## Riesgos

Las voces en español dependen de lo instalado en cada equipo y suenan peor. El consumo no está medido.
