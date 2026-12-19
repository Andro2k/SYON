# ADR-0054: verificar las actualizaciones con `minisign-verify`

- Estado: Aceptada
- Fecha: 2026-12-17

## Contexto

El [diseño 020](../designs/020-distribucion.md) (D4) exige comprobar con la firma minisign de `SHA256SUMS` que el
instalador descargado lo publicó el autor.

## Decisión

`syon-update-github` usa `minisign-verify` (`=0.3.0`), que solo verifica. La clave privada la guarda el autor y la
pública se le entrega al adaptador al construirlo. No se admiten firmas del formato antiguo. La clave es Ed25519 (`-E`): `minisign` 2 genera por defecto claves
SLH-DSA, que esta versión de `minisign-verify` no lee.

## Alternativas consideradas

- Solo SHA-256: no protege si alguien entra en la cuenta de GitHub.
- `minisign` completo: incluye firmar, que SYON no necesita.

## Consecuencias

- Publicar requería un paso manual (desde el 2026-12-19 lo hace el workflow, [ADR-0058](0058-firmar-sha256sums-en-github-actions.md)): `minisign -S -s <clave> -m SHA256SUMS` (sin `-E`: con `-s` la clave ya indica el formato) y adjuntar `SHA256SUMS.minisig` al borrador.
- Perder la clave privada obliga a publicar una versión con otra clave, que habrá que instalar a mano.
