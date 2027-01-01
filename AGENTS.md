# SYON

Aplicación de escritorio para streamers escrita en Rust: vincula plataformas de
streaming y reacciona a su chat y eventos con comandos, recompensas, voz, música
y overlays. Reconstruye MiniKick con paridad funcional.

Workspace de Cargo, edición 2024, resolver 3. Las reglas de este archivo valen
para cualquier persona o herramienta que cambie el repositorio.

## Atajos para IAs

Léelos antes de explorar: evitan repetir en cada encargo lo que ya se sabe.

- **Entorno.** `bash scripts/entorno-ia.sh && . "$HOME/.syon-entorno/env.sh"` deja Rust y las bibliotecas listos en
  Ubuntu. No busques otra forma de instalarlos.
- **Recursos limitados.** Las pruebas pesadas las ejecuta el autor: el workspace entero y las de `syon-engine`,
  `syon-ui`, `syon` y `syon-tts-supertonic`. En esos crates basta `clippy --all-targets`, que compila sus pruebas.
  Anótalas como «no ejecutadas» y no esperes por ellas.
- **Rama.** Si el autor nombra una rama de trabajo, esa es la base de todo hasta que la cierre, aunque ya la haya
  mezclado en otra. Si no nombra ninguna, `origin/master`.
- **Fallos que solo se ven en la aplicación.** Pide las líneas de Registros (`~/.SYON/logs/syon.log`) antes de
  suponer la causa. Si el fallo no deja rastro, añádelo.

## Dónde está cada cosa

- [Guía de desarrollo](docs/desarrollo.md): entorno, herramientas, pruebas y despliegue.
- [Visión](docs/00-vision.md), [roadmap](docs/roadmap.md) y
  [paridad con MiniKick](docs/requirements/paridad.md): qué se construye y en qué orden.
- [ADR](docs/adr/README.md): decisiones ya tomadas. No se contradicen sin otro ADR.
- [Diseños](docs/designs/README.md): se escriben antes del código de cada fase.
- [Walkthroughs](docs/walkthroughs/): cierre documentado de cada cambio.
- [Registro de dependencias](docs/deps.md).
- [Recursos](assets/README.md): textos, iconos, fuentes y temas de la aplicación.
- [Estado actual y traspaso](docs/estado.md): en qué paso está el trabajo, qué sigue y cómo
  recrear el entorno.
- [Detalle de las fases](docs/fases.md): qué se hizo en cada fase; `docs/estado.md` solo lleva el resumen.
- [Pendientes hechos](docs/pendientes-hechos.md): historial de los pendientes cerrados; la tabla de
  `docs/estado.md` solo lleva los abiertos.
- [Frentes hechos](docs/frentes-hechos.md): historial de los frentes cerrados; la tabla de «Frentes de trabajo» de
  `docs/estado.md` solo lleva los abiertos y los 10 últimos cerrados.

## Disposición de crates

El estado de cada fase está en [docs/estado.md](docs/estado.md); la base de los crates es el
[diseño 001](docs/designs/001-nucleo-dominio-eventos.md).

```text
crates/
  syon-domain/          tipos puros: eventos, usuarios, marca de tiempo (sin I/O ni async)
  syon-app/             puertos (traits) y casos de uso
  syon-storage-toml/    adaptador de ajustes sobre TOML (settings.toml, escritura atómica)
  syon-storage-credentials/  adaptador de tokens OAuth (credentials.toml) y de destinos de webhooks (webhooks.toml) sobre TOML, permisos 0600
  syon-storage-sqlite/  adaptadores SQLite: asociaciones de recompensas, música, widgets y avatares (syon.sqlite3)
  syon-platform-kick/   adaptador de Kick: feed en tiempo real con reconexión, traducción de eventos y OAuth
  syon-platform-twitch/ adaptador de Twitch: OAuth, API de Helix y conexión a EventSub
  syon-platform-youtube/ adaptador de YouTube: solo lectura del chat de un directo (ADR-0060)
  syon-tts-edge/        adaptador de voz opcional: voces en línea de Microsoft Edge (ADR-0052)
  syon-tts-windows/     adaptador de voz opcional: voces instaladas en Windows (ADR-0051)
  syon-tts-supertonic/  adaptador de voz: Supertonic-3 integrado en el proceso con sherpa-onnx (OfflineTts), sin programa externo
  syon-tts-rodio/       adaptador de reproducción: suena el WAV de la voz con rodio
  syon-music-youtube/   adaptador de la fuente de música: cliente propio de YouTube
  syon-music-rodio/     adaptador de reproducción de la música con rodio y symphonia
  syon-media-windows/   adaptador de los controles multimedia de Windows (ADR-0059)
  syon-overlay-http/    adaptador del servidor local de overlays: páginas, medios y WebSocket en 127.0.0.1 (Axum sobre Hyper)
  syon-overlay-obs/     adaptador de OBS: recarga las fuentes de navegador de SYON por obs-websocket (ADR-0061)
  syon-webhook-reqwest/ adaptador de los webhooks salientes: da formato a la carga (genérica o de Discord), la firma con HMAC-SHA256 y la envía con reqwest
  syon-update-github/   adaptador de actualizaciones: pregunta a GitHub Releases por la última versión publicada
  syon-import-minikick/ adaptador de importación (diseño 030): lee el respaldo JSON de MiniKick y lo traduce a un `ImportPlan`
  syon-report-http/     adaptador del envío de reportes (diseño 019): POST JSON a la función de Netlify, que los reenvía a Discord
  syon-assets-http/     adaptador de las imágenes de emotes: las baja del CDN de Kick y Twitch con reqwest y las guarda en ~/.SYON/cache/emotes
  syon-engine/          ensambla todo: bus, rutas, logging, runtime, conectores; corre sin interfaz
  syon-ui/              interfaz gráfica con GPUI Kit (F9): pantallas de la aplicación sobre el engine
  syon/                 binario de consola: run (conecta y muestra eventos) y login; credenciales de la aplicación
xtask/                  tareas de mantenimiento (cargo xtask)
```

Cada crate se crea en su fase, no
antes (ver [ADR-0003](docs/adr/0003-arquitectura-hexagonal-workspace.md)).

La dirección de dependencias es estricta. No se crea una arista de vuelta:

```text
syon-engine → adaptadores → syon-app → syon-domain
```

- `syon-domain` no tiene dependencias externas ni del workspace.
- `syon-app` solo depende de `syon-domain`.
- Un adaptador no depende de otro adaptador ni de `syon-engine`.
- Solo `syon-engine` y el binario nombran adaptadores concretos; el resto ve traits y modelos.
- La UI es un cliente del engine y nunca contiene lógica de negocio.

`cargo xtask verify` hace cumplir esto en la CI: lee `cargo metadata` y falla ante cualquier
arista que rompa las reglas de arriba (cuentan también las dependencias de desarrollo). Las reglas y el papel
de cada crate están en `xtask/src/arch_check.rs`; un crate nuevo cuyo nombre no encaje en la tabla
(`role_of`) se rechaza hasta que se decida su papel.

## Reglas

- **Diseño antes que código.** Una función grande o un cambio de formato de datos empieza con un documento en
  `docs/designs/`; un arreglo pequeño no lo necesita. Una decisión duradera o una dependencia nueva lleva su ADR.
- **Inversión de dependencias.** La lógica conoce traits, no implementaciones. Cambiar
  una librería con errores toca un único adaptador.
- **Separación de responsabilidades.** Datos, lógica y presentación en capas distintas;
  sin consultas, cálculos y formato en el mismo componente.
- **Alta cohesión.** Cada crate o módulo tiene un propósito; lo que cruza dos, se divide.
- **DRY sin excesos.** La lógica repetida se centraliza; con una duplicación de dos o
  tres líneas simples se prefiere la legibilidad.
- **Abstracción justificada (YAGNI).** Un trait o un crate nuevo necesita un patrón de
  repetición claro o más de una implementación real.
- **El bus nunca bloquea.** `EventSink::publish` no espera; un consumidor lento pierde
  sus propios eventos, queda contado y registrado, y no frena a las plataformas.
- **Dependencias.** Versiones en `[workspace.dependencies]` y `Cargo.lock` versionado.
  Un crate joven se fija exacto (`=x.y.z`) con un comentario que lo explique. Toda
  dependencia directa nueva: ADR, fila en `docs/deps.md` y `cargo deny` en verde. Las
  licencias copyleft requieren un ADR explícito. Lo que dependa de Python o de un
  navegador corre como proceso externo con versión fija, detrás de un trait.
- **Secretos.** Nunca en el repositorio ni en el log. Los tipos que contienen un secreto
  implementan `Debug` a mano. `.env` y los archivos de tokens están en `.gitignore`.
- **Sin `unsafe`.** El workspace lo prohíbe.
- **Pruebas.** Cada crate nuevo trae las pruebas de su criterio de salida, en
  `#[cfg(test)] mod tests` al final del archivo que cubren. Lo que instala estado global del
  proceso (el logger, el hook de pánico) se prueba en `crates/<crate>/tests/`, un binario aparte con
  una sola prueba, para no afectar a las demás.
- **Código generado.** Se regenera, no se edita a mano.

## Después de la primera versión

SYON ya tiene usuarios (primera release publicada: 0.11.1), con datos que conservar.

- **Los datos del usuario no se rompen.** Un cambio en `settings.toml`, las credenciales, los webhooks o las bases
  SQLite lee lo que escribieron las versiones publicadas, lo migra y trae una prueba con datos antiguos.
- **`master` es lo publicable.** Una versión o unas notas nuevas en `master` disparan `release.yml`. Una IA solo
  cambia la versión o crea las notas de una versión cuando el autor lo pide.
- **Versiones.** `0.11.x` para correcciones; `0.12.0` (la siguiente menor) para funciones nuevas o cambios de formato.
  La etiqueta de una release publicada no se mueve ni se reutiliza.
- **Notas para el usuario.** Todo cambio visible se anota en el mismo conjunto de parches, en el archivo de
  `docs/releases/` de la versión que se está preparando. Si aún no existe, la línea propuesta va en el walkthrough.
- **Correcciones urgentes.** Primero una prueba que reproduzca el fallo y después el arreglo mínimo, sin mezclar
  refactors.
- **Walkthroughs.** `<versión>` es la versión en la que saldrá el cambio; si solo es documentación, la última publicada.

## Estilo de código

- Identificadores en inglés; documentación, comentarios y mensajes de log y de error
  en español.
- Cada tipo y cada función cuyo comportamiento no sea evidente por su nombre lleva un
  comentario `///` de una o dos frases: para qué sirve y qué debe saber quien lo llama.
- Orden de un módulo: `use`, constantes, tipos, `impl`, funciones privadas al final.
- Errores tipados de los puertos: enums propios con `Display` y `Error` escritos a mano,
  sin `thiserror`; `anyhow::Result` en los bordes con `.context("no se pudo …")` en
  minúscula.
- Los logs llevan el prefijo del subsistema: `"bus: …"`, `"ajustes: …"`.
- Clippy sin avisos con `--all-targets`; `#[allow]` solo con un comentario que lo justifique.

## Comprobaciones

Antes de entregar cualquier cambio de código, **una IA** ejecuta solo lo acotado a lo que tocó, con un `-p` por cada
crate cambiado (si el cambio no toca código, basta `docs-check`):

```text
cargo fmt --all --check
cargo clippy -p <crate> --all-targets --locked -- -D warnings
cargo test -p <crate> --locked          # no en los crates pesados (ver «Atajos para IAs»)
cargo xtask docs-check
cargo xtask arch-check
```

Si el cambio altera una API pública, añade `cargo check --workspace --locked`, que es mucho más barato que la verificación
completa y enseña qué crates dependientes se rompen.

**`cargo xtask verify` lo ejecuta el autor, no una IA.** Compila y prueba el workspace entero y gasta mucho tiempo y
consumo. Una IA no lo lanza salvo que el autor se lo pida en el encargo; en su mensaje final y en el walkthrough lo anota
como «no ejecutado: lo ejecuta el autor». Las personas sí lo ejecutan antes de aplicar los parches.
Con `cargo xtask verify --notify` avisa con una notificación del sistema al terminar, bien o mal (PowerShell en Windows, `osascript` en macOS y `notify-send` en Linux); si el aviso falla, la verificación no cambia de resultado. La tarea «xtask verify (con aviso al terminar)» de Zed lo usa.

Para auditar dependencias instala `cargo-deny` y `cargo-machete` y ejecuta `cargo deny --manifest-path Cargo.toml --all-features --log-level warn check` y `cargo machete .` (ver [docs/deps.md](docs/deps.md)). La CI ejecuta la verificación en Ubuntu y Windows y la auditoría en un job separado.

## Flujo de trabajo y entregas

1. Antes de empezar, `git pull --ff-only` en la rama de trabajo.
2. Los cambios se entregan como archivos `.patch` de `git format-patch`, numerados
   `0001-<slug>.patch`, `0002-<slug>.patch`, listos para `git am 00##.patch`.
3. Autor de cada commit: `Andro2k <kirito100crack@gmail.com>`. Los trailers van al final del mensaje:
   primero la etiqueta de quien lo hizo (regla 8) y, el último, la coautoría:

   ```text
   Agente: Claude-D
   Co-authored-by: Claude (https://github.com/claude) <noreply@anthropic.com>
   ```

4. Cada parche es atómico, pasa las comprobaciones de arriba antes de exportarse y
   sigue Conventional Commits: `tipo(scope): descripción` en imperativo y minúscula,
   con cuerpo cuando explica el motivo.
5. Scopes en uso: `repo`, `workspace`, `deps`, `ci`, `docs`, `design`, `adr`, `agents`,
  `readme`, `walkthrough`, `xtask`, `toolchain`, y por crate (`domain`,
   `app`, `engine`, `storage`) cuando existan.
6. Al cerrar un cambio o un conjunto de parches se escribe
   `docs/walkthroughs/WT-<versión>_<NN>.md` con contexto, cambios por capa, parches,
   archivos afectados, verificación ejecutada, riesgos conocidos y, al final, la firma (regla 11).
7. Se actualizan en el mismo parche que los provoca la tabla de paridad, `docs/deps.md`,
   el índice de ADR o de diseños que corresponda y `docs/estado.md` cuando se completa un
   paso del plan. Al cambiar el estado de un diseño, actualiza en ese mismo parche el campo
   `Estado` de su archivo y la fila correspondiente de `docs/designs/README.md`; deben coincidir.
   `Aceptado` significa que el diseño está aprobado, no que su implementación esté completa.
   Usa `Implementado` cuando se completó su plan y criterios de salida; anota en `docs/estado.md`
   las verificaciones externas que sigan pendientes, sin dejar el diseño como `Aceptado` por eso.
   Antes de entregar, contrasta el índice, los encabezados de los diseños y el avance de fase en
   `docs/estado.md` para encontrar estados desfasados.
8. Si varias personas o IAs trabajan a la vez, cada IA lleva una **etiqueta** `<IA>-<letra>` (`Claude-D`,
   `Gemini-A`, `Codex-B`) que le da el autor en el encargo («Eres Claude-D»). No la elijas tú: dos IAs con las
   mismas instrucciones elegirían la misma. Si el encargo no trae etiqueta y no puedes preguntar, usa
   `<IA>-sin-etiqueta` y dilo en la primera línea de tu mensaje. La etiqueta va en la columna de responsable
   de las dos tablas de `docs/estado.md`, en el trailer `Agente:` de cada commit y en la firma del
   walkthrough. Las personas firman con su nombre.
9. Antes de empezar, con la rama de trabajo al día, busca tu tarea en `docs/estado.md`. Si otra etiqueta la
   tiene «En curso» o «Pausado», o un frente ajeno toca los mismos archivos, no empieces y dilo en la primera
   línea de tu mensaje: lo resuelve el autor. Si no te dieron una tarea concreta, toma el primer pendiente
   «Libre» de «Pendientes por tomar». Tu primer parche toca solo `docs/estado.md`: tu fila en «Frentes de
   trabajo», el pendiente en «En curso» con tu etiqueta si la tarea es un pendiente y, en la columna de
   archivos, el walkthrough que reservas, `WT-<versión>_<NN>` con NN el siguiente al mayor que exista o esté
   reservado. Entrégalo el primero para que el autor pueda aplicarlo cuanto antes.
10. Solo editas tus filas y no tocas los archivos de otros frentes. Si tienes que parar sin terminar, pon la
    fila en «Pausado (<etiqueta>)» y escribe en ella qué está hecho, qué falta y en qué parche te quedaste.
    Una fila de otra etiqueta solo la libera o la reasigna el autor; quien la retoma escribe «<su etiqueta>
    (retoma de <la anterior>)» como responsable. Las dudas sobre el contexto se resuelven en `docs/estado.md`,
    no en la conversación.
11. Una tarea está concluida cuando sus comprobaciones finales pasaron o constan como no ejecutadas, y su
    fila dice «Cerrado» con el walkthrough. Una fila de «Pendientes por tomar» que pasa a «Cerrado» se mueve entera a
    `docs/pendientes-hechos.md` en el mismo parche. Si queda un resto, la fila pasa a «Cerrado» solo por lo hecho y el
    resto se abre como pendiente nuevo con su Id: no se dejan filas a medias. Lo mismo con «Frentes de trabajo»: al
    anotar una fila «Cerrado» nueva, las que pasen de 10 se mueven enteras a `docs/frentes-hechos.md` en el mismo parche. El walkthrough termina con la firma:

    ```text
    ## Firma

    Firmado: Claude-D · 2026-11-29 · base 46af5f9 · parches 0001 a 0004 · concluido
    ```

    El último campo es `concluido` o `parcial: <qué falta y dónde está anotado>`. Si el encargo dice que otra
    persona integra el walkthrough, la firma va en el mensaje final.
12. **Issues y pull requests.** Antes de entregar, mira si el cambio resuelve algún issue. Si lo resuelve, la
    descripción de la PR lleva una línea `Closes #N` por cada uno (`Closes #12` y `Closes #15`, no `Closes #12, 15`);
    GitHub los cierra al mezclar en `master`, la rama por defecto. Si solo avanza una parte, usa `Refs #N`. La IA no
    abre la PR si no se lo piden: deja esas líneas en su mensaje final y en el walkthrough.

## Numeración y documentos únicos

Valen para walkthroughs, diseños, ADR y pendientes (`P#`).

1. **Antes de tomar un número**, `git fetch --all --prune` y busca el mayor en **todas** las ramas remotas, no solo en
   la tuya, y en las reservas de `docs/estado.md`. Toma el siguiente.
2. **Un documento nuevo es un archivo nuevo.** Si la ruta ya existe, el número está ocupado: no la sobrescribas ni
   escribas debajo, aunque el archivo parezca incompleto u obsoleto.
3. **Si `git am`, `merge` o `rebase` chocan** porque dos ramas crearon el mismo número, conserva el que ya está en
   `origin/master`, renumera el tuyo y corrige sus enlaces. Nunca resuelvas pegando los dos contenidos ni quedándote
   con uno solo.
4. **Un archivo, un documento, un título `# `.**
5. **Una fila por frente y por pendiente** en `docs/estado.md`: antes de añadirla, busca la que ya exista y edítala.
6. `cargo xtask docs-check` comprueba las reglas 4 y 5 para los `P#`, y que no se repita el número de un diseño o ADR.
   No detecta un documento sobrescrito: revisa `git diff --stat` y confirma que un walkthrough nuevo sale como archivo
   creado, no modificado.

## Referencias externas

[Sonora](https://github.com/sonorahq/sonora) se usa como referencia de diseño. Su
licencia es GPL-3.0-or-later, la misma que la de SYON ([ADR-0033](docs/adr/0033-licencia-gpl-3-0-or-later.md)),
pero se toman ideas, no código.
