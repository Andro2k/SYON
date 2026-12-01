# WT-0.6.0_04

# WT-0.6.0_04

## Contexto

Cierre parcial de P41: migrar el adaptador TTS de un ejecutable externo al crate
Sherpa-ONNX integrado y preparar un paquete empaquetado.

## Cambios

- `syon-tts-kokoro` usa `OfflineTts` de `sherpa-onnx = 2.0.3`.
- Se eliminaron las rutas manuales de programa y modelo de los ajustes.
- La resolución busca primero los recursos junto al ejecutable y usa `cache/models`
  como fallback portable.
- `xtask bundle-tts` valida tamaño y SHA-256 de los recursos del paquete.
- El modo compartido evita el problema rlib observado al compilar Sherpa-ONNX en Windows.

## Verificación

- El adaptador pasa sus 3 pruebas.
- El storage TOML pasa sus 35 pruebas.
- El fallback de modelo pasa su prueba.
- El manifiesto pasa sus 2 pruebas.
- `cargo check --workspace --locked` pasa.

## Pendiente externo

- No existe `model.onnx`, `voices.bin` y `tokens.txt` de Kokoro en este entorno.
- Falta generar el paquete Windows real y contrastar la voz española al oído.
- El paquete puede cerrar P41 solo después de incluir y verificar estos recursos.

