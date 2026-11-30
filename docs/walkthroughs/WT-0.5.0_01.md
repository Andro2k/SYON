# WT-0.5.0_01: la voz del engine (F4, parche 6)

## Contexto

Plan de parches de la sección 10 del [diseño 006](../designs/006-tts.md). Los parches 1 a 5 (aceptación,
puertos y ajustes, `[tts]` en el almacén, `syon-tts-kokoro` y `syon-tts-rodio`) ya estaban hechos. Este
walkthrough recoge el 6, que pone la voz dentro del engine, y deja el 7 y el 8 en P29 de
[estado](../estado.md). Base: `origin/master` en `84d1714`. El autor pidió retomar el parche 6 el
2026-11-30 y dio F2 por cerrada.

## Cambios por capa

- **`syon-engine/src/tts.rs` (nuevo).** Un único trabajador asíncrono toma frases de una cola acotada, las
  sintetiza con el motor y las reproduce una a una. `TtsHandle::speak` valida con `SpeechText::new` y
  encola sin esperar; con la cola llena descarta la más antigua y la cuenta (`tts: N frases descartadas`,
  como mucho un aviso por segundo y sin el texto). `TtsHandle::stop` vacía la cola y corta la frase en
  curso soltando el futuro del motor, que mata el proceso, y el del reproductor, que corta el sonido. Un
  fallo descarta la frase, se avisa (como mucho cada 10 s, porque un motor sin instalar fallaría con cada
  mensaje) y sigue la siguiente. El WAV se borra al sonar, al fallar y al cortar.
- **Lectura del chat.** Con `[tts] enabled` y `read_chat`, un consumidor del bus (`tts_chat`) aplica el
  filtro y llama a `speak`. Un mensaje se lee solo si es de otra persona (`is_self` distinto de
  `Some(false)` no se lee), cumple `platforms`, `min_role` e `ignored_users`, no contiene una frase de
  `[chat] blocked_phrases`, no empieza por el prefijo de comando y, ya limpio, tiene letras o números. La
  limpieza convierte los enlaces en «enlace», quita los guiones del inicio, junta los saltos de línea y
  recorta a `max_chars` contando caracteres. Con `read_author` antepone «Nombre dice:», con el nombre
  limpiado igual y de 40 caracteres como máximo.
- **`syon-engine/src/commands.rs`.** `authorized`, `is_ignored` y `contains_any` salen como funciones del
  crate para que los comandos y la voz apliquen los mismos criterios; `filtered` las usa, sin cambiar su
  comportamiento.
- **`syon-engine/src/engine.rs` y `lib.rs`.** `Engine::start` arranca la voz solo con `[tts] enabled`, con
  Kokoro y `rodio`, y `Engine::tts()` entrega el `TtsHandle`. Al soltar el engine se corta lo que suene.
  `syon-engine` pasa a depender de `syon-tts-kokoro` y `syon-tts-rodio`.
- **Documentación.** F2 queda cerrada por decisión del autor (estado, paridad y README), `docs/deps.md`
  anota las dos dependencias nuevas del engine y el diseño 006 recoge dónde se cablea la voz.

## Desviaciones del diseño

1. **Cableado en `Engine::start`, no en `start_platforms`** (sección 10, punto 6). La voz solo necesita el
   runtime, el bus y los ajustes; `start_platforms` bloquea el hilo y depende de las credenciales. El diseño
   queda corregido.
2. **El corte de la frase se escribe a mano** (`until_stopped`, con `poll_fn`) en lugar de `tokio::select!`,
   para no añadir la función `macros` de `tokio` al engine.
3. **`max_chars` recorta el texto del mensaje** y el nombre del autor se antepone después, para que un nombre
   largo no se coma el mensaje; el total nunca pasa de `MAX_SPEECH_CHARS`. El diseño no lo precisaba.
4. **Avisos limitados**: uno por segundo para los descartes y uno cada 10 s para los fallos. El diseño no
   fijaba la frecuencia.
5. **`syon-tts-kokoro/Cargo.toml`, de otro frente (P12).** Declara `macros` en las dependencias normales de
   `tokio`: el adaptador usa `join!` y `origin/master` no compilaba con `cargo check --workspace`, ni con
   `cargo check -p syon-tts-kokoro`, porque `macros` solo estaba en las dependencias de desarrollo. Con
   `--all-targets` (clippy, pruebas y `validar.sh`) se unían y nadie lo vio. Es un parche aparte de una
   línea. El hueco que lo dejó pasar se anota como P30.
6. **P26 se cumple sin código nuevo**: toda línea del registro del engine pasa por el redactor, también el
   detalle de `TtsError::Failed`. Lo demuestra la prueba `engine_tts_redaction`.

## Parches

- `0001-docs-estado-tomar-el-parche-6-del-TTS-P4-y-el-cierre.patch`
- `0002-fix-tts-kokoro-declarar-la-funci-n-macros-de-tokio-q.patch`
- `0003-docs-dar-F2-por-cerrada-por-decisi-n-del-autor.patch`
- `0004-refactor-engine-compartir-los-filtros-de-chat-entre-.patch`
- `0005-feat-engine-cola-trabajador-y-TtsHandle-de-la-voz-ca.patch`
- `0006-feat-engine-leer-el-chat-en-voz-alta-con-el-filtro-d.patch`
- `0007-test-engine-comprobar-que-un-fallo-de-la-voz-se-regi.patch`
- `0008-docs-cerrar-el-parche-6-del-TTS-con-WT-0.5.0_01.patch`

## Verificación ejecutada

- Linux, Rust 1.91.1 y `libasound2-dev` instalada, con los parches aplicados sobre `84d1714`:
  `fmt --check`, `clippy --workspace --all-targets -D warnings`, `test --workspace --locked` con **483
  pruebas aprobadas, 0 fallidas** (`syon-tts-rodio` incluido), `xtask docs-check`, `xtask arch-check`,
  `cargo deny check` (0.22.2) y `cargo machete` (0.10.1), todos sin problemas.
- Pruebas nuevas: catorce unitarias del módulo `tts` (cola, descarte, fallo, borrado, `stop`, aviso limitado,
  filtro del chat, limpieza, autor y el consumidor con un motor falso) y tres de integración (con y sin
  `[tts]`, y `engine_tts_redaction`).
- Cada comportamiento clave se probó haciéndolo fallar a propósito: descartar lo más antiguo, `stop`,
  vaciar la cola, borrar el archivo, mensaje propio, prefijo de comando, frases bloqueadas, guiones,
  enlaces y lo que no tiene letras. Las diez mutaciones hicieron fallar la prueba esperada.
- No se ejecutó: la CI de Windows. `engine_tts_redaction` solo corre en Unix, como las pruebas del adaptador
  con programa falso.

## Límites y pendientes

- Nadie ha oído la voz real: los argumentos de Kokoro, el paquete del modelo, la calidad del español y la
  reproducción con `rodio` en Windows y en Linux siguen a cargo del autor (sección «Pendiente de decidir o
  verificar» de estado).
- `TtsHandle::speak` no devuelve el resultado de la frase. `syon tts` lo necesita y va en P29.
- Los emotes que una plataforma deje dentro del texto (Kick escribe `[emote:ID:nombre]`, por confirmar en
  vivo) se leerían tal cual: el diseño no pide limpiarlos.
- Mientras `[tts] enabled` sea falso, que es el valor por defecto, nada de esto arranca.

## Firma

Firmado: Claude-B · 2026-11-30 · base 84d1714 · parches 0001 a 0008 · parcial: faltan los parches 7 y 8 del diseño 006, anotados en P29 de docs/estado.md
