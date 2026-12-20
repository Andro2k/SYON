# WT-0.10.1_31: encender un widget o !tts enciende su comando integrado

## Contexto

El autor (2026-12-20, con tres capturas) vio que al encender el widget Cronómetro, o «Usar comando !tts» en Voz, la fila
`!cronometro` (o `!tts`) de la pantalla Comandos seguía apagada y el comando no respondía hasta encenderla a mano. Base:
`c0674db` (`ui/design-system`).

**Causa.** Un comando integrado responde si está disponible (su widget, la voz con `!tts`) **y** su regla no lo tiene apagado
(`permits` en `syon-engine/src/builtin.rs` exige `rule.enabled`; sin regla, vale «encendido»). La fila de Comandos muestra
`disponible && rule.enabled`. Una regla apagada puede venir de apagar el comando a mano o de importar un respaldo de MiniKick,
donde los widgets y `!s` nacen con su comando apagado (P136): la regla importada mandaba sobre el interruptor del widget.
Eran dos datos que nadie sincronizaba.

## Parches

- `docs(estado)`: toma el frente y reserva este walkthrough.
- `fix(app,engine)`: encender un widget o `!tts` enciende su comando integrado.
- `fix(import-minikick)`: `strip_prefix` en lugar de `replace` al limpiar el motivo de un comando inválido.
- `docs(walkthrough)`: corrige el hash del importador en WT-0.10.1_27 y cierra este frente.

## Cambios por capa

- **`syon-app` (`builtin_activation.rs`):** `widget_command` (qué comando integrado tiene cada widget: Shoutout, Combo, Deaths,
  Score, Chatters, Timer y Stopwatch; Encuesta, Mensaje fijado, Reloj y Explosión no tienen), `enable_commands_of_new_widgets` y
  `enable_tts_command`. Solo encienden una regla que **existe y está apagada**, y solo cuando el widget o `[tts] use_command`
  **pasan de apagado a encendido**. Apagarlos no toca la regla, y sin regla no se crea nada. Si el comando vuelve a ocupar su
  nombre, se aplica `resolve_command_names`, como al cargar `settings.toml`.
- **`syon-engine` (`settings_loading.rs`):** `save_overlay` y `save_tts_use_command` llaman a esas funciones dentro de
  `save_edited`, así que el cambio se comprueba y se guarda junto con el del widget o de la voz, y `reload_settings` lo propaga.
- **`syon-import-minikick` (`commands.rs`):** el motivo de un comando que no vale pierde el prefijo `chat.commands.` con
  `strip_prefix`.

## Archivos afectados

`crates/syon-app/src/{builtin_activation.rs,lib.rs}`, `crates/syon-engine/src/settings_loading.rs`,
`crates/syon-import-minikick/src/commands.rs`, `docs/estado.md`, `docs/frentes-hechos.md`,
`docs/walkthroughs/WT-0.10.1_27.md` y este walkthrough.

## Verificación

- `syon-app`: 239 pruebas en verde (7 nuevas en `builtin_activation`: enciende y conserva el resto de la regla, solo los widgets
  recién encendidos, sin regla o sin comando no crea nada, apagar no toca, `!tts` solo al pasar de apagado a encendido, y el
  aviso de nombre).
- `syon-import-minikick`: 40 pruebas en verde.
- `clippy -D warnings` de `syon-app` y de `syon-import-minikick`, y `cargo fmt --all --check`: sin avisos.
- `cargo check -p syon-engine --lib`: compila. **No se ejecutaron las pruebas de `syon-engine`** ni se añadió una que pruebe el
  enganche en `save_overlay` y `save_tts_use_command`; `cargo xtask verify`, `deny` y `machete` los ejecuta el autor.
- Entorno de la IA: Rust 1.97 con `--ignore-rust-version` (el repositorio fija 1.100.1).

## Riesgos conocidos

- **No arregla lo que ya está encendido.** Si un widget ya estaba encendido y su regla apagada, el cambio no actúa hasta que el
  widget (o `!tts`) se apague y se vuelva a encender, o hasta encender el comando a mano una vez.
- **La música no entra.** Sus comandos no tienen un interruptor propio como el de un widget; si una regla de música quedara
  apagada, se enciende desde Comandos. Una importación normal no las deja apagadas.
- Encender un widget vuelve a encender un comando que el autor hubiera apagado a propósito mientras el widget estaba apagado.
  Se eligió así porque encender el widget es una acción explícita sobre ese mismo widget.

## Pendiente

Probar en la interfaz: apagar y encender el widget Cronómetro y «Usar comando !tts», y comprobar que las filas `!cronometro` y
`!tts` de Comandos pasan a encendido sin tocarlas.

## Firma

Firmado: Claude-B · 2026-12-20 · base c0674db · parches 0001 a 0004 · completo salvo las pruebas de `syon-engine`
