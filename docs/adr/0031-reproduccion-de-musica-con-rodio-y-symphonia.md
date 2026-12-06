# ADR-0031: Reproducción de música con `rodio` y `symphonia`, detrás del puerto `MusicPlayer`

- Estado: Aceptada por el autor el 2026-12-06 (P48), con la licencia MPL-2.0 que el punto 6 admite en `deny.toml`. Antes,
  el autor había aceptado el [diseño 011](../designs/011-musica-y-playlists.md) (D2, que pide esta decodificación) y
  delegado en Claude-C la fase 7
- Fecha: 2026-12-04

## Contexto

El diseño 011 (D2) propone leer la pista de YouTube entera a memoria y decodificarla ya completa con `rodio`,
activando los decodificadores de `symphonia` que hagan falta. Hoy `rodio` está fijado en `=0.23.0` solo con
`playback` y `hound`, es decir, solo WAV ([ADR-0022](0022-reproduccion-de-audio-con-rodio.md)).

El diseño dejaba para el contraste en vivo si `rodio` abre el AAC en MP4 que sirve YouTube. Se adelantó con un
spike en un proyecto fuera del repositorio (2026-12-04), con `rodio` 0.23.0 y las funciones `symphonia-aac` y
`symphonia-isomp4`, sobre audio generado con `ffmpeg` 6.1 (un tono de 5 s en AAC-LC a 128 kbps), leído desde un
`Cursor<Arc<[u8]>>`:

| Archivo | Resultado |
|---------|-----------|
| MP4 normal (`ftyp`, `moov`, `mdat`) | Se decodifica; duración total conocida |
| MP4 fragmentado (`moov` vacío, `moof`, `mdat`) | Se decodifica; sin duración total |
| MP4 fragmentado con `sidx`, como el audio DASH de YouTube | Se decodifica; sin duración total |
| Opus en WebM | No se reconoce el formato |

Los tres AAC dan las mismas muestras y la duración esperada. **No se probó con audio real de YouTube** (este
entorno no llega) ni con HE-AAC, el nivel de 48 kbps, que `symphonia` 0.5 no soporta de forma completa.

Con esas dos funciones entran 14 paquetes externos en `Cargo.lock`: los seis crates `symphonia*` (`symphonia`,
`-core`, `-codec-aac`, `-format-isomp4`, `-metadata` y `-utils-xiph`, versión 0.5.5) y `arrayvec`, `bitflags` 1.3.2
(junto al 2.x que ya había), `bytemuck`, `core_detect`, `encoding_rs`, `lazy_static`, `multiversion_no_op` y
`scopeguard`. Todos son MIT, Apache-2.0, Zlib o BSD-3-Clause, salvo `symphonia`, que es **MPL-2.0** y `deny.toml`
no admitía: `cargo deny` lo rechazó.

## Decisión

1. **Un crate nuevo, `syon-music-rodio`,** implementa el puerto `MusicPlayer` de `syon-app` y, con
   `syon-tts-rodio`, es el único que conoce `rodio`. El prefijo `syon-music-` ya lo acepta `cargo xtask
   arch-check`. No depende de otro adaptador ni de `syon-engine`.
2. **`rodio` sigue fijado en `=0.23.0`.** El workspace conserva `playback` y `hound`; `syon-music-rodio` añade
   solo `symphonia-aac` y `symphonia-isomp4`, no `symphonia-all`. Por la unificación de funciones de Cargo,
   `rodio` se compila una vez con las cuatro.
3. **El audio se decodifica desde memoria,** con un `Cursor` sobre los bytes de `TrackAudio`: ni archivos ni
   copias. La pista se decodifica antes de abrir el dispositivo, para que un audio que no se entiende dé
   `MusicPlayerError::Decode` aunque no haya salida de sonido.
4. **Una pista a la vez, con control desde otro hilo.** `play` devuelve un futuro que se resuelve cuando la pista
   termina, y soltarlo la corta al instante; `pause`, `resume`, `set_volume` y `position` actúan sobre la que
   suena. La reproducción bloquea un hilo propio, no el runtime, como la voz; no añade funciones de `tokio`.
5. **Formato admitido: AAC-LC en MP4,** normal o fragmentado. El cliente de YouTube (diseño 011, parche 5)
   debe elegir ese formato. Opus en WebM no se admite; si YouTube dejara de servir AAC a un invitado, habría que
   sumar un decodificador de Opus (`symphonia` 0.5 no lo trae) con otro ADR.
6. **Se admite la licencia MPL-2.0** en `deny.toml`, con un comentario que apunta a este ADR. Es un copyleft
   débil, por archivo: obliga a ofrecer el código de los archivos MPL que se distribuyan y a conservar sus
   avisos, no a licenciar SYON. SYON los enlaza sin modificarlos. Al empaquetar (F10), el instalador debe incluir
   los avisos de licencia de `symphonia`. Esto no es una opinión legal.
7. **Sin dispositivo, la música no detiene a SYON:** `MusicPlayerError::NoDevice`, que el engine registrará con
   el prefijo `música:` y saltará la pista.

## Alternativas consideradas

- **`symphonia-all`:** decodifica más formatos (MP3, FLAC, Vorbis y otros) a costa de más código y de revisar sus
  licencias; no hace falta para YouTube. Se descarta.
- **Streaming progresivo, como Sonora:** empieza a sonar antes, pero exige un decodificador que no busque y
  probablemente una bifurcación de `rodio`. Se descarta en F7 (diseño 011, D2).
- **`mpv` como proceso externo:** abre cualquier formato, pero añade otro programa y contradice el ADR-0029.
- **`ffmpeg` como proceso externo,** para convertir a WAV: lo mismo, y puede ser copyleft según cómo se compile.
- **Ampliar `syon-tts-rodio`:** mezclaría la voz, que suena un clip y vuelve, con la música, que se pausa y se
  controla. Se descarta (diseño 011, D3).

## Consecuencias

- `Cargo.lock` suma 14 paquetes externos y `cargo deny` pasa con `MPL-2.0` permitida. `bitflags` aparece con dos
  versiones: es un aviso (`multiple-versions = warn`), no un error.
- La CI no cambia: `libasound2-dev` y `pkg-config` ya se instalan para la voz.
- Hay que oír el resultado en Windows y en Linux (el `TAIL` de 150 ms, la pausa y el cambio de volumen); este
  entorno no tiene tarjeta de sonido y solo comprueba la decodificación y el camino sin dispositivo.
- Queda por confirmar con audio real de YouTube en el contraste en vivo (parche 6 del plan), incluido que el
  cliente invitado sirva AAC-LC.
