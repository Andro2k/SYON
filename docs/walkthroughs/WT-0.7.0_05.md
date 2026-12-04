# WT-0.7.0_05: sustituir Kokoro por Supertonic-3 como motor de TTS (P42)

## Contexto

El autor aceptó el 2026-12-03 el [ADR-0030](../adr/0030-supertonic-3-sustituye-a-kokoro.md) y el
[diseño 012](../designs/012-tts-supertonic-3.md): Supertonic-3 **sustituye** a Kokoro como único motor de voz, sobre
Sherpa-ONNX 2.0.3 integrado en el proceso. Kokoro no pronunciaba el español con Sherpa-ONNX 2.x (P42,
[WT-0.6.0_04](WT-0.6.0_04.md)); Supertonic-3 trae español nativo y no pide fonemizador.

Este walkthrough cubre la ejecución del plan de parches del apartado 9 del diseño 012. Las pruebas ya medidas allí
(carga, factor de tiempo real, comportamiento del callback, latencia por frase) no se repitieron.

## Cambios

**Documentación de decisiones.** ADR-0030 y diseño 012 pasan a «Aceptada/Aceptado por el autor el 2026-12-03», también
en sus índices. El ADR-0021 queda «Reemplazada por ADR-0025 y ADR-0030» y el ADR-0025 sigue «Aceptada» con la nota de
que su elección de Kokoro la sustituye el ADR-0030.

**`syon-app` y `syon-storage-toml` (ajustes).** `TtsSupertonicSettings` (`voice` 0 a 9, defecto 0; `speed` 0,5 a 2,0,
defecto 1,0; `steps` 4 a 16, defecto 8) y la sección `[tts.supertonic]`. Un valor fuera de rango descarta la sección
`[tts]`, como fija el ADR-0028. `TtsKokoroSettings` y `[tts.kokoro]` se retiran; una sección `[tts.kokoro]` antigua se
ignora sin error y no se migra (lo comprueba una prueba, y que al guardar desaparece del archivo).

**`syon-tts-supertonic` (adaptador).** Renombrado con `git mv` desde `syon-tts-kokoro` y motor reescrito:

- `SupertonicEngine::new(&TtsSupertonicSettings, &model_dir)` y `with_timeout`, mismo puerto `TtsEngine`. Exige los
  siete archivos del modelo (`MODEL_FILES`, y `is_model_complete` para quien los necesite); si falta uno,
  `TtsError::NotAvailable`.
- `OfflineTts` con dos hilos en CPU. `GenerationConfig` con `sid`, `speed`, `num_steps` y
  `extra = {"lang": "es"}` como `HashMap<String, serde_json::Value>`; el callback es `'static`.
- Módulo de texto (`text.rs`): enteros con o sin puntos de millar a palabras españolas, con «un/una» delante de un
  nombre y «veintiún» delante de «mil» y «millones»; decimales, porcentajes, horas, fechas y lo pegado a letras se
  dejan al modelo. División en frases por `.`, `!`, `?` y saltos de línea (un punto entre cifras no divide), y los
  trozos largos se parten en 150 caracteres como máximo, por coma o espacio.
- Una llamada a `generate_with_config` por trozo, con cancelación y plazo comprobados entre llamadas; muestras unidas
  con una pausa de 0,25 s (constante provisional) y escritas una sola vez en el `.wav.part`, que se renombra al
  terminar. El callback devuelve `false` al cancelar. Cancelación al soltar el future y plazo `[tts] timeout_seconds`
  sobre el mensaje entero; nunca queda un `.wav` ni un `.part`.

**`syon-engine`.** El trabajador construye `SupertonicEngine` con `settings.supertonic`. La carpeta del modelo es
`supertonic-3-int8-2026-05-11`, junto al ejecutable en `resources/tts/` o, si no está completa, en `models/` dentro de
la caché; «completa» es ahora `is_model_complete`, la misma lista que usa el adaptador.

**`xtask`.** El manifiesto de ejemplo pasa a `syon-supertonic-spanish` con `sherpa_onnx` 2.0.3 y los siete archivos
con sus tamaños y SHA-256 (comprobados contra el paquete oficial descargado), más `LICENSE-OpenRAIL-M.txt` como archivo
requerido. `bundle-tts` rechaza otro paquete, otra versión de sherpa-onnx y cualquier archivo requerido ausente antes
de comprobar tamaños y huellas.

**Documentación viva.** `docs/deps.md`, lista de crates de `AGENTS.md`, README del crate nuevo, diagrama del README de
`syon-tts-rodio`, roadmap, visión, paridad, nota en el diseño 006 y mis filas de `docs/estado.md`.

## Parches

- 0001 `docs(adr)`: aceptación del ADR-0030 y del diseño 012; estados de ADR-0021 y ADR-0025.
- 0002 `feat(app)`: `TtsSupertonicSettings` y `[tts.supertonic]`, junto a `[tts.kokoro]` por ahora.
- 0003 `feat(tts-supertonic)`: crate renombrado, motor nuevo y engine conectado a él.
- 0004 `refactor(app)`: retira `TtsKokoroSettings` y `[tts.kokoro]`, con la prueba de que se ignora.
- 0005 `refactor(xtask)`: manifiesto y verificación de `bundle-tts`.
- 0006 `docs(tts)`: documentación viva y filas de `docs/estado.md`.
- 0007 `docs(walkthrough)`: este walkthrough y el cierre del frente.

## Desviaciones del diseño y del encargo

1. **Orden de los parches.** El plan ponía el motor (2), los ajustes (3) y el engine (4) por separado, pero el motor
   necesita `TtsSupertonicSettings` y el engine depende del crate por su nombre: ninguno compilaba sin los otros. Quedó
   así: ajustes aditivos primero (0002), motor y engine juntos (0003) y la retirada de los ajustes de Kokoro después
   (0004). Cada parche compila y pasa `docs-check` por sí solo (comprobado con `git rebase -x`).
2. **Sin parche aparte para «retirar `syon-tts-kokoro`».** El `git mv` del 0003 ya quitó el crate, su dependencia y
   sus referencias en el código; lo que quedaba eran textos, que fueron al 0006.
3. **`sherpa_onnx::write`, no `sherpa_onnx::wave::write`.** En 2.0.3 el módulo `wave` es privado y la función se
   reexporta en la raíz.
4. **Un valor fuera de rango en `[tts.supertonic]` descarta la sección `[tts]`** (ADR-0028), no «vuelve a 1,0». El
   adaptador sí lo vuelve a su valor por defecto (voz 0, velocidad 1,0, 8 pasos) si alguien lo construye con ajustes
   inválidos.
5. **Números de pendientes.** Mis dos pendientes del autor son P49 y P50, porque Claude-C tomó el P48 (ADR-0031) mientras
   trabajaba. Si otra sesión usó también P49 o P50, hay que renumerar.

## Archivos afectados

- `docs/adr/0021-*.md`, `0025-*.md`, `0030-*.md`, `docs/adr/README.md`
- `docs/designs/012-tts-supertonic-3.md`, `006-tts.md`, `docs/designs/README.md`
- `Cargo.toml`, `Cargo.lock`, `.github/workflows/ci.yml` (solo un comentario)
- `crates/syon-tts-supertonic/` (renombrado; `Cargo.toml`, `README.md`, `src/{lib,engine,text}.rs`)
- `crates/syon-app/src/{settings,lib}.rs`
- `crates/syon-storage-toml/src/{format,store}.rs`
- `crates/syon-engine/Cargo.toml`, `src/tts.rs`, `tests/engine_tts_redaction.rs`
- `crates/syon/tests/cli.rs`
- `crates/syon-tts-rodio/README.md`
- `xtask/src/tts_bundle.rs`, `docs/tts-package-manifest.example.json`
- `docs/deps.md`, `AGENTS.md`, `docs/roadmap.md`, `docs/00-vision.md`, `docs/requirements/paridad.md`
- `docs/estado.md` (solo mis filas, el bloque de F4 y los pendientes P49 y P50)
- `docs/walkthroughs/WT-0.7.0_05.md`

Otros crates: ninguno necesita cambios. Los frentes F6 (overlays) y F7 (música) tocan `syon-engine`, `syon-app` y
`syon-storage-toml`, pero en archivos distintos; solo hubo que reconciliar los imports de `format.rs`, `docs/deps.md`,
`docs/adr/README.md` y `docs/estado.md` al rebasar sobre `9792a2c`.

## Verificación

Base `9792a2c`. Rust 1.100.1 de conda (el entorno no tiene `rustup`, así que no se usó la 1.91.1 fijada en
`rust-toolchain.toml`). Clon limpio de `origin/master`, parches con `git am` sin `-3`, `target` propio, sherpa-onnx
2.0.3 con su SHA-256 verificado.

Pasaron:

- `cargo fmt --all --check` y el mismo comando del prototipo `kick-console`.
- `cargo test --workspace --locked`: **752 pruebas pasan, 0 fallan, 1 ignorada**. La nueva del adaptador son 20
  (cifras, frases, constructor, ajustes, configuración de llamada, pausa, cancelación y plazo, publicación del WAV);
  `syon-storage-toml` suma 2 (los extremos de `[tts.supertonic]` y la sección antigua) y amplía la de rangos, y `tts_bundle` de `xtask` pasa de 2 a 6.
- La prueba ignorada con el modelo real,
  `SYON_SUPERTONIC_MODEL_DIR=<carpeta> cargo test -p syon-tts-supertonic -- --ignored`: carga, sintetiza, vence un plazo
  de 1 ms y no deja ningún `.wav` ni `.part` (13 s).
- `cargo xtask docs-check` y `cargo xtask arch-check` (14 crates).
- `cargo deny check` (workspace y prototipo: advisories, bans, licenses y sources ok) y `cargo machete .`.
- Cada parche por separado: `cargo check --workspace --all-targets` y `docs-check` (`git rebase -x`).
- Inteligibilidad sin oído, con Whisper base: sobre 5 frases de chat en cada una de las 10 voces, las cifras salen
  bien (`1250`, `2000`, `12.500`, `21.30`, `3,5`, `15%`) y solo falla el anglicismo «follow», que oye «fallo». Las
  diez voces puntúan casi igual, así que esto **no** sirve para elegir entre ellas.

No pasó o no se pudo ejecutar:

- `cargo clippy --workspace --all-targets --locked -- -D warnings` **falla** con la 1.100: `clippy::while_let_loop` en
  `crates/syon/src/chat_input.rs` (línea 22), un archivo que estos parches no tocan y que la 1.91.1 fijada
  probablemente no avisa. Con `-A clippy::while_let_loop` termina limpio. **Conviene volver a pasarlo con la 1.91.1.**
- Tampoco se pasaron `fmt`, `clippy` ni `test` con la 1.91.1; el código evita funciones posteriores a ella, pero no se
  comprobó.
- `clippy` y `test` del prototipo `kick-console`: no se tocó y no se ejecutaron.
- `cargo xtask bundle-tts` contra un paquete real: sin el texto de la licencia (P50) no hay manifiesto válido que
  verificar; solo lo cubren las pruebas unitarias y los tamaños y huellas del manifiesto de ejemplo, contrastados con
  el modelo descargado.
- Nada en Windows ni al oído. La voz se evaluó solo con Whisper.

## Riesgos

- **Latencia por mensaje.** El audio se entrega entero al terminar de sintetizar todas las frases; un mensaje largo
  espera más, y el plazo `timeout_seconds` (20 s) ahora cubre el mensaje entero y no una frase. Con 16 pasos
  (factor 0,63) y `max_chars` 200 debería sobrar, pero no se midió con mensajes máximos.
- **Carga del modelo.** 0,5 a 0,8 s con caché caliente y unos 20 s con el disco frío, en el arranque del engine
  (decisión pendiente de P41).
- **«un/una».** La forma de «uno» se decide por cómo acaba la palabra siguiente; con palabras femeninas que no acaban
  en «a» (p. ej. «vez») sale «un».
- **Fechas, ordinales y números romanos** se dejan al modelo sin comprobar cómo los lee.
- **Licencia.** Los pesos van con OpenRAIL-M: no hay paquete distribuible hasta resolver P50.

## Pendiente del autor (no decidido aquí)

- **P49:** elegir la voz y los pasos por defecto y afinar la pausa entre frases, oyendo las voces. Se entregan los WAV
  de muestra de las 10 voces (5 frases de chat con cifras y anglicismos, 8 pasos) en `muestras-voces-supertonic-3.zip`.
- **P50:** conseguir el texto de la licencia OpenRAIL-M (el `LICENSE` del paquete de Sherpa-ONNX es el MIT del
  código y no cubre los pesos), redactar los términos que trasladan sus restricciones y el aviso de audio sintético,
  y poner la huella real en el manifiesto.
- **P41 (pausado):** generar el paquete de Windows, contrastar la voz al oído y decidir si la carga del modelo sale
  del arranque.

## Firma

Firmado: Claude-D · 2026-12-04 · base 9792a2c · parches 0001 a 0007 · concluido; P42 y el frente en Hecho, P41 pausado
