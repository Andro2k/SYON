# WT-0.6.0_14

## Contexto

El [ADR-0034](../adr/0034-listado-de-recompensas-de-las-plataformas.md) dejó `/rewards available` solo dentro de la
TUI de `syon run` y anotó como pendiente (P56) listar las recompensas sin arrancar todo. Los comandos de
`syon rewards` no arrancan el engine y consultar una plataforma exige su sesión y su cliente HTTP. Este cambio
resuelve P56 con `syon rewards available [kick|twitch]`, que prepara solo el catálogo de cada plataforma con la
sesión guardada y nunca abre el navegador.

## Cambios

- `syon-platform-twitch`: `TokenManager::try_restore`, el equivalente del de Kick. Reutiliza o renueva las
  credenciales guardadas y devuelve `None` si no hay una sesión con todos los permisos o si la renovación falla,
  sin pedir nunca una autorización nueva.
- `syon-engine`: `Engine::start_reward_catalogs(&[Platform], &PlatformCredentials)` registra solo el catálogo de
  cada plataforma pedida (sin conector ni emisor de chat) y devuelve un `CatalogStart` por plataforma. Los errores
  son `CatalogStartError::{MissingCredentials, NoSession, Failed}`. No mira si la plataforma está activada: quien
  llama decide cuáles pide. Se consulta después con `Engine::list_platform_rewards`.
- `syon`: `syon rewards available [kick|twitch]`. Sin plataforma consulta las activadas en los ajustes. Muestra
  la lista numerada con las recompensas que ya tienen asociación, y dice por `stderr` qué falta si una plataforma
  no se puede consultar (variables de entorno o `syon login <plataforma>`). Sale con código distinto de cero si
  alguna falló, aunque muestre las demás. El texto de la lista (`rewards::available_list`) se comparte con
  `/rewards available` de la TUI, que solo le añade la línea de `#N`.
- `syon` (`tui/ui.rs`): corrección de `wrap_text`, que no contaba como punto de corte el espacio que cae justo en
  la columna `max_width`. La prueba `wrap_text_parte_por_espacios_sin_perder_caracteres` ya existía y fallaba en
  `master`; va aparte, como primer parche, por si se prefiere descartarla.
- Documentación: ADR-0034 (decisión 6 en lugar de la alternativa pendiente), `docs/estado.md` (P56 y este
  frente).

## Parches

1. `fix(syon): cortar en el espacio que cae justo en el límite del ancho`
2. `feat(platform-twitch): recuperar la sesión guardada sin abrir el navegador`
3. `feat(engine): preparar solo el catálogo de recompensas de una plataforma`
4. `feat(syon): añadir syon rewards available para listar las recompensas del canal`
5. `docs: WT-0.6.0_14 y estado de syon rewards available`

## Archivos afectados

`crates/syon/src/{cli,commands,rewards}.rs`, `crates/syon/src/tui/{commands,ui}.rs`,
`crates/syon-engine/src/{engine,lib,platforms}.rs`, `crates/syon-engine/tests/engine_catalog_start.rs` (nuevo),
`crates/syon-platform-twitch/src/session.rs`, `docs/adr/0034-listado-de-recompensas-de-las-plataformas.md`,
`docs/estado.md` y este archivo.

## Verificación

Sobre un clon limpio de `origin/master` (`3383ff7`) con los parches de código aplicados con `git am` (sin `-3`) y un
`target` propio, en Linux (Ubuntu 24.04, Rust 1.91.1, bibliotecas de sherpa-onnx 2.0.3 verificadas por SHA-256):

- `cargo fmt --all --check` y `cargo clippy --workspace --all-targets --locked -- -D warnings`: pasaron.
- `cargo test --workspace --locked --no-fail-fast`: **959 pruebas pasaron, 1 falló, 1 ignorada**. La que falló es
  `tts::tests::el_consumidor_lee_lo_que_escribe_el_dueno_y_no_el_eco_de_syon` (`syon-engine/src/tts.rs`), que **falla
  igual en `3383ff7` sin estos parches** (5 de 5 ejecuciones) y no se toca aquí. Pruebas nuevas: 4 de
  `try_restore` en Twitch, 1 de integración del engine (`engine_catalog_start`, sin red), 1 de la línea de error del
  comando y las del analizador de argumentos.
- Ejecutado el binario con un `HOME` temporal: sin credenciales explica qué variables definir, sin sesión dice
  `syon login kick`, una plataforma desconocida da el uso, y ninguno abre el navegador.
- `cargo xtask docs-check` y `cargo xtask arch-check`: ver el mensaje final de la entrega.

No se pudo ejecutar contra Kick ni Twitch reales (sin sesión ni red de las plataformas en este entorno): la
consulta real de la lista sigue sin contrastarse, como en P55.

## Riesgos conocidos

- `syon rewards available` arranca el engine entero, como `syon login` y `syon tts`: abre el registro (cuenta como
  una ejecución de las 5 que se conservan) y, si el overlay está activado, intenta su puerto. Con `syon run`
  abierto el engine avisa del puerto ocupado y sigue, pero no se probó en Windows.
- Con la sesión de Kick guardada de antes de `channel:rewards:read`, `try_restore` devuelve `None` y el comando
  dice `syon login kick`, que pide autorizar de nuevo (ADR-0034, consecuencias).
- Los campos de las API de las dos plataformas siguen sin contrastarse en vivo (P55).

## Firma

Firmado: Claude-B · 2026-12-05 · base 3383ff7 · concluido
