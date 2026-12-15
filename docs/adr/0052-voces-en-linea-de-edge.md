# ADR-0052: voces en línea de Edge como motor opcional

- Estado: Aceptada (por el autor, 2026-12-14)
- Fecha: 2026-12-14

## Contexto

Quien tenga un equipo limitado puede preferir que la voz se genere fuera. Las voces de Windows (ADR-0051) gastan poco
pero suenan peor. Se barajó edge-tts, el servicio de «Leer en voz alta» de Microsoft Edge.

## Decisión

Se añade `syon-tts-edge` como tercer motor, con `edge-tts-rust` (MIT), que implementa la autenticación del servicio y
la mantiene al día. No se escribe un cliente propio: lo que Microsoft cambie lo cubre subir la versión de la librería.

- Es opcional y nunca el motor por defecto.
- La pantalla de Voz lo marca como experimental y avisa de que el texto del chat se envía a Microsoft.
- Entrega MP3, así que `rodio` pasa a decodificar `mp3`.

## Consecuencias

Menos CPU y buenas voces, a cambio de depender de un servicio no pensado para otras aplicaciones: puede dejar de funcionar
sin aviso. La librería trae su propio cliente HTTP y de WebSocket, con versiones distintas a las del resto de SYON; `cargo
deny` lo avisa como versiones duplicadas, no como error. No se ha podido probar contra el servicio real desde el entorno
de desarrollo.

La librería de Edge usa `ring` y el resto de SYON usa `aws-lc-rs`: con los dos activos `rustls` no elige proveedor solo. El
engine instala `aws-lc-rs` al arrancar (`crypto.rs`), así que ningún conector depende de cuál se cree antes.
