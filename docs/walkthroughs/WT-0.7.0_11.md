# WT-0.7.0_11

## Contexto

Segundo intento real de F7 (P59). Con el respaldo de [WT-0.7.0_10](WT-0.7.0_10.md), `syon music play mazaphonk` dio:

- ANDROID_VR respondió, dos veces, «Inicia sesión para confirmar que no eres un bot» (`LOGIN_REQUIRED`).
- Entre medias, otro cliente (el de iOS) sí devolvió direcciones de audio, pero el servidor de audio las rechazó y el
  comando terminó con «YouTube rechazó la descarga del audio», sin decir con qué estado HTTP.
- Las dos veces que ANDROID_VR falló coinciden con que, tras el rechazo, se volvía a pedir la dirección al mismo cliente
  en lugar de probar otro: el respaldo no llegaba a TVHTML5.

Base: `699543c`. Sin acceso a YouTube desde el entorno: **solo se probó con el servidor local**.

## Cambios

- Un rechazo del servidor de audio (403, 404 o 410) antes del primer byte ya no se trata como una dirección caducada: el
  cliente no sirve y se pasa al siguiente de la lista. A mitad de descarga sí se renueva, con el mismo cliente y una vez.
- El estado HTTP del rechazo queda en el registro con el nombre del cliente, y el error lo incluye («… (403)»).
- `PLAYER_CLIENTS` pasa a cuatro clientes: ANDROID_VR, TVHTML5, TVHTML5_SIMPLY_EMBEDDED_PLAYER (con `thirdParty.embedUrl`)
  e IOS, que se deja al final porque sus direcciones suelen exigir un PO token. Los perfiles nuevos son valores de
  referencia sin comprobar.
- Pruebas: el rechazo del primer cliente pasa al siguiente, la caducidad a mitad de descarga renueva con el mismo cliente
  una sola vez, y las de la lista de clientes se ajustan. 41 en el crate.

## Verificación

`cargo test -p syon-music-youtube` (41), `cargo fmt` y `docs-check`. No se ejecutó `cargo xtask verify` completo.

## Qué falta

Repetir el comando y copiar el registro. Si todos los clientes fallan, el error dirá con qué estado y habrá que decidir
(PO token, cookies de una sesión o el motor de JavaScript, D10); antes conviene comprobar si `yt-dlp` funciona en la misma
máquina y red, porque distingue una IP marcada como robot de una carencia de este cliente.

## Firma

Firmado: Claude-C · 2026-12-05 · base `699543c`
