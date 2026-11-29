# ADR-0022: Reproducción de la voz con `rodio`, detrás del puerto `AudioPlayer`

- Estado: Aceptada (2026-11-28)
- Fecha: 2026-11-28

## Contexto

El [diseño 006](../designs/006-tts.md) (sección 9) deja la reproducción para un ADR propio porque suma una
dependencia de audio. El motor de voz ([ADR-0021](0021-motores-de-tts-como-procesos-externos.md)) entrega
un archivo WAV y el puerto `AudioPlayer` de `syon-app` pide un reproductor que lo suene y vuelva cuando
termina. La regla de dependencias de [AGENTS.md](../../AGENTS.md) exige para toda dependencia directa
nueva un ADR, una fila en `docs/deps.md` y `cargo deny` en verde.

Lo que sigue se midió el 2026-11-28 en un proyecto de prueba fuera del repositorio, con el `deny.toml` del
repositorio, y **no** dentro del workspace; se vuelve a comprobar en el parche que la añada.

- **`rodio` 0.23.0**: licencia MIT OR Apache-2.0, `rust-version` 1.87 (el workspace usa 1.91). Con
  `default-features = false` y las funciones `playback` (salida de audio con `cpal`) y `hound` (decodificar
  WAV) trae 19 crates en Linux y 26 en Windows, contados sin el crate de prueba y con `syn`, `quote` y
  `proc-macro2` incluidos. En Linux la salida usa ALSA (`alsa` y `alsa-sys`); en Windows, WASAPI mediante
  el crate `windows`. `cargo deny check` dio avisos, prohibiciones, licencias y fuentes en verde; el único
  fallo fue la falta de licencia del propio crate de prueba. Sus funciones por defecto añaden formatos
  que SYON no usa (MP3, FLAC, Vorbis y otros por `symphonia`) y la grabación; se descartan.
- **Compilar en Linux exige `libasound2-dev` y `pkg-config`.** Sin el paquete, el script de compilación
  de `alsa-sys` falla (comprobado en el entorno de trabajo). En tiempo de ejecución hace falta
  `libasound2`, presente en casi cualquier escritorio.
- La API de `rodio` es 0.x y puede cambiar entre versiones menores, así que sus nombres se confirman al
  implementar.

## Decisión

1. **La reproducción usa `rodio` fijado exacto, `=0.23.0`,** con `default-features = false` y las funciones
   `playback` y `hound`. Se fija exacto con un comentario en `[workspace.dependencies]` porque es 0.x y su API
   cambia entre versiones menores (regla de dependencias de AGENTS.md).
2. **Un crate nuevo, `syon-tts-rodio`,** implementa `AudioPlayer` y es el único que conoce `rodio`. El
   prefijo `syon-tts-` ya lo acepta `cargo xtask arch-check` como adaptador, así que no hace falta tocar
   `xtask`. No depende de otro adaptador ni de `syon-engine`.
3. **El audio sigue siendo un WAV de la caché.** El reproductor lo lee, lo suena entero y vuelve cuando
   termina; no lo borra (lo borra quien lo recibió del motor, como dice el diseño 006). El volumen sale de
   `[tts.audio] volume`, fijo al construir el reproductor.
4. **La reproducción bloquea un hilo propio, no el runtime.** El adaptador la lanza en un hilo del sistema y
   espera su fin con un canal de `tokio::sync` (función `sync`, ya activa). Si el futuro se suelta, por
   ejemplo con `TtsHandle::stop`, el hilo corta el sonido. No añade la función `rt` de `tokio`.
5. **Sin dispositivo, la voz no detiene a SYON.** Un equipo sin salida de audio da `PlayError::NoDevice`; el
   engine lo registra con el prefijo `tts:` y descarta la frase, sin parar el bus ni las plataformas.
6. **La CI de Ubuntu instala `libasound2-dev` y `pkg-config`** antes de compilar, en el mismo parche que
   añade la dependencia. El job de Windows no cambia, y `cargo deny` y `cargo machete` no compilan.

## Alternativas consideradas

- **`cpal` directo:** el mismo árbol de audio sin `rodio`, pero habría que decodificar el WAV y mezclar a mano
  (`hound` más un bucle de salida). Más código propio para el mismo coste de ALSA; se descarta.
- **Un reproductor del sistema como proceso externo** (`aplay`, `paplay`, PowerShell): sin dependencia de
  compilación, pero depende de lo que haya instalado, es distinto en cada sistema y hay que parar el proceso
  para cortar. Se descarta.
- **`rodio` con sus funciones por defecto:** decodifica más formatos y graba, a costa de decenas de crates que
  no se usan. Se descarta.

## Consecuencias

- Se gana: un reproductor multiplataforma probado, con volumen y parada, detrás de un puerto que deja
  cambiar de librería tocando un solo crate; el mismo reproductor sirve a las alertas de F5 y F6.
- Se paga: una dependencia con ALSA nativa en Linux (un paquete más en la CI y para quien compile), unos 20
  crates más en `Cargo.lock`, y fijar la versión exacta obliga a revisar cada actualización.
- **Pendiente:** confirmar la API de `rodio` 0.23.0 al implementar, repetir `cargo deny` dentro del workspace
  y oír el sonido en Windows y en Linux, a cargo del autor.

Aceptada por el autor el 2026-11-28 sin cambios.

## Confirmación al implementar (2026-11-28)

- La API de `rodio` 0.23.0 es `DeviceSinkBuilder::open_default_sink`, `Player` y `Decoder`, no la de
  versiones anteriores (`OutputStream`, `Sink`); `syon-tts-rodio` usa esa.
- Dentro del workspace, el `Cargo.lock` suma unos 58 paquetes: el archivo lista también las plataformas que
  no se compilan en cada sistema (macOS, Android y otras), así que no contradice los 19 de Linux y 26 de
  Windows de arriba, que cuentan lo que se compila.
- Sin tarjeta de sonido, ALSA no da «sin dispositivo» sino un error al leer la configuración
  (`DefaultSinkConfigError`); el adaptador lo trata como `PlayError::NoDevice`, que es lo que pide la decisión 5.
