# WT-0.7.0_10

## Contexto

Primer intento real de F7 (P59). El autor ejecutó `syon music play mazaphonk` con el código de
[WT-0.7.0_09](WT-0.7.0_09.md): la búsqueda de YouTube funcionó (encontró «Phonk House» de Alexi Action, 2:33), pero el
reproductor de ANDROID_VR respondió `LOGIN_REQUIRED` («exige iniciar sesión o es de otra edad») y la pista no sonó. El
comando terminó con código 1 y solo decía que el motivo estaba en el registro.

Base: `60ea94d`. No hay acceso a YouTube desde el entorno de desarrollo, así que lo de abajo se probó con el servidor de
pruebas local y **no se sabe aún si resuelve el caso real**.

## Cambios

- **Respaldo entre clientes** (`syon-music-youtube`): `PLAYER_CLIENTS` en `profiles.rs` (ANDROID_VR, IOS y TVHTML5). Si
  un cliente responde que no se puede reproducir o algo ilegible, se prueba el siguiente; un vídeo inexistente, uno
  demasiado grande o un fallo de red no prueban otros. Las direcciones de audio se piden con el `User-Agent` del cliente
  que las dio. Los perfiles IOS y TVHTML5 son valores de referencia sin comprobar.
- **El motivo de `LOGIN_REQUIRED`**: el error incluye lo que YouTube dice (por ejemplo, si pide confirmar que no es un
  robot o si la pista tiene restricción de edad), acotado a una línea. Antes se afirmaba «o es de otra edad» sin saberlo.
- **`MusicHandle::last_failure`** (`syon-engine`): el motivo de la última pista que no sonó, que `syon music play` y
  `syon music playlist play` muestran por stderr en lugar de remitir al registro.
- Cuatro pruebas del respaldo (siguiente cliente y su `User-Agent`, ningún cliente sirve, no se prueba en `ERROR` ni en
  fallo de red), una del motivo del fallo y las que ya existían ajustadas.

## Verificación

`cargo test -p syon-music-youtube` (39), `cargo test -p syon-engine --lib music` (40), `cargo fmt` y `docs-check`. **No se
ejecutó `cargo xtask verify` completo**: lo corre el autor o la CI.

## Qué falta

Repetir `syon music play <consulta>` y copiar lo que salga. El registro ahora dice qué cliente falló y por qué. Si los
tres piden iniciar sesión, la causa es de la cuenta o de la red (confirmación de robot) y no del cliente, y habría que
decidir entre exportar cookies del navegador, un PO token o el motor de JavaScript (D10, parche 12).

## Firma

Firmado: Claude-C · 2026-12-05 · base `60ea94d`
