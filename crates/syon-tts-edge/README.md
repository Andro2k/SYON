# syon-tts-edge

Adaptador del puerto `TtsEngine` con las voces en línea de Microsoft Edge
([ADR-0052](../../docs/adr/0052-voces-en-linea-de-edge.md)), sobre `edge-tts-rust`.

No es un servicio pensado para otras aplicaciones: puede dejar de funcionar sin aviso, necesita internet y el texto
leído se envía a Microsoft. Está desactivado salvo que se elija.
