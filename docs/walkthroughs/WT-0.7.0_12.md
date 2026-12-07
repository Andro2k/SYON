# WT-0.7.0_12

## Contexto

Cierre de F7 con los resultados del autor del 2026-12-06 (P46, P48 y P59):

- **P48.** El autor aceptó el [ADR-0031](../adr/0031-reproduccion-de-musica-con-rodio-y-symphonia.md) (`rodio` y
  `symphonia`, licencia MPL-2.0).
- **P59.** El contraste en vivo falló: `syon music play`, los perfiles de YouTube, el audio, los comandos del chat, el
  ducking y el overlay `music` quedaron sin probar porque en todos los casos YouTube pidió iniciar sesión (un PO token).
  Ningún intento llegó al audio, así que D2 (decodificar el AAC real) sigue sin comprobarse.
- **D2 y D10.** El autor pidió hacer «algo como lo que tiene Sonora»: el reproductor incrustado con un motor de
  JavaScript para sus direcciones cifradas (parche 12 de P46). Se leyó como D10; D2 no cambia (no hay evidencia para
  pasar al streaming progresivo) y queda anotado en el diseño 011.

Este entorno no llega a YouTube ni trae un script real de su reproductor: lo escrito se probó con un script sintético y
un servidor local.

## Cambios

- **Documentación.** ADR-0031 aceptado; [ADR-0037](../adr/0037-motor-de-javascript-para-el-reproductor-incrustado.md)
  (`rquickjs`, qué ejecuta y con qué límites); diseño 011 con D10 decidida y notas en D2 y D5; `docs/deps.md`;
  paridad (música y PO token); README de `syon-music-youtube`; `docs/estado.md`.
- **`syon-music-youtube` (adaptador).**
  - `js.rs`: ejecuta una función con `rquickjs`; un motor nuevo por llamada, sin funciones de red ni de archivos, con
    tope de memoria (64 MiB), de pila (1 MiB) y de tiempo (5 s).
  - `player_script.rs`: lee `signatureTimestamp`, la función de la firma (con su objeto auxiliar) y la de `n` (con las
    definiciones globales que le falten, encontradas por el error del motor), con un recorrido que salta cadenas,
    comentarios y expresiones regulares; recuerda por identificador el script leído, también si faltaban piezas.
  - `client.rs` y `profiles.rs`: el cliente embebido pide la página `iframe_api` y el script (solo hosts de la lista
    fija, con tope de bytes), manda `signatureTimestamp`, y descifra la firma y reescribe `n` sin recodificar el resto
    de la consulta. Si no se puede leer el script, ese cliente se salta y se prueba el siguiente.
  - `parse.rs`: admite `signatureCipher` solo cuando hay script con que descifrarlo.
- **Dependencias.** `rquickjs` `=0.14.0` sin funciones por defecto; 3 paquetes nuevos en `Cargo.lock`
  (`rquickjs`, `rquickjs-core`, `rquickjs-sys`).
- No se tocó nada de F8 (webhooks) ni de F9 (`syon-ui`).

## Parches

Base `8178b31` (`origin/master`).

1. `0001` `docs(estado)`: toma del frente, P46, P48 y P59 «En curso».
2. `0002` `docs(adr)`: ADR-0031 aceptado y P48.
3. `0003` `docs(adr)`: ADR-0037, diseño 011 (D10) y P66.
4. `0004` `feat(music)`: motor de JavaScript y reproductor incrustado.
5. `0005` `docs(walkthrough)`: este walkthrough y el cierre de las filas.

## Verificación

Por indicación del autor no se ejecutó `cargo xtask verify` (tarda demasiado); se ejecutó lo acotado a lo tocado:

- `cargo fmt --all --check`: sin diferencias.
- `cargo clippy -p syon-music-youtube --all-targets --locked -- -D warnings`: sin avisos.
- `cargo test -p syon-music-youtube --locked`: 74 pruebas pasan (antes, 41), entre ellas las nuevas de `js`,
  `player_script`, `parse` y del flujo embebido con un servidor local.
- `cargo xtask arch-check` y `cargo xtask docs-check`: sin problemas.
- `cargo deny --manifest-path Cargo.toml --all-features --log-level warn check` (0.22.2) y `cargo machete .` (0.10.1):
  sin problemas.

**No se pudo ejecutar:** `cargo test --workspace` ni `cargo check -p syon-engine`: el `build.rs` de `sherpa-onnx-sys`
descarga sus bibliotecas de GitHub y la API anónima devolvió el límite de consultas. `YoutubeClient::new()` no cambió
de firma, así que el engine no necesita cambios.

## Riesgos conocidos

- **Sin contraste con YouTube real (P66).** La extracción de las dos funciones se escribió desde el comportamiento
  descrito y no se ha visto contra un script real; YouTube cambia su forma sin avisar. El nombre y la versión del cliente
  embebido (`profiles.rs`) son valores de referencia.
- **El PO token sigue sin resolverse.** Si YouTube también lo pide al reproductor incrustado, este cambio no basta y la
  decisión es D5, opción C (un webview de F9), o el reproductor oficial en OBS (D1, opción C). Antes conviene comprobar
  si `yt-dlp` funciona en la misma máquina y red: distingue una IP marcada como robot de una carencia de este cliente.
- **D2 sigue sin comprobarse** con audio real de YouTube.
- Ejecutar el script de YouTube dentro de la aplicación es lo que hacen Sonora y yt-dlp; los términos de YouTube
  siguen pendientes del autor antes de F10.
- El pendiente del contraste iba a ser P63, pero otra IA lo tomó para webhooks mientras tanto: es P66. Otra IA que trabaje a la vez puede chocar también con el ADR-0037.

## Qué falta

Todo lo que toca YouTube y el audio reales está en P66 (del autor): `syon music play`, pausa, volumen, ducking, comandos
del chat y la página `music`.

## Firma

Firmado: Claude-C · 2026-12-06 · base `8178b31` · parches 0001 a 0005 · parcial: el contraste en vivo con YouTube real
(parche 6 de P46) está en P66
