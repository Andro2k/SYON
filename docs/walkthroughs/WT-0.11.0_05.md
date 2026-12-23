# WT-0.11.0_05: opciones que solo se podían cambiar por archivo o consola

## Contexto

Revisando 0.11.0 el autor vio que Recompensas no permitía copiar su overlay. La revisión encontró más ajustes que el programa aplica y la interfaz no mostraba. Base: `1e589d1` de `ui/design-system`. Agente: Claude-C.

## Cambios por capa

- `syon-app`: `MusicQueue::set_limits` cambia los límites sin descartar lo que espera.
- `syon-tts-rodio`: `VoiceVolume`, el volumen compartido que el reproductor lee en cada frase.
- `syon-engine`: el volumen y el tamaño de la cola de voz se aplican en caliente; cambiar el tiempo límite crea el servicio de voz de nuevo. Los límites de música se aplican en caliente. Nuevos `save_tts_options`, `save_music_options` y `regenerate_overlay_token`.
- `syon-ui`: botón **Copiar overlay** en Recompensas; panel de opciones en Voz (`views/voice_options.rs`); panel plegable de límites en Música (`views/music_limits.rs`); servidor de overlays en Ajustes (`views/overlay_server.rs`); filas de valores comunes (`views/controls.rs`). `SettingsView::new` recibe la ventana.
- `assets/i18n/{es,en}`: textos de lo anterior.

## Verificación

Con Rust 1.100.1 en Linux:

- `cargo fmt --all --check`.
- `cargo clippy -p syon-engine -p syon-app -p syon-tts-rodio --all-targets --locked -- -D warnings`.
- `cargo test -p syon-app -p syon-tts-rodio --locked`: 245 pruebas.
- `cargo xtask arch-check` y `cargo xtask docs-check`.

**`syon-ui` no se compiló.** Quedan a cargo del autor `clippy` y `cargo test` de `syon-ui`, las pruebas de `syon-engine` (compilan, no se ejecutaron), `cargo deny check` y `cargo machete`, y probar las pantallas.

## Pendiente

- Puerto, encendido y token de los overlays se aplican al reiniciar; hasta entonces los botones de copiar dan la dirección anterior, que es la que sigue sirviendo.
- Sin interfaz todavía: las frases obligatorias del chat (`required_phrases`) y una prueba de alerta en Recompensas.
- `tts.read_chat` y `chat.command_cooldown_seconds` se guardan y no tienen efecto.
